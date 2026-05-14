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
//!
//! ISO 15765 (CAN TP) is **not** supported by this device — the hardware has
//! no transport-protocol engine.  A software ISO-TP layer will be added later
//! and will sit on top of this raw CAN driver.
//!
//! # Hardware limits
//!
//! - One CAN channel at a time
//! - Up to 8 simultaneous software filters (hardware is pass-all)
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
//! **CAN data frame** (variable length):
//! ```text
//! [AA] [type] [id: 2 or 4 bytes LE] [data: 0–8 bytes] [55]
//! type = 0xC0 | ext_flag(bit5) | rtr_flag(bit4) | dlc(bits3:0)
//! ```
//!
//! The second byte after `AA` distinguishes the types: `0x55` → control
//! frame; `≥ 0xC0` → CAN data frame.
//!
//! # J2534 CAN message layout
//!
//! `Msg.data` uses the standard J2534 CAN framing: the first 4 bytes are the
//! 32-bit arbitration ID in **big-endian** order (zero-padded for 11-bit IDs),
//! followed by up to 8 bytes of CAN payload.  `Msg.extra_data_index` equals
//! `Msg.data.len()` (no extra data appended).

use std::time::Duration;

use crate::backends::serial::SerialTransport;
use crate::device::Device;
use crate::error::{DeviceError, TransportError};
use crate::transport::Transport;
use crate::types::{Filter, IoctlData, Msg, ProgrammingTarget, VersionInfo};

// ── J2534 constants ───────────────────────────────────────────────────────────

/// J2534 protocol ID for raw CAN (ISO 11898).
const PROTOCOL_CAN: u32 = 0x05;

/// J2534 `Flags` / `TxFlags` bit: use 29-bit extended CAN ID.
const CAN_29BIT_ID: u32 = 0x0100;

const PASS_FILTER: u32 = 0x00000001;
const BLOCK_FILTER: u32 = 0x00000002;

// ── Seeed serial protocol constants ──────────────────────────────────────────

/// Serial baud rate required by the device (fixed, not configurable).
const SERIAL_BAUD: u32 = 2_000_000;

/// Timeout for a single serial read call.  Short so `read_msgs(timeout=0)`
/// returns promptly without blocking.
const SERIAL_TIMEOUT: Duration = Duration::from_millis(50);

/// First byte of every frame (sent or received).
const FRAME_START: u8 = 0xAA;

/// Second byte of a control frame — distinguishes it from a CAN data frame.
const CTRL_MARKER: u8 = 0x55;

/// Control frame command: initialize CAN bus.
const CMD_INIT: u8 = 0x12;

/// Init frame `frame_type` byte: standard (11-bit) IDs.
const FRAME_TYPE_STD: u8 = 0x01;

/// Init frame `frame_type` byte: extended (29-bit) IDs.
const FRAME_TYPE_EXT: u8 = 0x02;

/// Init frame `op_mode`: normal operation (TX enabled).
const OP_NORMAL: u8 = 0x00;

/// Init frame `op_mode`: silent / listen-only (no TX, no ACK).
const OP_SILENT: u8 = 0x02;

/// CAN data frame type byte base — top two bits are always `11`.
const CAN_BASE: u8 = 0xC0;

/// Type byte bit: extended (29-bit) arbitration ID.
const TYPE_EXT: u8 = 0x20;

/// Type byte bit: remote frame (RTR).
const TYPE_RTR: u8 = 0x10;

/// Fixed length of every control frame.
const CTRL_LEN: usize = 20;

/// Maximum number of simultaneous software filters per channel.
const MAX_FILTERS: usize = 8;

/// USB Vendor ID for WCH CH340/CH341 USB-serial chips used by Seeed analyzers.
const CH340_VID: u16 = 0x1A86;

// ── COM port discovery ────────────────────────────────────────────────────────

/// Return all serial port names whose USB VID matches the CH340 chip.
fn find_ch340_ports() -> Vec<String> {
    crate::discover::find_serial_ports(Some(CH340_VID))
}

// ── Baud rate table ───────────────────────────────────────────────────────────

/// Map a J2534 CAN bus bit rate (Hz) to the device's 1-byte code.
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

// ── Software filtering ────────────────────────────────────────────────────────

#[derive(Clone)]
struct SoftFilter {
    filter_type: u32,   // PASS_FILTER or BLOCK_FILTER
    mask: u32,          // CAN ID bitmask
    pattern: u32,       // CAN ID pattern
}

