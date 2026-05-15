//! Seeed Studio USB-CAN Analyzer — and compatible clones.
//!
//! These devices appear as a USB virtual COM port and implement a simple
//! binary framing protocol at a fixed 2 Mbit/s serial baud rate.  They are
//! widely available for around $3 USD and support raw CAN at speeds up to
//! 1 Mbit/s with standard (11-bit) or extended (29-bit) arbitration IDs.
//!
//! Enable with `--features device-seeedstudio`.
//!
//! # Supported J2534 protocols
//!
//! | Protocol ID | Name | Notes |
//! |-------------|------|-------|
//! | 0x05 | CAN | raw CAN frames, STD and EXT IDs |
//! | 0x06 | ISO 15765 | software ISO-TP layer on top of raw CAN |
//!
//! # Hardware limits
//!
//! - One CAN channel at a time (CAN or ISO 15765, not both simultaneously)
//! - Up to 8 simultaneous software filters per channel
//! - No hardware timestamps — `Msg.timestamp` is always 0
//! - No periodic message support
//! - No programming voltage
//!
//! # Serial framing
//!
//! Two frame types exist on the wire:
//!
//! **Control frame** (20 bytes total):
//! ```text
//! [AA] [55] [cmd] [16 bytes payload] [crc]
//! crc = sum(bytes[2..19]) & 0xFF
//! ```
//!
//! **Variable-length CAN data frame** (default):
//! ```text
//! [AA] [type] [id: 2 or 4 bytes LE] [data: 0–8 bytes] [55]
//! type = 0xC0 | ext_flag(bit5) | rtr_flag(bit4) | dlc(bits3:0)
//! ```
//!
//! **Fixed 20-byte CAN data frame** (selected with `with_fixed_frames()`):
//! ```text
//! [AA][55][01][frame_type][frame_format][id: 4 bytes LE][dlc][data: 8 bytes][00][crc]
//! frame_type = 0x01 standard, 0x02 extended
//! frame_format = 0x01 data, 0x02 remote
//! crc = sum(bytes[2..=18]) & 0xFF
//! ```
//!
//! The second byte after `AA` distinguishes the types in variable mode: `0x55` →
//! control frame; `≥ 0xC0` → CAN data frame.  In fixed mode all frames
//! (control and CAN data) begin `[AA][55]`; byte 2 (TYPE) identifies them.
//!
//! # J2534 message layout
//!
//! For both CAN and ISO 15765 channels, `Msg.data[0..4]` carries the 32-bit
//! CAN arbitration ID in **big-endian** order, followed by the payload.
//! For ISO 15765 the payload is the fully-reassembled UDS body; the ISO-TP
//! framing (PCI bytes, FC frames) is handled transparently by this driver.

use std::time::{Duration, Instant};

use crate::backends::serial::SerialTransport;
use crate::device::Device;
use crate::error::{DeviceError, TransportError};
use crate::isotp::{IsoTpLayer, RawCan};
use crate::transport::Transport;
use crate::types::{Filter, IoctlData, Msg, ProgrammingTarget, VersionInfo};

fn debug_log(msg: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open("C:\\Users\\Ryan\\j2534_debug.log")
    {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let _ = writeln!(f, "[{}] {}", now, msg);
    }
}

// ── J2534 constants ───────────────────────────────────────────────────────────

const PROTOCOL_CAN: u32 = 0x05;
const PROTOCOL_ISO15765: u32 = 0x06;

/// J2534 `Flags` / `TxFlags` bit: use 29-bit extended CAN ID.
const CAN_29BIT_ID: u32 = 0x0100;

const PASS_FILTER: u32 = 0x00000001;
const BLOCK_FILTER: u32 = 0x00000002;
/// Flow-control filter for ISO 15765 channels.
const FLOW_CONTROL_FILTER: u32 = 0x00000003;

// ── Seeed serial protocol constants ──────────────────────────────────────────

