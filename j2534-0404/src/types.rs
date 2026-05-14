//! SAE J2534-1 04.04 (DEC2004) C-compatible structures.
//!
//! All structs use `#[repr(C)]` for ABI compatibility.
//! The spec requires a 32-bit DLL; add `#[repr(C, packed)]` only if needed.
//!
//! Key difference from v05.00: `PASSTHRU_MSG` uses an **inline** 4128-byte
//! `Data` array instead of an application-allocated pointer, and has no
//! `MsgHandle` field.  The v04.04 API also does not include `SDEVICE`,
//! `RESOURCE_STRUCT`, `ISO15765_CHANNEL_DESCRIPTOR`, or `SCHANNELSET`.

use std::ffi::{c_uchar, c_ulong};

/// Primary message / indication structure  (§8.1).
///
/// Used by [`PassThruReadMsgs`], [`PassThruWriteMsgs`],
/// [`PassThruStartPeriodicMsg`], and [`PassThruStartMsgFilter`].
///
/// Unlike the v05.00 struct, the data is stored **inline** in the fixed
/// 4128-byte `Data` array rather than via an application-allocated pointer.
#[repr(C)]
pub struct PASSTHRU_MSG {
    /// Protocol type.  Must match the `ProtocolID` that was passed to
    /// `PassThruConnect` when the channel was opened.
    pub ProtocolID: c_ulong,

    /// Receive message status bit-field  (§8.7.1, Figure 43).
    /// Relevant constants: `TX_MSG_TYPE`, `START_OF_MESSAGE`, `RX_BREAK`,
    /// `TX_INDICATION`, `ISO15765_PADDING_ERROR`, `ISO15765_ADDR_TYPE`,
    /// `CAN_29BIT_ID_RX`.
    /// Only valid when reading a message via `PassThruReadMsgs`.
    pub RxStatus: c_ulong,

    /// Transmit message flags bit-field  (§8.7.3, Figure 45).
    /// Relevant constants: `ISO15765_FRAME_PAD`, `ISO15765_ADDR_TYPE`,
    /// `CAN_29BIT_ID`, `WAIT_P3_MIN_ONLY`, `SCI_MODE`, `SCI_TX_VOLTAGE`.
    /// All unused bits shall be set to zero.
    pub TxFlags: c_ulong,

    /// Message/event timestamp in microseconds.  Free-running 32-bit counter.
    /// For `START_OF_FRAME` indication, marks the start of the first bit.
    /// For all other messages and indications, marks the end of the last bit.
    /// Only valid when reading a message via `PassThruReadMsgs`.
    pub Timestamp: c_ulong,

    /// Number of valid bytes in the `Data` array, including header bytes,
    /// CAN ID bytes, message data, and any extra data.
    pub DataSize: c_ulong,

    /// Zero-based offset into `Data` where extra data begins  (§8.2).
    /// Equal to `DataSize` when no extra bytes are present.  If zero, all
    /// bytes in `Data` are extra bytes.
    /// Only valid when reading a message via `PassThruReadMsgs`.
    pub ExtraDataIndex: c_ulong,

    /// Inline data array holding headers, CAN IDs, message body, and any
    /// extra data.  Maximum 4128 bytes — the largest allowed message size
    /// for SAE J1850 VPW, ISO 9141, and SAE J2610 (§6.9).
    pub Data: [c_uchar; 4128],
}

/// IOCTL configuration parameter list  (§7.3.1 / §7.3.2).
///
/// Passed as `pInput` to [`PassThruIoctl`] for the `GET_CONFIG` and
/// `SET_CONFIG` IOCTL IDs.
#[repr(C)]
pub struct SCONFIG_LIST {
    /// Number of [`SCONFIG`] elements in the array pointed to by `ConfigPtr`.
    pub NumOfParams: c_ulong,

    /// Pointer to an array of [`SCONFIG`] parameter/value pairs, allocated by
    /// the application.
    pub ConfigPtr: *mut SCONFIG,
}

/// Single IOCTL configuration parameter  (§7.3.1).
///
/// Each element of the `ConfigPtr` array in [`SCONFIG_LIST`].
#[repr(C)]
pub struct SCONFIG {
    /// Parameter identifier.  See Figure 30 for the full list of valid IDs
    /// (e.g., `DATA_RATE`, `LOOPBACK`, `NODE_ADDRESS`, …).
    pub Parameter: c_ulong,

    /// Value associated with the parameter.
    pub Value: c_ulong,
}

/// Byte array used by several IOCTL operations.
///
/// Used with `FIVE_BAUD_INIT`, `FAST_INIT`, `ADD_TO_FUNCT_MSG_LOOKUP_TABLE`,
/// and `DELETE_FROM_FUNCT_MSG_LOOKUP_TABLE`.
#[repr(C)]
pub struct SBYTE_ARRAY {
    /// Number of bytes in the array pointed to by `BytePtr`.
    pub NumOfBytes: c_ulong,

    /// Pointer to the byte array, allocated by the application.
    pub BytePtr: *mut c_uchar,
}