/// Returns `true` if `can_id` should be delivered to the application.
///
/// J2534 semantics: BLOCK_FILTERs have priority; a message passes only when
/// at least one PASS_FILTER matches AND no BLOCK_FILTER matches.
/// If no filters are installed, all messages are blocked.
fn passes_filters(can_id: u32, filters: &[(u32, SoftFilter)]) -> bool {
    if filters.is_empty() {
        return false;
    }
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

struct Channel {
    baud_code: u8,
    ext_id: bool,
    filters: Vec<(u32, SoftFilter)>,
    next_filter_id: u32,
}

// ── Transport helper ──────────────────────────────────────────────────────────

/// Read exactly `buf.len()` bytes, looping on short reads.
///
/// Propagates `TransportError::Timeout` if the port goes silent mid-frame.
fn read_exact(t: &mut SerialTransport, buf: &mut [u8]) -> Result<(), DeviceError> {
    let mut pos = 0;
    while pos < buf.len() {
        match t.read(&mut buf[pos..])? {
            0 => return Err(DeviceError::NotConnected),
            n => pos += n,
        }
    }
    Ok(())
}

// ── Device ────────────────────────────────────────────────────────────────────

const DEVICE_ID: u32 = 1;
const CHANNEL_ID: u32 = 1;
const DLL_VERSION: &str = env!("CARGO_PKG_VERSION");

/// Seeed Studio USB-CAN Analyzer (and compatible clones).
///
/// # Discovery
///
/// `SeeedDevice::new()` creates a handle with no fixed port.  On `open()` the
/// driver scans for CH340 USB-serial adapters and either auto-selects the only
/// one found or shows a GUI picker when multiple devices are present.
///
/// Use `SeeedDevice::with_port("COM3")` to bypass discovery and open a
/// specific port directly.
///
/// # Example
/// ```ignore
/// // Auto-discover the port:
/// let mut dev = SeeedDevice::new();
/// let device_id = dev.open(None)?;
///
/// // Or pin a specific port:
/// let mut dev = SeeedDevice::with_port("COM3");
/// let device_id = dev.open(None)?;
///
/// let channel_id = dev.connect(device_id, 0x05, 0, 500_000)?;
/// let msgs = dev.read_msgs(channel_id, 10, 100)?;
/// ```
pub struct SeeedDevice {
    /// Fixed serial port name.  Empty string means "discover on open".
    port_name: String,
    transport: Option<SerialTransport>,
    channel: Option<Channel>,
    last_error: String,
}

impl SeeedDevice {
    /// Create a handle that will auto-discover the CH340 port on `open()`.
    pub fn new() -> Self {
        Self {
            port_name: String::new(),
            transport: None,
            channel: None,
            last_error: String::new(),
        }
    }

    /// Create a handle pinned to a specific serial port, bypassing discovery.
    pub fn with_port(port: impl Into<String>) -> Self {
        Self {
            port_name: port.into(),
            transport: None,
            channel: None,
            last_error: String::new(),
        }
    }

    fn transport_mut(&mut self) -> Result<&mut SerialTransport, DeviceError> {
        self.transport.as_mut().ok_or(DeviceError::NotConnected)
    }

    /// Send the 20-byte initialization control frame.
    ///
    /// This re-configures the device CAN bus.  The hardware always uses a
    /// pass-all filter (`mask = 0`); software filters handle J2534 semantics.
    ///
    /// ```text
    /// Offset  Len  Field
    ///      0    1  0xAA
    ///      1    1  0x55
    ///      2    1  0x12  (CMD_INIT)
    ///      3    1  baud code
    ///      4    1  frame type (0x01 STD / 0x02 EXT)
    ///    5–8    4  hardware filter ID, little-endian
    ///   9–12    4  hardware filter mask, little-endian
    ///     13    1  operation mode
    ///     14    1  0x01  (fixed)
    ///  15–18    4  0x00  (reserved)
    ///     19    1  CRC = sum(bytes[2..19]) & 0xFF
    /// ```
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
        // f[15..19] = 0x00 (reserved, already zero-initialised)
        let crc: u8 = f[2..19].iter().fold(0u8, |a, &b| a.wrapping_add(b));
        f[19] = crc;
        t.write_all(&f)?;
        t.flush()?;
        Ok(())
    }

    /// Encode and transmit a single CAN frame.
    ///
    /// `msg.data` must follow J2534 CAN layout:
    /// `[id3 id2 id1 id0][payload 0–8 bytes]` where the ID is big-endian.
    /// `msg.tx_flags & CAN_29BIT_ID` selects extended framing.
    ///
    /// ```text
    /// Wire layout:
    /// [AA] [type] [id LE: 2 or 4 bytes] [payload: 0–8 bytes] [55]
    /// ```
    fn send_can_frame(&mut self, msg: &Msg) -> Result<(), DeviceError> {
        let ext_id = (msg.tx_flags & CAN_29BIT_ID) != 0;
        let id_len: usize = if ext_id { 4 } else { 2 };

        if msg.data.len() < id_len {
            return Err(DeviceError::InvalidParam { param: 0, value: msg.data.len() as u32 });
        }

        // Extract big-endian CAN ID from Msg.data header bytes.
        let arb_id = u32::from_be_bytes([
            if id_len == 4 { msg.data[0] } else { 0 },
            if id_len == 4 { msg.data[1] } else { 0 },
            msg.data[id_len - 2],
            msg.data[id_len - 1],
        ]);

        let payload = &msg.data[id_len..];
        let dlc = payload.len().min(8);

        let mut type_byte = CAN_BASE | (dlc as u8);
        if ext_id { type_byte |= TYPE_EXT; }

        let t = self.transport_mut()?;
        let mut frame = Vec::with_capacity(2 + id_len + dlc + 1);
        frame.push(FRAME_START);
        frame.push(type_byte);
        if ext_id {
            frame.extend_from_slice(&arb_id.to_le_bytes());
        } else {
            frame.extend_from_slice(&(arb_id as u16).to_le_bytes());
        }
        frame.extend_from_slice(&payload[..dlc]);
        frame.push(0x55);

        t.write_all(&frame)?;
        Ok(())
    }

    /// Attempt to read one CAN data frame from the serial port.
    ///
    /// Returns `Ok(None)` on timeout or when no data is available.
    /// Control frames (status responses) are silently consumed.
    ///
    /// Received `Msg.data` follows J2534 CAN layout:
    /// `[id3 id2 id1 id0][payload]` with big-endian ID (zero-padded for STD).
    fn recv_can_frame(&mut self) -> Result<Option<Msg>, DeviceError> {
        let t = self.transport_mut()?;

        // Sync to FRAME_START.
        let mut b = [0u8; 1];
        match t.read(&mut b) {
            Err(TransportError::Timeout) => return Ok(None),
            Err(e)                        => return Err(DeviceError::Transport(e)),
            Ok(0)                         => return Ok(None),
            Ok(_)                         => {}
        }
        if b[0] != FRAME_START {
            return Ok(None);    // byte slip — skip
        }

        // Second byte identifies frame type.
        match t.read(&mut b) {
            Err(e) => return Err(DeviceError::Transport(e)),
            Ok(0)  => return Ok(None),
            Ok(_)  => {}
        }

        if b[0] == CTRL_MARKER {
            // Control frame: consume the remaining 18 bytes and ignore.
            let mut rest = [0u8; CTRL_LEN - 2];
            read_exact(t, &mut rest)?;
            return Ok(None);
        }

        if b[0] < CAN_BASE {
            return Ok(None);    // unexpected byte, resync on next call
        }

        let type_byte = b[0];
        let dlc       = (type_byte & 0x0F) as usize;
        let rtr       = (type_byte & TYPE_RTR) != 0;
        let ext_id    = (type_byte & TYPE_EXT) != 0;

        // Arbitration ID: little-endian, 2 bytes STD or 4 bytes EXT.
        let arb_id: u32 = if ext_id {
            let mut id = [0u8; 4];
            read_exact(t, &mut id)?;
            u32::from_le_bytes(id)
        } else {
            let mut id = [0u8; 2];
            read_exact(t, &mut id)?;
            u16::from_le_bytes(id) as u32
        };

        // Payload (absent for RTR remote requests).
        let mut payload = vec![0u8; dlc];
        if dlc > 0 && !rtr {
            read_exact(t, &mut payload)?;
        }

        // End byte.
        read_exact(t, &mut b)?;

        // Build J2534-core Msg.  CAN ID occupies the first 4 bytes of data
        // in big-endian order (zero-padded for 11-bit IDs), then the payload.
        let mut data = Vec::with_capacity(4 + dlc);
        data.extend_from_slice(&arb_id.to_be_bytes());
        data.extend_from_slice(&payload);

        let mut rx_status = 0u32;
        if ext_id { rx_status |= CAN_29BIT_ID; }
        if rtr    { rx_status |= 0x0020; }     // remote frame indication

        Ok(Some(Msg {
            protocol_id: PROTOCOL_CAN,
            msg_handle: 0,
            rx_status,
            tx_flags: 0,
            timestamp: 0,   // device provides no hardware timestamp
            extra_data_index: (4 + dlc) as u32,
            data,
        }))
    }
}