const SERIAL_BAUD: u32 = 2_000_000;
/// Per-read() call timeout. Short so idle polls return quickly.
const SERIAL_TIMEOUT: Duration = Duration::from_millis(5);
/// Max time to wait for all bytes of a frame after the start byte is seen.
const FRAME_TIMEOUT: Duration = Duration::from_millis(100);
const FRAME_START: u8 = 0xAA;
const CTRL_MARKER: u8 = 0x55;
const CMD_INIT: u8 = 0x12;
const FRAME_TYPE_STD: u8 = 0x01;
const FRAME_TYPE_EXT: u8 = 0x02;
const OP_NORMAL: u8 = 0x00;
#[allow(dead_code)]
const OP_SILENT: u8 = 0x02;
const CAN_BASE: u8 = 0xC0;
const TYPE_EXT: u8 = 0x20;
const TYPE_RTR: u8 = 0x10;
const CTRL_LEN: usize = 20;
const MAX_FILTERS: usize = 8;
const CH340_VID: u16 = 0x1A86;

// ── COM port discovery ────────────────────────────────────────────────────────

fn find_ch340_ports() -> Vec<String> {
    crate::discover::find_serial_ports(Some(CH340_VID))
}

// ── Baud rate table ───────────────────────────────────────────────────────────

fn baud_to_code(baud: u32) -> Option<u8> {
    match baud {
        1_000_000 => Some(0x01),
          800_000 => Some(0x02),
          500_000 => Some(0x03),
          400_000 => Some(0x04),
          250_000 => Some(0x05),
          200_000 => Some(0x06),
          125_000 => Some(0x07),
          100_000 => Some(0x08),
           50_000 => Some(0x09),
           20_000 => Some(0x0A),
           10_000 => Some(0x0B),
            5_000 => Some(0x0C),
        _         => None,
    }
}

// ── Software filtering (CAN channels) ────────────────────────────────────────

#[derive(Clone)]
struct SoftFilter {
    filter_type: u32,
    mask: u32,
    pattern: u32,
}

/// Returns `true` if `can_id` should be delivered to the application.
///
/// BLOCK_FILTERs have priority; a message passes only when at least one
/// PASS_FILTER matches AND no BLOCK_FILTER matches.  No filters → block all.
fn passes_filters(can_id: u32, filters: &[(u32, SoftFilter)]) -> bool {
    if filters.is_empty() { return false; }
    let mut any_pass = false;
    for (_, f) in filters {
        let hit = (can_id & f.mask) == (f.pattern & f.mask);
        match f.filter_type {
            BLOCK_FILTER if hit => return false,
            PASS_FILTER  if hit => any_pass = true,
            _                   => {}
        }
    }
    any_pass
}

/// Parse a big-endian CAN ID out of the first bytes of a J2534 filter `Msg`.
fn can_id_from_filter_msg(msg: &Msg) -> u32 {
    match msg.data.len() {
        0 => 0,
        1 => msg.data[0] as u32,
        2 => u32::from_be_bytes([0, 0, msg.data[0], msg.data[1]]),
        3 => u32::from_be_bytes([0, msg.data[0], msg.data[1], msg.data[2]]),
        _ => u32::from_be_bytes([msg.data[0], msg.data[1], msg.data[2], msg.data[3]]),
    }
}

// ── Channel state ─────────────────────────────────────────────────────────────

enum ChannelKind {
    Can {
        filters:        Vec<(u32, SoftFilter)>,
        next_filter_id: u32,
    },
    IsoTp(IsoTpLayer),
}

struct Channel {
    baud_code: u8,
    ext_id:    bool,
    kind:      ChannelKind,
}

// ── Transport helpers (free functions) ────────────────────────────────────────

/// Read `buf.len()` bytes exactly, retrying on serial timeouts until `FRAME_TIMEOUT`.
///
/// `Ok(0)` and `TransportError::Timeout` mean "no data yet" — we retry rather
/// than giving up, because frame bytes can arrive across multiple USB transfers.
/// A real I/O error is propagated immediately.
fn read_exact(t: &mut SerialTransport, buf: &mut [u8]) -> Result<(), DeviceError> {
    let deadline = Instant::now() + FRAME_TIMEOUT;
    let mut pos = 0;
    while pos < buf.len() {
        if Instant::now() >= deadline {
            return Err(DeviceError::NotConnected);
        }
        match t.read(&mut buf[pos..]) {
            Ok(0) | Err(TransportError::Timeout) => {} // no data yet — retry
            Err(e) => return Err(DeviceError::Transport(e)),
            Ok(n)  => pos += n,
        }
    }
    Ok(())
}

