//! FTDI-based K-Line (ISO 9141 / ISO 14230) pass-through adapter.
//!
//! VAG KKL cables and compatible ISO 9141/14230 K-Line interfaces commonly use
//! an FTDI FT232RL or similar chip (USB VID 0x0403).  K-Line is a single-wire
//! half-duplex bus: every transmitted byte is echoed back on the receive pin.
//! This driver records the byte count sent and silently drains those echo bytes
//! before delivering genuine ECU responses to the caller.
//!
//! Enable with `--features device-ftdi-kline`.
//!
//! # Supported J2534 protocols
//!
//! | Protocol ID | Name       | Notes                           |
//! |-------------|------------|---------------------------------|
//! | 0x03        | ISO 9141   | raw byte stream, echo-stripped  |
//! | 0x04        | ISO 14230  | raw byte stream, echo-stripped  |
//!
//! # Echo handling
//!
//! After each `write_msgs` call the driver adds the total bytes written to
//! `echo_pending`.  The next `read_msgs` call discards exactly that many bytes
//! from the head of the receive stream before delivering data to the application.

pub const META: super::DeviceMeta = super::DeviceMeta {
    slug: "ftdi-kline",
    vendor: "FTDI",
    name: "OPTA: FTDI K-Line Adapter",
    key: "OPTA_FTDI_KLine_Adapter",
    protocols: super::PROTO_ISO9141 | super::PROTO_ISO14230,
};

#[cfg(feature = "device-ftdi-kline")]
pub use self::imp::*;

#[cfg(feature = "device-ftdi-kline")]
mod imp {