// ── Device trait ──────────────────────────────────────────────────────────────

impl Device for SeeedDevice {
    fn open(&mut self, name: Option<&str>) -> Result<u32, DeviceError> {
        let port = if !self.port_name.is_empty() {
            // Port was pinned at construction time.
            self.port_name.clone()
        } else if let Some(n) = name.filter(|s| !s.is_empty()) {
            // Caller supplied a name (non-standard extension; spec says reserved/NULL).
            n.to_owned()
        } else {
            // Auto-discover CH340 devices and let the user pick if needed.
            let ports = find_ch340_ports();
            if ports.is_empty() {
                return Err(DeviceError::Internal(
                    "No CH340 (Seeed USB-CAN) device found".to_owned(),
                ));
            }
            crate::discover::select_port(&ports)?
        };
        self.port_name = port.clone();
        let t = SerialTransport::open(&port, SERIAL_BAUD, SERIAL_TIMEOUT)?;
        self.transport = Some(t);
        Ok(DEVICE_ID)
    }

    fn close(&mut self, device_id: u32) -> Result<(), DeviceError> {
        if device_id != DEVICE_ID { return Err(DeviceError::InvalidDeviceId); }
        self.channel = None;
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
        if protocol_id != PROTOCOL_CAN {
            // Only raw CAN is supported.  ISO 15765 (CAN TP) requires a
            // software transport-protocol layer not yet implemented.
            return Err(DeviceError::InvalidProtocolId);
        }
        if self.channel.is_some() {
            return Err(DeviceError::ExceededLimit);
        }

        let baud_code = baud_to_code(baud_rate).ok_or(DeviceError::InvalidParam {
            param: 0x0001,  // DATA_RATE parameter ID
            value: baud_rate,
        })?;
        let ext_id = (flags & CAN_29BIT_ID) != 0;

        // Pass-all hardware filter (mask = 0x00000000 → accept everything).
        // J2534 filter semantics are enforced entirely in software.
        self.send_init(baud_code, ext_id, 0, 0, OP_NORMAL)?;

        self.channel = Some(Channel {
            baud_code,
            ext_id,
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
        _timeout_ms: u32,
    ) -> Result<Vec<Msg>, DeviceError> {
        if channel_id != CHANNEL_ID || self.channel.is_none() {
            return Err(DeviceError::InvalidChannelId);
        }
        let mut msgs = Vec::new();
        for _ in 0..count {
            match self.recv_can_frame()? {
                None => break,
                Some(msg) => {
                    // Extract the arbitration ID from the J2534 data header for filtering.
                    let arb_id = u32::from_be_bytes([
                        msg.data[0], msg.data[1], msg.data[2], msg.data[3],
                    ]);
                    let ch = self.channel.as_ref().unwrap();
                    if passes_filters(arb_id, &ch.filters) {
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
        let mut sent = 0u32;
        for msg in msgs {
            self.send_can_frame(msg)?;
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
        if channel_id != CHANNEL_ID { return Err(DeviceError::InvalidChannelId); }
        let ch = self.channel.as_mut().ok_or(DeviceError::InvalidChannelId)?;

        if filter.filter_type != PASS_FILTER && filter.filter_type != BLOCK_FILTER {
            return Err(DeviceError::NotSupported);
        }
        if ch.filters.len() >= MAX_FILTERS {
            return Err(DeviceError::ExceededLimit);
        }

        let mask    = can_id_from_filter_msg(&filter.mask);
        let pattern = can_id_from_filter_msg(&filter.pattern);
        let id = ch.next_filter_id;
        ch.next_filter_id += 1;
        ch.filters.push((id, SoftFilter { filter_type: filter.filter_type, mask, pattern }));
        Ok(id)
    }

    fn stop_msg_filter(&mut self, channel_id: u32, filter_id: u32) -> Result<(), DeviceError> {
        if channel_id != CHANNEL_ID { return Err(DeviceError::InvalidChannelId); }
        let ch = self.channel.as_mut().ok_or(DeviceError::InvalidChannelId)?;
        let before = ch.filters.len();
        ch.filters.retain(|(id, _)| *id != filter_id);
        if ch.filters.len() == before { return Err(DeviceError::InvalidChannelId); }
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
            firmware: "unknown".to_owned(),    // device provides no version query
            dll: DLL_VERSION.to_owned(),
            api: "04.04".to_owned(),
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