/// Send one CAN frame to the Seeed device.
///
/// `fixed_frames = true`: uses the fixed 20-byte protocol
/// `[AA][55][01][frame_type][frame_format][id 4B LE][dlc][data 8B][00][crc]`.
///
/// `fixed_frames = false` (default): uses the variable-length protocol
/// `[AA][type][id 2 or 4B LE][data 0–8B][55]`.
fn send_can_frame(t: &mut SerialTransport, msg: &Msg, fixed_frames: bool) -> Result<(), DeviceError> {
    let ext_id = (msg.tx_flags & CAN_29BIT_ID) != 0;
    if msg.data.len() < 4 {
        return Err(DeviceError::InvalidParam { param: 0, value: msg.data.len() as u32 });
    }
    let arb_id  = u32::from_be_bytes([msg.data[0], msg.data[1], msg.data[2], msg.data[3]]);
    let payload = &msg.data[4..];
    let dlc     = payload.len().min(8);

    if fixed_frames {
        // Fixed 20-byte protocol:
        // [AA][55][01][frame_type][frame_format][id_b0..b3 LE][dlc][data8][00][crc]
        let frame_type = if ext_id { FRAME_TYPE_EXT } else { FRAME_TYPE_STD };
        let mut data8  = [0u8; 8];
        data8[..dlc].copy_from_slice(&payload[..dlc]);
        let mut f = [0u8; CTRL_LEN];
        f[0]  = FRAME_START;
        f[1]  = CTRL_MARKER;
        f[2]  = 0x01;           // TYPE: CAN data
        f[3]  = frame_type;
        f[4]  = 0x01;           // frame format: data frame
        f[5..9].copy_from_slice(&arb_id.to_le_bytes());
        f[9]  = dlc as u8;
        f[10..18].copy_from_slice(&data8);
        f[18] = 0x00;           // reserve
        let crc: u8 = f[2..19].iter().fold(0u8, |a, &b| a.wrapping_add(b));
        f[19] = crc;
        t.write_all(&f)?;
    } else {
        // Variable-length protocol:
        // [AA][type][id 2 or 4B LE][data 0-8B][55]
        let mut type_byte = CAN_BASE | (dlc as u8);
        if ext_id { type_byte |= TYPE_EXT; }
        let wire_id_len = if ext_id { 4 } else { 2 };
        let mut frame = Vec::with_capacity(2 + wire_id_len + dlc + 1);
        frame.push(FRAME_START);
        frame.push(type_byte);
        if ext_id { frame.extend_from_slice(&arb_id.to_le_bytes()); }
        else       { frame.extend_from_slice(&(arb_id as u16).to_le_bytes()); }
        frame.extend_from_slice(&payload[..dlc]);
        frame.push(CTRL_MARKER);
        t.write_all(&frame)?;
    }
    t.flush()?;
    std::thread::sleep(Duration::from_micros(500));
    Ok(())
}