    use std::sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    };
    use std::time::{Duration, Instant};

    use crate::backends::serial::SerialTransport;
    use crate::device::Device;
    use crate::error::DeviceError;
    use crate::error::TransportError;
    use crate::transport::Transport;
    use crate::types::{Filter, IoctlData, Msg, ProgrammingTarget, VersionInfo};

    // ── J2534 constants ───────────────────────────────────────────────────────────

    const PROTOCOL_ISO9141: u32 = 0x03;
    const PROTOCOL_ISO14230: u32 = 0x04;
    const PASS_FILTER: u32 = 0x00000001;
    const BLOCK_FILTER: u32 = 0x00000002;

    // ── Hardware / transport constants ────────────────────────────────────────────

    const FTDI_VID: u16 = 0x0403;
    /// K-Line default; overridden by the baud_rate argument to connect().
    const DEFAULT_BAUD: u32 = 10_400;
    const SERIAL_TIMEOUT: Duration = Duration::from_millis(100);
    const MAX_FILTERS: usize = 8;

    const DEVICE_ID: u32 = 1;
    const CHANNEL_ID: u32 = 1;
    const DLL_VERSION: &str = env!("CARGO_PKG_VERSION");

    const IOCTL_GET_CONFIG: u32 = 0x01;
    const IOCTL_SET_CONFIG: u32 = 0x02;
    const IOCTL_FIVE_BAUD_INIT: u32 = 0x04;
    const IOCTL_FAST_INIT: u32 = 0x05;

    // ── Port discovery ────────────────────────────────────────────────────────────

    fn find_ftdi_ports() -> Vec<String> {
        crate::discover::find_serial_ports(Some(FTDI_VID))
    }

    // ── Soft filters ──────────────────────────────────────────────────────────────

    #[derive(Clone)]
    struct KlineFilter {
        filter_type: u32,
        mask: Vec<u8>,
        pattern: Vec<u8>,
    }

    /// Returns `true` if `data` should be delivered to the application.
    ///
    /// Mask and pattern are compared byte-by-byte against the leading bytes of
    /// `data`.  BLOCK_FILTERs take priority; at least one PASS_FILTER must match
    /// and no BLOCK_FILTER may match.  Empty filter list → block everything.
    fn passes_filters(data: &[u8], filters: &[(u32, KlineFilter)]) -> bool {
        if filters.is_empty() {
            return false;
        }
        let mut any_pass = false;
        for (_, f) in filters {
            let len = f.mask.len().min(f.pattern.len()).min(data.len());
            let hit = (0..len).all(|i| (data[i] & f.mask[i]) == (f.pattern[i] & f.mask[i]));
            match f.filter_type {
                BLOCK_FILTER if hit => return false,
                PASS_FILTER if hit => any_pass = true,
                _ => {}
            }
        }
        any_pass
    }

    // ── Receive buffer ────────────────────────────────────────────────────────────

    struct RxBuf {
        data: Vec<u8>,
        pos: usize,
    }

    impl RxBuf {
        fn new() -> Self {
            Self {
                data: Vec::with_capacity(256),
                pos: 0,
            }
        }
        fn clear(&mut self) {
            self.data.clear();
            self.pos = 0;
        }
        fn available(&self) -> usize {
            self.data.len() - self.pos
        }

        fn skip(&mut self, n: usize) {
            self.pos = (self.pos + n).min(self.data.len());
        }

        fn extend(&mut self, bytes: &[u8]) {
            if self.pos > 512 {
                self.data.drain(..self.pos);
                self.pos = 0;
            }
            self.data.extend_from_slice(bytes);
        }

        fn take_available(&mut self) -> Vec<u8> {
            let v = self.data[self.pos..].to_vec();
            self.pos = self.data.len();
            v
        }
    }

    // ── Echo drain ────────────────────────────────────────────────────────────────

    /// Discards `needed` bytes from the RX stream — the K-Line loopback echo of
    /// bytes just transmitted.  Called from `write_msgs` only.
    fn drain_echo(needed: usize, buf: &mut RxBuf, rx: &mpsc::Receiver<Vec<u8>>) {
        let mut remaining = needed;
        let deadline = Instant::now() + SERIAL_TIMEOUT;
        loop {
            let drop_n = buf.available().min(remaining);
            if drop_n > 0 {
                buf.skip(drop_n);
                remaining -= drop_n;
            }
            if remaining == 0 {
                break;
            }
            let wait = deadline.saturating_duration_since(Instant::now());
            if wait.is_zero() {
                break;
            }
            match rx.recv_timeout(wait) {
                Ok(chunk) => {
                    buf.extend(&chunk);
                    while let Ok(c) = rx.try_recv() {
                        buf.extend(&c);
                    }
                }
                Err(_) => break,
            }
        }
    }

    // ── Receive one message ───────────────────────────────────────────────────────

    /// Returns all currently buffered bytes as one `Msg`, waiting up to `deadline`
    /// for the first byte if the buffer is empty.  Returns `None` on timeout.
    fn recv_kline_msg(
        protocol_id: u32,
        buf: &mut RxBuf,
        rx: &mpsc::Receiver<Vec<u8>>,
        deadline: Option<Instant>,
    ) -> Result<Option<Msg>, DeviceError> {
        while let Ok(chunk) = rx.try_recv() {
            buf.extend(&chunk);
        }

        if buf.available() > 0 {
            let data = buf.take_available();
            return Ok(Some(Msg {
                protocol_id,
                data,
                ..Default::default()
            }));
        }

        let wait = match deadline {
            Some(d) => {
                let now = Instant::now();
                if now >= d {
                    return Ok(None);
                }
                d.duration_since(now).min(SERIAL_TIMEOUT)
            }
            None => return Ok(None),
        };

        match rx.recv_timeout(wait) {
            Ok(chunk) => {
                buf.extend(&chunk);
                while let Ok(c) = rx.try_recv() {
                    buf.extend(&c);
                }
                if buf.available() > 0 {
                    let data = buf.take_available();
                    return Ok(Some(Msg {
                        protocol_id,
                        data,
                        ..Default::default()
                    }));
                }
                Ok(None)
            }
            Err(_) => Ok(None),
        }
    }

    // ── K-Line init helpers ───────────────────────────────────────────────────────

    /// Read exactly one byte, returning `DeviceError::Internal` on timeout.
    fn read_byte(t: &mut SerialTransport) -> Result<u8, DeviceError> {
        let mut b = [0u8; 1];
        loop {
            match t.read(&mut b) {
                Ok(1) => return Ok(b[0]),
                Ok(_) => {}
                Err(TransportError::Timeout) => {
                    return Err(DeviceError::Internal("K-Line init timeout".to_owned()));
                }
                Err(e) => return Err(DeviceError::Transport(e)),
            }
        }
    }

    /// ISO 9141-2 5-baud slow init.
    ///
    /// Bit-bangs `addr` at 5 baud using BREAK/CLEAR, then reads the sync byte
    /// (0x55) and two keyword bytes from the ECU, sends the complement of KB2,
    /// and returns [KB1, KB2].
    fn do_five_baud_init(t: &mut SerialTransport, addr: u8) -> Result<[u8; 2], DeviceError> {
        let _ = t.flush();

        // W5: bus idle before address (300 ms)
        std::thread::sleep(Duration::from_millis(300));

        // Send address byte at 5 baud (200 ms / bit): start + 8 data + stop
        t.set_break()?;
        std::thread::sleep(Duration::from_millis(200)); // start bit (LOW)
        for i in 0..8u8 {
            if (addr >> i) & 1 == 0 {
                t.set_break()?
            } else {
                t.clear_break()?
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        t.clear_break()?;
        std::thread::sleep(Duration::from_millis(200)); // stop bit (HIGH)

        // Flush the ~2 seconds of garbage the UART received during bit-bang
        let _ = t.clear_input_buffer();

        // W1: up to 300 ms for ECU to respond with sync
        t.set_timeout(Duration::from_millis(400))?;

        let sync = read_byte(t)?;
        if sync != 0x55 {
            let _ = t.set_timeout(SERIAL_TIMEOUT);
            return Err(DeviceError::Internal(format!(
                "5-baud init: expected 0x55 sync, got 0x{sync:02X}"
            )));
        }
        let kb1 = read_byte(t)?;
        let kb2 = read_byte(t)?;

        // W4 (50 ms) then send complement of KB2
        std::thread::sleep(Duration::from_millis(70));
        t.write_all(&[!kb2])?;
        t.flush()?;

        let _ = read_byte(t); // drain echo of ~KB2 (non-fatal)
        let _ = read_byte(t); // read ~KB1 confirmation from ECU (non-fatal)

        let _ = t.set_timeout(SERIAL_TIMEOUT);
        Ok([kb1, kb2])
    }

    /// ISO 14230-4 fast init via FTDI D2XX bit-bang mode.
    ///
    /// Closes the VCP port, opens the FTDI chip directly via D2XX, toggles the
    /// TXD pin (bit 0) LOW for `tinil_ms` then HIGH for `twup_ms` with precise
    /// timing, resets back to UART mode, then sends `wakeup` over the reopened
    /// serial port and returns the first ECU response.
    ///
    /// The VCP port must already be closed (transport dropped) before calling.
    /// Returns `(keyword_bytes, reopened_transport)`.
    fn do_fast_init_bitbang(
        port_name: &str,
        baud: u32,
        wakeup: &[u8],
        tinil_ms: u64,
        twup_ms: u64,
        ftdi_serial: Option<&str>,
    ) -> Result<Vec<u8>, DeviceError> {
        use libftd2xx::{BitMode, Ftdi, FtdiCommon};

        // Open by serial number when available so multi-device setups use the right chip.
        let mut ft = match ftdi_serial {
            Some(s) => Ftdi::with_serial_number(s).map_err(|e| {
                DeviceError::Internal(format!("FTDI D2XX open (serial {s}) failed: {e:?}"))
            })?,
            None => Ftdi::new()
                .map_err(|e| DeviceError::Internal(format!("FTDI D2XX open failed: {e:?}")))?,
        };

        // Reduce latency timer to 1 ms so pin writes reach the chip promptly.
        ft.set_latency_timer(Duration::from_millis(1))
            .map_err(|e| DeviceError::Internal(format!("FTDI set_latency_timer failed: {e:?}")))?;

        // Async bit-bang mode: all 8 pins as outputs (mask = 0xFF).
        ft.set_bit_mode(0xFF, BitMode::AsyncBitbang)
            .map_err(|e| DeviceError::Internal(format!("FTDI set_bit_mode failed: {e:?}")))?;

        // TXD = bit 0.  LOW = 0x00, HIGH = 0xFF.
        ft.write_all(&[0x00])
            .map_err(|e| DeviceError::Internal(format!("FTDI write LOW failed: {e:?}")))?;
        std::thread::sleep(Duration::from_millis(tinil_ms));

        ft.write_all(&[0xFF])
            .map_err(|e| DeviceError::Internal(format!("FTDI write HIGH failed: {e:?}")))?;
        std::thread::sleep(Duration::from_millis(twup_ms));

        // Reset to UART mode before closing.
        let _ = ft.set_bit_mode(0x00, BitMode::Reset);
        drop(ft);

        // Brief pause so the VCP driver can reclaim the device.
        std::thread::sleep(Duration::from_millis(20));

        // Reopen as serial port, send wakeup, read response.
        let mut t = SerialTransport::open(port_name, baud, SERIAL_TIMEOUT)
            .map_err(DeviceError::Transport)?;

        let _ = t.clear_input_buffer();

        if !wakeup.is_empty() {
            t.write_all(wakeup)?;
            t.flush()?;
            // Drain loopback echo of the wakeup frame
            let mut discard = vec![0u8; wakeup.len()];
            let mut remaining = wakeup.len();
            let _ = t.set_timeout(Duration::from_millis(100));
            while remaining > 0 {
                match t.read(&mut discard[..remaining]) {
                    Ok(n) if n > 0 => remaining -= n,
                    _ => break,
                }
            }
        }

        // Read first ECU response (up to 300 ms).
        let _ = t.set_timeout(Duration::from_millis(300));
        let mut resp = Vec::new();
        let mut tmp = [0u8; 256];
        loop {
            match t.read(&mut tmp) {
                Ok(n) if n > 0 => resp.extend_from_slice(&tmp[..n]),
                _ => break,
            }
        }
        let _ = t.set_timeout(SERIAL_TIMEOUT);

        // Stash the reopened transport back — caller picks it up via return value.
        Ok(resp)
    }

    // ── Channel state ─────────────────────────────────────────────────────────────

    struct KlineChannel {
        protocol_id: u32,
        filters: Vec<(u32, KlineFilter)>,
        next_filter_id: u32,
    }

    // ── Device ────────────────────────────────────────────────────────────────────

    pub struct FtdiKlineDevice {
        port_name: String,
        /// FTDI USB serial number resolved at open() time, used by D2XX bit-bang
        /// to open the exact device regardless of enumeration order.
        ftdi_serial: Option<String>,
        transport: Option<SerialTransport>,
        channel: Option<KlineChannel>,
        last_error: String,
        rx_buf: RxBuf,
        rx_chan: Option<mpsc::Receiver<Vec<u8>>>,
        rx_thread: Option<std::thread::JoinHandle<()>>,
        rx_stop: Option<Arc<AtomicBool>>,
        current_baud: u32,
    }

    impl FtdiKlineDevice {
        pub fn new() -> Self {
            Self {
                port_name: String::new(),
                ftdi_serial: None,
                transport: None,
                channel: None,
                last_error: String::new(),
                rx_buf: RxBuf::new(),
                rx_chan: None,
                rx_thread: None,
                rx_stop: None,
                current_baud: 0,
            }
        }

        pub fn with_port(port: impl Into<String>) -> Self {
            Self {
                port_name: port.into(),
                ..Self::new()
            }
        }

        fn open_serial(&mut self, baud: u32) -> Result<(), DeviceError> {
            // Signal any running reader thread to stop, then join it.
            if let Some(flag) = self.rx_stop.take() {
                flag.store(true, Ordering::Relaxed);
            }
            drop(self.rx_chan.take());
            if let Some(h) = self.rx_thread.take() {
                let _ = h.join();
            }
            self.transport = None;
            self.rx_buf.clear();

            let t = SerialTransport::open(&self.port_name, baud, SERIAL_TIMEOUT)?;
            let (rx, handle, stop) = t.spawn_reader().map_err(DeviceError::Transport)?;
            self.transport = Some(t);
            self.rx_chan = Some(rx);
            self.rx_thread = Some(handle);
            self.rx_stop = Some(stop);
            self.current_baud = baud;
            Ok(())
        }

        fn stop_reader(&mut self) {
            if let Some(flag) = self.rx_stop.take() {
                flag.store(true, Ordering::Relaxed);
            }
            drop(self.rx_chan.take());
            if let Some(h) = self.rx_thread.take() {
                let _ = h.join();
            }
            self.rx_buf.clear();
        }

        fn start_reader(&mut self) {
            if let Some(t) = &self.transport {
                if let Ok((rx, handle, stop)) = t.spawn_reader() {
                    self.rx_chan = Some(rx);
                    self.rx_thread = Some(handle);
                    self.rx_stop = Some(stop);
                }
            }
        }

        fn five_baud_init_impl(&mut self, addr: u8) -> Result<[u8; 2], DeviceError> {
            self.stop_reader();
            let result = {
                let t = self.transport.as_mut().ok_or(DeviceError::NotConnected)?;
                do_five_baud_init(t, addr)
            };
            self.start_reader();
            result
        }

        fn fast_init_impl(&mut self, wakeup: &[u8]) -> Result<Vec<u8>, DeviceError> {
            self.stop_reader();
            // Drop the VCP port so D2XX can open the FTDI device.
            self.transport = None;

            let result = do_fast_init_bitbang(
                &self.port_name,
                self.current_baud,
                wakeup,
                25, // TINIL ms
                50, // TWUP ms
                self.ftdi_serial.as_deref(),
            );

            // Reopen the serial port (bit-bang impl already did it internally,
            // but we still need a SerialTransport in self for subsequent use).
            match SerialTransport::open(&self.port_name, self.current_baud, SERIAL_TIMEOUT) {
                Ok(t) => self.transport = Some(t),
                Err(e) => {
                    // Propagate the open error if the init also failed, otherwise
                    // keep the init result and report the open error.
                    return Err(DeviceError::Transport(e));
                }
            }
            self.start_reader();
            result
        }
    }

    // ── Device trait ──────────────────────────────────────────────────────────────

    impl Device for FtdiKlineDevice {
        fn open(&mut self, name: Option<&str>) -> Result<u32, DeviceError> {
            let port = if !self.port_name.is_empty() {
                self.port_name.clone()
            } else if let Some(n) = name.filter(|s| !s.is_empty()) {
                n.to_owned()
            } else {
                let ports = find_ftdi_ports();
                if ports.is_empty() {
                    return Err(DeviceError::Internal(
                        "No FTDI K-Line device found".to_owned(),
                    ));
                }
                crate::discover::select_port(&ports)?
            };
            self.port_name = port;
            self.ftdi_serial = crate::discover::port_to_ftdi_serial(&self.port_name);
            self.open_serial(DEFAULT_BAUD)?;
            Ok(DEVICE_ID)
        }

        fn close(&mut self, device_id: u32) -> Result<(), DeviceError> {
            if device_id != DEVICE_ID {
                return Err(DeviceError::InvalidDeviceId);
            }
            self.channel = None;
            if let Some(flag) = self.rx_stop.take() {
                flag.store(true, Ordering::Relaxed);
            }
            drop(self.rx_chan.take());
            if let Some(h) = self.rx_thread.take() {
                let _ = h.join();
            }
            self.transport = None;
            self.current_baud = 0;
            Ok(())
        }

        fn connect(
            &mut self,
            device_id: u32,
            protocol_id: u32,
            _flags: u32,
            baud_rate: u32,
        ) -> Result<u32, DeviceError> {
            if device_id != DEVICE_ID || self.transport.is_none() {
                return Err(DeviceError::InvalidDeviceId);
            }
            if protocol_id != PROTOCOL_ISO9141 && protocol_id != PROTOCOL_ISO14230 {
                return Err(DeviceError::InvalidProtocolId);
            }
            if self.channel.is_some() {
                return Err(DeviceError::ExceededLimit);
            }

            if baud_rate != self.current_baud {
                self.open_serial(baud_rate)?;
            } else {
                if let Some(rx) = &self.rx_chan {
                    while rx.try_recv().is_ok() {}
                }
                self.rx_buf.clear();
            }

            self.channel = Some(KlineChannel {
                protocol_id,
                filters: Vec::new(),
                next_filter_id: 1,
            });
            Ok(CHANNEL_ID)
        }

        fn disconnect(&mut self, channel_id: u32) -> Result<(), DeviceError> {
            if channel_id != CHANNEL_ID || self.channel.is_none() {
                return Err(DeviceError::InvalidChannelId);
            }
            self.channel = None;
            Ok(())
        }

        fn read_msgs(
            &mut self,
            channel_id: u32,
            count: u32,
            timeout_ms: u32,
        ) -> Result<Vec<Msg>, DeviceError> {
            if channel_id != CHANNEL_ID || self.channel.is_none() {
                return Err(DeviceError::InvalidChannelId);
            }
            if self.transport.is_none() {
                return Err(DeviceError::NotConnected);
            }

            let rx_chan = self.rx_chan.as_ref().ok_or(DeviceError::NotConnected)?;
            let ch = self.channel.as_mut().unwrap();

            let mut msgs = Vec::new();
            if count == 0 {
                return Ok(msgs);
            }

            let protocol_id = ch.protocol_id;
            let filters = &ch.filters;

            let deadline = if timeout_ms > 0 {
                Some(Instant::now() + Duration::from_millis(timeout_ms as u64))
            } else {
                None
            };

            loop {
                if msgs.len() >= count as usize {
                    break;
                }
                if let Some(d) = deadline {
                    if Instant::now() >= d {
                        break;
                    }
                }

                match recv_kline_msg(protocol_id, &mut self.rx_buf, rx_chan, deadline)? {
                    None => {
                        if deadline.is_none() {
                            break;
                        }
                    }
                    Some(msg) => {
                        if passes_filters(&msg.data, filters) {
                            msgs.push(msg);
                        }
                    }
                }
            }

            Ok(msgs)
        }

        fn write_msgs(
            &mut self,
            channel_id: u32,
            msgs: &[Msg],
            _timeout_ms: u32,
        ) -> Result<u32, DeviceError> {
            if channel_id != CHANNEL_ID || self.channel.is_none() {
                return Err(DeviceError::InvalidChannelId);
            }

            let transport = self.transport.as_mut().ok_or(DeviceError::NotConnected)?;
            let rx_chan = self.rx_chan.as_ref().ok_or(DeviceError::NotConnected)?;
            let rx_buf = &mut self.rx_buf;

            let mut sent = 0u32;
            for msg in msgs {
                transport.write_all(&msg.data)?;
                transport.flush()?;
                drain_echo(msg.data.len(), rx_buf, rx_chan);
                sent += 1;
            }
            Ok(sent)
        }

        fn start_periodic_msg(
            &mut self,
            _channel_id: u32,
            _msg: &Msg,
            _interval_ms: u32,
        ) -> Result<u32, DeviceError> {
            Err(DeviceError::NotSupported)
        }

        fn stop_periodic_msg(&mut self, _channel_id: u32, _msg_id: u32) -> Result<(), DeviceError> {
            Err(DeviceError::NotSupported)
        }

        fn start_msg_filter(
            &mut self,
            channel_id: u32,
            filter: &Filter,
        ) -> Result<u32, DeviceError> {
            if channel_id != CHANNEL_ID {
                return Err(DeviceError::InvalidChannelId);
            }
            let ch = self.channel.as_mut().ok_or(DeviceError::InvalidChannelId)?;

            if filter.filter_type != PASS_FILTER && filter.filter_type != BLOCK_FILTER {
                return Err(DeviceError::NotSupported);
            }
            if ch.filters.len() >= MAX_FILTERS {
                return Err(DeviceError::ExceededLimit);
            }

            let id = ch.next_filter_id;
            ch.next_filter_id += 1;
            ch.filters.push((
                id,
                KlineFilter {
                    filter_type: filter.filter_type,
                    mask: filter.mask.data.clone(),
                    pattern: filter.pattern.data.clone(),
                },
            ));
            Ok(id)
        }

        fn stop_msg_filter(&mut self, channel_id: u32, filter_id: u32) -> Result<(), DeviceError> {
            if channel_id != CHANNEL_ID {
                return Err(DeviceError::InvalidChannelId);
            }
            let ch = self.channel.as_mut().ok_or(DeviceError::InvalidChannelId)?;
            let before = ch.filters.len();
            ch.filters.retain(|(id, _)| *id != filter_id);
            if ch.filters.len() == before {
                return Err(DeviceError::InvalidChannelId);
            }
            Ok(())
        }

        fn set_programming_voltage(
            &mut self,
            _device_id: u32,
            _target: &ProgrammingTarget,
            _voltage_mv: u32,
        ) -> Result<(), DeviceError> {
            Err(DeviceError::NotSupported)
        }

        fn read_version(&self, device_id: u32) -> Result<VersionInfo, DeviceError> {
            if self.transport.is_none() || device_id != DEVICE_ID {
                return Err(DeviceError::InvalidDeviceId);
            }
            Ok(VersionInfo {
                firmware: "unknown".to_owned(),
                dll: DLL_VERSION.to_owned(),
                api: "04.04".to_owned(),
            })
        }

        fn get_last_error(&self) -> String {
            self.last_error.clone()
        }

        fn ioctl(
            &mut self,
            _control_target: u32,
            ioctl_id: u32,
            input: Option<&IoctlData>,
        ) -> Result<Option<IoctlData>, DeviceError> {
            match ioctl_id {
                IOCTL_SET_CONFIG => {
                    if let Some(IoctlData::Config(params)) = input {
                        for p in params {
                            // DATA_RATE = 0x01
                            if p.parameter == 0x01 && p.value > 0 && p.value != self.current_baud {
                                self.open_serial(p.value)?;
                            }
                        }
                    }
                    Ok(None)
                }
                IOCTL_GET_CONFIG => Ok(None),
                IOCTL_FIVE_BAUD_INIT => {
                    let addr = match input {
                        Some(IoctlData::Bytes(b)) if !b.is_empty() => b[0],
                        _ => return Err(DeviceError::InvalidParam { param: 0, value: 0 }),
                    };
                    let kw = self.five_baud_init_impl(addr)?;
                    Ok(Some(IoctlData::Bytes(vec![kw[0], kw[1]])))
                }
                IOCTL_FAST_INIT => {
                    let wakeup = match input {
                        Some(IoctlData::Bytes(b)) => b.clone(),
                        _ => Vec::new(),
                    };
                    let resp = self.fast_init_impl(&wakeup)?;
                    Ok(Some(IoctlData::Bytes(resp)))
                }
                _ => Err(DeviceError::NotSupported),
            }
        }
    }
} // mod imp
