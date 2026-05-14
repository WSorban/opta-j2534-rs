//! Version-agnostic J2534 data types.
//!
//! These types sit between the two API shim crates and the backend
//! implementations.  They intentionally do not match the C ABI structs
//! in the `j2534-0404` / `j2534-0500` shim crates; conversion happens
//! in the shim crates' `lib.rs` files.

/// A message read from or written to a protocol channel.
#[derive(Clone, Debug, Default)]
pub struct Msg {
    /// Protocol identifier matching the channel's `ProtocolID`.
    pub protocol_id: u32,

    /// Application-assigned handle (v5.00 only; ignored for v4.04).
    pub msg_handle: u32,

    /// Receive status flags (meaningful only on received messages).
    pub rx_status: u32,

    /// Transmit flags (e.g., `CAN_29BIT_ID`, `ISO15765_FRAME_PAD`).
    pub tx_flags: u32,

    /// Free-running microsecond timestamp (receive only).
    pub timestamp: u32,

    /// Zero-based index into `data` where extra bytes begin.
    /// Equal to `data.len()` when there are no extra bytes.
    pub extra_data_index: u32,

    /// Message payload: headers + CAN ID + body + any extra bytes.
    pub data: Vec<u8>,
}

/// A message filter applied to an open protocol channel.
#[derive(Clone, Debug)]
pub struct Filter {
    /// Filter type: `PASS_FILTER` (1), `BLOCK_FILTER` (2), or
    /// `FLOW_CONTROL_FILTER` (3, v4.04 only).
    pub filter_type: u32,

    /// Bit mask applied before comparing with `pattern`.
    pub mask: Msg,

    /// Pattern compared against the masked incoming message.
    pub pattern: Msg,

    /// Flow-control reply frame (v4.04 `FLOW_CONTROL_FILTER` only).
    /// `None` for pass/block filters.
    pub flow_control: Option<Msg>,
}

/// Firmware, DLL, and API version strings returned by `PassThruReadVersion`.
#[derive(Clone, Debug, Default)]
pub struct VersionInfo {
    /// Firmware version reported by the device hardware.
    pub firmware: String,

    /// DLL / library version.
    pub dll: String,

    /// J2534 API version (e.g., `"04.04"` or `"05.00"`).
    pub api: String,
}

/// Pin/connector resource specification (v5.00 `RESOURCE_STRUCT`).
///
/// For v4.04, use [`ProgrammingTarget::Pin`] instead.
#[derive(Clone, Debug)]
pub struct ResourceSpec {
    /// SAE J1962 connector identifier.
    pub connector: u32,

    /// Ordered list of pin identifiers (index 0 = primary pin).
    pub pins: Vec<u32>,
}

/// Target for `PassThruSetProgrammingVoltage`.
#[derive(Clone, Debug)]
pub enum ProgrammingTarget {
    /// v4.04: a single J1962 pin number.
    Pin(u32),
    /// v5.00: a connector + pin list.
    Resource(ResourceSpec),
}

/// Logical-channel descriptor (v5.00, ISO 15765 only).
#[derive(Clone, Debug)]
pub struct LogicalDescriptor {
    /// `TxFlags` for frames sent by the J2534 device.
    pub local_tx_flags: u32,
    /// `TxFlags` for frames sent by the remote ECU.
    pub remote_tx_flags: u32,
    /// ISO 15765 CAN address of the J2534 device (up to 5 bytes).
    pub local_address: [u8; 5],
    /// ISO 15765 CAN address of the remote ECU (up to 5 bytes).
    pub remote_address: [u8; 5],
}

/// A single IOCTL configuration parameter (`SCONFIG`).
#[derive(Clone, Copy, Debug)]
pub struct ConfigParam {
    /// Parameter identifier (e.g., `DATA_RATE`, `LOOPBACK`).
    pub parameter: u32,
    /// Value for the parameter.
    pub value: u32,
}

/// Payload passed to / from `PassThruIoctl`.
#[derive(Clone, Debug)]
pub enum IoctlData {
    /// `GET_CONFIG` / `SET_CONFIG`: a list of parameter/value pairs.
    Config(Vec<ConfigParam>),
    /// `FIVE_BAUD_INIT`, `FAST_INIT`, `MSG_LOOKUP_TABLE`: raw byte array.
    Bytes(Vec<u8>),
    /// `READ_VBATT`, `READ_PROG_VOLTAGE`: a single `u32` value.
    Value(u32),
}