/// Parse the body of a Seeed frame after the 0xAA start byte has been consumed.
///
/// Returns `Err` on any read failure or framing error; the caller maps this to
/// `Ok(None)` so the receive loop can resync rather than aborting the session.
///
/// `fixed_frames = true`: expects the fixed 20-byte protocol — byte 1 is always
/// `0x55`, byte 2 (TYPE) identifies CAN data (`0x01`) vs control response (skip).
///
/// `fixed_frames = false`: byte 1 is either `0x55` (control, skip) or `≥ 0xC0`
/// (variable-length CAN data frame).
fn recv_frame_body(t: &mut SerialTransport, fixed_frames: bool) -> Result<Option<Msg>, DeviceError> {
    let mut b = [0u8; 1];

    // Read byte 1 (the byte immediately after 0xAA) — retry on timeout.
    read_exact(t, &mut b)?;

    if b[0] == CTRL_MARKER {
        if fixed_frames {
            // Fixed 20-byte protocol: [AA][55][TYPE][17 bytes].
            // Read TYPE byte to distinguish CAN data (0x01) from control response.
            let mut type_buf = [0u8; 1];
            read_exact(t, &mut type_buf)?;
            if type_buf[0] != 0x01 {
                // Control response — skip remaining 17 bytes and return.
                let mut rest = [0u8; 17];
                read_exact(t, &mut rest)?;
                return Ok(None);
            }
            // CAN data frame — bytes 3-19 (17 bytes):
            //   [3] frame_type  [4] frame_format  [5..8] id LE
            //   [9] dlc  [10..17] data8  [18] reserve  [19] crc
            let mut buf = [0u8; 17];
            read_exact(t, &mut buf)?;
            // CRC = sum(bytes[2..=18]) & 0xFF where byte 2 = TYPE (0x01).
            // A bad frame alignment will almost never produce a matching CRC.
            let expected_crc = (0x01u16 + buf[..16].iter().map(|&b| b as u16).sum::<u16>()) as u8;
            if expected_crc != buf[16] { return Ok(None); }
            let frame_type   = buf[0];
            let frame_format = buf[1];
            let arb_id       = u32::from_le_bytes([buf[2], buf[3], buf[4], buf[5]]);
            let dlc          = (buf[6] as usize).min(8);
            let data8        = &buf[7..15];

            let ext_id = frame_type == FRAME_TYPE_EXT;
            let rtr    = frame_format == 0x02;

            let mut data = Vec::with_capacity(4 + dlc);
            data.extend_from_slice(&arb_id.to_be_bytes());
            data.extend_from_slice(&data8[..dlc]);

            let mut rx_status = 0u32;
            if ext_id { rx_status |= CAN_29BIT_ID; }
            if rtr    { rx_status |= 0x0020; }

            return Ok(Some(Msg {
                protocol_id:      PROTOCOL_CAN,
                msg_handle:       0,
                rx_status,
                tx_flags:         0,
                timestamp:        0,
                extra_data_index: (4 + dlc) as u32,
                data,
            }));
        } else {
            // Variable-length protocol: this is a 20-byte control response.
            // Skip the remaining 18 bytes (bytes 2-19) and return.
            let mut rest = [0u8; CTRL_LEN - 2];
            read_exact(t, &mut rest)?;
            return Ok(None);
        }
    }

    // Variable-length CAN data frame: byte 1 must be ≥ 0xC0.
    if b[0] < CAN_BASE { return Ok(None); }

    let type_byte = b[0];
    let dlc    = (type_byte & 0x0F) as usize;
    let dlc    = dlc.min(8);
    let rtr    = (type_byte & TYPE_RTR) != 0;
    let ext_id = (type_byte & TYPE_EXT) != 0;

    let arb_id: u32 = if ext_id {
        let mut id = [0u8; 4];
        read_exact(t, &mut id)?;
        u32::from_le_bytes(id)
    } else {
        let mut id = [0u8; 2];
        read_exact(t, &mut id)?;
        u16::from_le_bytes(id) as u32
    };

    let mut buf = vec![0u8; dlc];
    if dlc > 0 && !rtr { read_exact(t, &mut buf)?; }
    read_exact(t, &mut b)?;
    if b[0] != CTRL_MARKER { return Ok(None); } // end byte must be 0x55

    let mut data = Vec::with_capacity(4 + dlc);
    data.extend_from_slice(&arb_id.to_be_bytes());
    data.extend_from_slice(&buf);

    let mut rx_status = 0u32;
    if ext_id { rx_status |= CAN_29BIT_ID; }
    if rtr    { rx_status |= 0x0020; }

    Ok(Some(Msg {
        protocol_id:      PROTOCOL_CAN,
        msg_handle:       0,
        rx_status,
        tx_flags:         0,
        timestamp:        0,
        extra_data_index: (4 + dlc) as u32,
        data,
    }))
}

/// Try to read one CAN frame from the wire.
///
/// Returns `Ok(None)` when there is nothing to read yet (normal when idle).
/// Framing errors after the start byte are also `Ok(None)` — they do NOT
/// abort the caller's receive loop; the partial bytes are left in the serial
/// buffer and will be skipped naturally on the next call (they won't look
/// like a valid `0xAA` start byte).
///
/// Only genuine transport I/O errors (not timeout) on the very first byte
/// are returned as `Err`, indicating a lost connection.
fn recv_can_frame(t: &mut SerialTransport, fixed_frames: bool) -> Result<Option<Msg>, DeviceError> {
    let mut b = [0u8; 1];
    match t.read(&mut b) {
        Err(TransportError::Timeout) | Ok(0) => return Ok(None),
        Err(e)                               => return Err(DeviceError::Transport(e)),
        Ok(_)                                => {}
    }
    if b[0] != FRAME_START { return Ok(None); }

    // Any framing error after 0xAA → Ok(None), not Err.
    match recv_frame_body(t, fixed_frames) {
        Ok(msg) => Ok(msg),
        Err(_)  => Ok(None),
    }
}

// ── SeeedRawCan adapter ───────────────────────────────────────────────────────

/// Wraps a [`SerialTransport`] to implement [`RawCan`] for use with [`IsoTpLayer`].
struct SeeedRawCan<'a> {
    transport:    &'a mut SerialTransport,
    fixed_frames: bool,
}

impl RawCan for SeeedRawCan<'_> {
    fn send(&mut self, msg: &Msg) -> Result<(), DeviceError> {
        send_can_frame(self.transport, msg, self.fixed_frames)
    }
    fn recv(&mut self) -> Result<Option<Msg>, DeviceError> {
        recv_can_frame(self.transport, self.fixed_frames)
    }
}

// ── Device ────────────────────────────────────────────────────────────────────

const DEVICE_ID: u32 = 1;
const CHANNEL_ID: u32 = 1;
const DLL_VERSION: &str = env!("CARGO_PKG_VERSION");

pub struct SeeedDevice {
    port_name:    String,
    transport:    Option<SerialTransport>,
    channel:      Option<Channel>,
    last_error:   String,
    /// When `true`, uses the fixed 20-byte serial protocol for CAN data frames:
    /// `[AA][55][01][frame_type][frame_format][id 4B LE][dlc][8B data][00][crc]`.
    /// When `false` (default), uses the variable-length protocol:
    /// `[AA][type][id 2 or 4B LE][data 0–8B][55]`.
    pub fixed_frames: bool,
}

impl SeeedDevice {
    pub fn new() -> Self {
        Self {
            port_name:    String::new(),
            transport:    None,
            channel:      None,
            last_error:   String::new(),
            fixed_frames: false,
        }
    }

    pub fn with_port(port: impl Into<String>) -> Self {
        Self {
            port_name:    port.into(),
            transport:    None,
            channel:      None,
            last_error:   String::new(),
            fixed_frames: false,
        }
    }

    /// Switch to the fixed 20-byte serial protocol for CAN data frames.
    pub fn with_fixed_frames(mut self) -> Self {
        self.fixed_frames = true;
        self
    }

    fn transport_mut(&mut self) -> Result<&mut SerialTransport, DeviceError> {
        self.transport.as_mut().ok_or(DeviceError::NotConnected)
    }

    fn send_init(
        &mut self,
        baud_code: u8,
        ext_id: bool,
        filter_id: u32,
        mask_id: u32,
        op: u8,
    ) -> Result<(), DeviceError> {
        let t = self.transport_mut()?;
        let mut f = [0u8; CTRL_LEN];
        f[0] = FRAME_START;
        f[1] = CTRL_MARKER;
        f[2] = CMD_INIT;
        f[3] = baud_code;
        f[4] = if ext_id { FRAME_TYPE_EXT } else { FRAME_TYPE_STD };
        f[5..9].copy_from_slice(&filter_id.to_le_bytes());
        f[9..13].copy_from_slice(&mask_id.to_le_bytes());
        f[13] = op;
        f[14] = 0x01;
        let crc: u8 = f[2..19].iter().fold(0u8, |a, &b| a.wrapping_add(b));
        f[19] = crc;
        debug_log(&format!(
            "send_init: baud={:#04x} ext_id={} op={:#04x} crc={:#04x}",
            baud_code, ext_id, op, crc
        ));
        debug_log(&format!("send_init bytes: {:02X?}", &f[..]));
        t.write_all(&f)?;
        t.flush()?;
        debug_log("send_init: write+flush ok");
        std::thread::sleep(Duration::from_millis(100));
        Ok(())
    }
}

// ── Device trait ──────────────────────────────────────────────────────────────

impl Device for SeeedDevice {
    fn open(&mut self, name: Option<&str>) -> Result<u32, DeviceError> {
        let port = if !self.port_name.is_empty() {
            self.port_name.clone()
        } else if let Some(n) = name.filter(|s| !s.is_empty()) {
            n.to_owned()
        } else {
            let ports = find_ch340_ports();
            if ports.is_empty() {
                return Err(DeviceError::Internal(
                    "No CH340 (Seeed USB-CAN) device found".to_owned(),
                ));
            }
            crate::discover::select_port(&ports)?
        };
        self.port_name = port.clone();
        debug_log(&format!("open: opening port {} at {} baud", port, SERIAL_BAUD));
        let t = SerialTransport::open(&port, SERIAL_BAUD, SERIAL_TIMEOUT)?;
        self.transport = Some(t);
        debug_log("open: port opened ok");
        Ok(DEVICE_ID)
    }

    fn close(&mut self, device_id: u32) -> Result<(), DeviceError> {
        if device_id != DEVICE_ID { return Err(DeviceError::InvalidDeviceId); }
        self.channel   = None;
        self.transport = None;
        Ok(())
    }

    fn connect(
        &mut self,
        device_id: u32,
        protocol_id: u32,
        flags: u32,
        baud_rate: u32,
    ) -> Result<u32, DeviceError> {
        if device_id != DEVICE_ID || self.transport.is_none() {
            return Err(DeviceError::InvalidDeviceId);
        }
        if protocol_id != PROTOCOL_CAN && protocol_id != PROTOCOL_ISO15765 {
            return Err(DeviceError::InvalidProtocolId);
        }
        if self.channel.is_some() { return Err(DeviceError::ExceededLimit); }

        let baud_code = baud_to_code(baud_rate).ok_or(DeviceError::InvalidParam {
            param: 0x0001,
            value: baud_rate,
        })?;
        let ext_id = (flags & CAN_29BIT_ID) != 0;

        debug_log(&format!(
            "connect: protocol={:#x} flags={:#010x} baud_rate={} baud_code={:#04x} ext_id={}",
            protocol_id, flags, baud_rate, baud_code, ext_id
        ));

        // Purge any stale bytes that arrived before or during the previous
        // session so they don't corrupt the first frame we try to receive.
        if let Some(t) = self.transport.as_mut() {
            let _ = t.clear(); // non-fatal if unsupported
        }

        self.send_init(baud_code, ext_id, 0, 0, OP_NORMAL)?;

        let kind = if protocol_id == PROTOCOL_CAN {
            ChannelKind::Can { filters: Vec::new(), next_filter_id: 1 }
        } else {
            ChannelKind::IsoTp(IsoTpLayer::new())
        };

        self.channel = Some(Channel { baud_code, ext_id, kind });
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

        // Split borrow: transport and channel are separate fields of SeeedDevice.
        let fixed_frames = self.fixed_frames;
        let transport    = self.transport.as_mut().ok_or(DeviceError::NotConnected)?;
        let ch           = self.channel.as_mut().unwrap();

        match &mut ch.kind {
            ChannelKind::IsoTp(layer) => {
                let mut raw = SeeedRawCan { transport, fixed_frames };
                layer.recv_msgs(count, timeout_ms, &mut raw)
            }
            ChannelKind::Can { filters, .. } => {
                let mut msgs = Vec::new();
                if count == 0 { return Ok(msgs); }

                let deadline = if timeout_ms > 0 {
                    Some(Instant::now() + Duration::from_millis(timeout_ms as u64))
                } else {
                    None
                };

                loop {
                    if msgs.len() >= count as usize { break; }
                    if let Some(d) = deadline { if Instant::now() >= d { break; } }

                    match recv_can_frame(transport, fixed_frames)? {
                        None => { if deadline.is_none() { break; } }
                        Some(msg) => {
                            let arb_id = u32::from_be_bytes([
                                msg.data[0], msg.data[1], msg.data[2], msg.data[3],
                            ]);
                            if passes_filters(arb_id, filters) {
                                msgs.push(msg);
                            }
                        }
                    }
                }

                debug_log(&format!(
                    "read_msgs: returning {} msgs (timeout_ms={})", msgs.len(), timeout_ms
                ));
                Ok(msgs)
            }
        }
    }

    fn write_msgs(
        &mut self,
        channel_id: u32,
        msgs: &[Msg],
        timeout_ms: u32,
    ) -> Result<u32, DeviceError> {
        if channel_id != CHANNEL_ID || self.channel.is_none() {
            return Err(DeviceError::InvalidChannelId);
        }

        // Split borrow: transport and channel are separate fields of SeeedDevice.
        let fixed_frames = self.fixed_frames;
        let transport    = self.transport.as_mut().ok_or(DeviceError::NotConnected)?;

        // Purge accumulated bus traffic so the subsequent read_msgs only sees
        // frames that arrive after this request, not stale queue from other ECUs.
        let _ = transport.clear_rx();

        let ch           = self.channel.as_mut().unwrap();

        let mut sent = 0u32;
        match &mut ch.kind {
            ChannelKind::IsoTp(layer) => {
                let mut raw = SeeedRawCan { transport, fixed_frames };
                for msg in msgs {
                    layer.send_msg(msg, timeout_ms, &mut raw)?;
                    sent += 1;
                }
            }
            ChannelKind::Can { .. } => {
                for msg in msgs {
                    send_can_frame(transport, msg, fixed_frames)?;
                    sent += 1;
                }
            }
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
        if channel_id != CHANNEL_ID { return Err(DeviceError::InvalidChannelId); }
        let ch = self.channel.as_mut().ok_or(DeviceError::InvalidChannelId)?;

        match &mut ch.kind {
            ChannelKind::Can { filters, next_filter_id } => {
                if filter.filter_type != PASS_FILTER && filter.filter_type != BLOCK_FILTER {
                    return Err(DeviceError::NotSupported);
                }
                if filters.len() >= MAX_FILTERS { return Err(DeviceError::ExceededLimit); }
                let mask    = can_id_from_filter_msg(&filter.mask);
                let pattern = can_id_from_filter_msg(&filter.pattern);
                let id      = *next_filter_id;
                *next_filter_id += 1;
                filters.push((id, SoftFilter { filter_type: filter.filter_type, mask, pattern }));
                Ok(id)
            }
            ChannelKind::IsoTp(layer) => {
                if filter.filter_type != FLOW_CONTROL_FILTER {
                    return Err(DeviceError::NotSupported);
                }
                let fc_msg    = filter.flow_control.as_ref().ok_or(DeviceError::NullParameter)?;
                let mask      = can_id_from_filter_msg(&filter.mask);
                let pattern   = can_id_from_filter_msg(&filter.pattern);
                let fc_can_id = can_id_from_filter_msg(fc_msg);
                let id        = layer.add_filter(mask, pattern, fc_can_id);
                debug_log(&format!(
                    "start_msg_filter: FLOW_CONTROL mask={:#010x} pattern={:#010x} fc_id={:#010x}",
                    mask, pattern, fc_can_id
                ));
                Ok(id)
            }
        }
    }

    fn stop_msg_filter(&mut self, channel_id: u32, filter_id: u32) -> Result<(), DeviceError> {
        if channel_id != CHANNEL_ID { return Err(DeviceError::InvalidChannelId); }
        let ch = self.channel.as_mut().ok_or(DeviceError::InvalidChannelId)?;
        match &mut ch.kind {
            ChannelKind::Can { filters, .. } => {
                let before = filters.len();
                filters.retain(|(id, _)| *id != filter_id);
                if filters.len() == before { return Err(DeviceError::InvalidChannelId); }
            }
            ChannelKind::IsoTp(layer) => {
                if !layer.remove_filter(filter_id) {
                    return Err(DeviceError::InvalidChannelId);
                }
            }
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
            dll:      DLL_VERSION.to_owned(),
            api:      "04.04".to_owned(),
        })
    }

    fn get_last_error(&self) -> String { self.last_error.clone() }

    fn ioctl(
        &mut self,
        _control_target: u32,
        _ioctl_id: u32,
        _input: Option<&IoctlData>,
    ) -> Result<Option<IoctlData>, DeviceError> {
        Err(DeviceError::NotSupported)
    }
}
