//! SAE J2534-1 05.00 C-compatible structures  (§9.17 – §9.23).
//!
//! All structs use `#[repr(C)]` for ABI compatibility.  The spec (§8.2.2)
//! requires 1-byte packing; add `#[repr(C, packed)]` if that becomes necessary.

use std::ffi::{c_char, c_uchar, c_ulong};

/// Primary message / indication structure  (§7.2.1).
///
/// Used by [`PassThruReadMsgs`], [`PassThruQueueMsgs`],
/// [`PassThruStartPeriodicMsg`], and [`PassThruStartMsgFilter`].
/// The application is responsible for allocating and freeing `DataBuffer`.
#[repr(C)]
pub struct PASSTHRU_MSG {
    /// Protocol type.  For physical channels this shall match the `ProtocolID`
    /// passed to `PassThruConnect`; for logical channels it shall match the
    /// `ProtocolID` passed to `PassThruLogicalConnect`.
    pub ProtocolID: c_ulong,

    /// Application-assigned message handle.  Returned in the `MsgHandle` of a
    /// `TxDone` indication to identify successful transmission of the
    /// corresponding message.  Setting this to zero disables `TxDone`/`TxFailed`
    /// indications for the message.
    pub MsgHandle: c_ulong,

    /// Receive message status bit-field  (§7.2.2.1, Table 10).
    /// Relevant constants: `TX_FAILED`, `CAN_29BIT_ID`, `ISO15765_ADDR_TYPE`,
    /// `BUFFER_OVERFLOW`, `ERROR_INDICATION`, `ISO15765_PADDING`,
    /// `TX_SUCCESS`, `RX_BREAK`, `START_OF_MESSAGE`, `TX_MSG_TYPE`.
    pub RxStatus: c_ulong,

    /// Transmit message flags bit-field  (§7.2.2.2, Table 11).
    /// Relevant constants: `SCI_TX_VOLTAGE`, `SCI_MODE`, `WAIT_P3_MIN_ONLY`,
    /// `CAN_29BIT_ID`, `ISO15765_ADDR_TYPE`, `ISO15765_FRAME_PAD`.
    /// All unused bits shall be set to zero.
    pub TxFlags: c_ulong,

    /// Message/event timestamp in microseconds, resolution ≥ 1 000 μs
    /// (§7.2.2).  Free-running 32-bit counter starting at zero on power-up;
    /// not reset except on rollover.  For messages, marks the end of the last
    /// bit/frame on the bus.
    pub Timestamp: c_ulong,

    /// Number of valid data bytes in `DataBuffer`.
    pub DataLength: c_ulong,

    /// Zero-based offset into `DataBuffer` where extra data begins  (§7.2.2.3).
    /// Equal to `DataLength` when no extra bytes are present; zero means all
    /// bytes are extra bytes.  Used only for indications in SAE J2534-1.
    pub ExtraDataIndex: c_ulong,

    /// Pointer to the data-byte array (headers + body + extra data).
    /// Allocated and freed by the application.  The pass-thru interface shall
    /// not access this pointer after the enclosing function call returns.
    pub DataBuffer: *mut c_uchar,

    /// Number of bytes allocated by the application for `DataBuffer`.
    /// The pass-thru interface shall never modify this value.
    pub DataBufferSize: c_ulong,
}

/// Device descriptor populated by [`PassThruGetNextDevice`]  (§9.17).
#[repr(C)]
pub struct SDEVICE {
    /// Null-terminated ASCII device name (≤ 80 bytes including the
    /// terminator).  The first byte shall not be the null terminator.
    /// Intended for display to the user for device selection.
    pub DeviceName: [c_char; 80],

    /// Indicates whether the device is currently open.
    /// See §7.3.2.3 / Table 17: `DEVICE_STATE_UNKNOWN`, `DEVICE_AVAILABLE`,
    /// `DEVICE_IN_USE`.
    pub DeviceAvailable: c_ulong,

    /// DLL/firmware compatibility status.
    /// See §7.3.2.4 / Table 18: `DEVICE_DLL_FW_COMPATIBILTY_UNKNOWN`,
    /// `DEVICE_DLL_FW_COMPATIBLE`, `DEVICE_DLL_OR_FW_NOT_COMPATIBLE`,
    /// `DEVICE_DLL_NOT_COMPATIBLE`, `DEVICE_FW_NOT_COMPATIBLE`.
    pub DeviceDLLFWStatus: c_ulong,

    /// Type of medium used to connect to the pass-thru device.
    /// See §7.3.2.5 / Table 19: `DEVICE_CONN_UNKNOWN`, `DEVICE_CONN_WIRELESS`,
    /// `DEVICE_CONN_WIRED`.
    pub DeviceConnectMedia: c_ulong,

    /// Host-to-device connection speed in bits per second.
    pub DeviceConnectSpeed: c_ulong,

    /// Relative signal quality detected by the device, 0–100 (%).
    /// `0xFFFFFFFF` if the value cannot be determined.
    pub DeviceSignalQuality: c_ulong,

    /// Relative signal strength detected by the device, 0–100 (%).
    /// `0xFFFFFFFF` if the value cannot be determined.
    pub DeviceSignalStrength: c_ulong,
}

/// Connector / pin-out resource descriptor  (§9.18).
///
/// Used by [`PassThruConnect`] and [`PassThruSetProgrammingVoltage`] to
/// identify which SAE J1962 connector and pins to use.
#[repr(C)]
pub struct RESOURCE_STRUCT {
    /// Connector identifier.  See Table 26 for valid values
    /// (e.g., `RESOURCE_J1962_CONNECTOR`).
    pub Connector: c_ulong,

    /// Number of entries in the array pointed to by `ResourceListPtr`.
    pub NumOfResources: c_ulong,

    /// Pointer to an array of pin identifiers allocated by the application.
    /// Offset 0 is the primary pin; offsets 1+ are secondary/additional pins.
    /// Contents are protocol/connector-specific  (see Table 27).
    pub ResourceListPtr: *mut c_ulong,
}

/// Logical-channel descriptor for ISO 15765  (§9.19).
///
/// Passed as `pChannelDescriptor` to [`PassThruLogicalConnect`] when
/// establishing an ISO 15765 logical channel over an existing physical CAN
/// channel.
#[repr(C)]
pub struct ISO15765_CHANNEL_DESCRIPTOR {
    /// `TxFlags` applicable to frames sent from the local (J2534 device) end.
    /// Mirrors the `TxFlags` field of [`PASSTHRU_MSG`].
    pub LocalTxFlags: c_ulong,

    /// `TxFlags` applicable to frames sent from the remote (vehicle ECU) end.
    /// Mirrors the `TxFlags` field of [`PASSTHRU_MSG`].
    pub RemoteTxFlags: c_ulong,

    /// ISO 15765 CAN address for the J2534 device end point (up to 5 bytes).
    pub LocalAddress: [c_uchar; 5],

    /// ISO 15765 CAN address for the remote / vehicle end point (up to 5 bytes).
    pub RemoteAddress: [c_uchar; 5],
}

/// Channel selection set for [`PassThruSelect`]  (§9.20).
///
/// The application populates this struct to specify which channels to monitor
/// and how many must have pending messages before `PassThruSelect` returns.
#[repr(C)]
pub struct SCHANNELSET {
    /// Number of channel IDs in the array pointed to by `ChannelList`.
    pub ChannelCount: c_ulong,

    /// Minimum number of channels that must have at least one pending message
    /// before `PassThruSelect` returns `STATUS_NOERROR`.
    pub ChannelThreshold: c_ulong,

    /// Pointer to an array of channel IDs to monitor, allocated by the
    /// application.  The pass-thru interface shall not modify this array.
    pub ChannelList: *mut c_ulong,
}

/// IOCTL configuration parameter list  (§9.21).
///
/// Passed as `InputPtr`/`OutputPtr` to [`PassThruIoctl`] for the
/// `GET_CONFIG` and `SET_CONFIG` IOCTL IDs.
#[repr(C)]
pub struct SCONFIG_LIST {
    /// Number of [`SCONFIG`] elements in the array pointed to by `ConfigPtr`.
    pub NumOfParams: c_ulong,

    /// Pointer to an array of [`SCONFIG`] parameter/value pairs, allocated by
    /// the application.
    pub ConfigPtr: *mut SCONFIG,
}

/// Single IOCTL configuration parameter  (§9.22).
///
/// Each element of the `ConfigPtr` array in [`SCONFIG_LIST`].
#[repr(C)]
pub struct SCONFIG {
    /// Parameter identifier.  See §9.12 for the full list of valid IDs
    /// (e.g., `DATA_RATE`, `LOOPBACK`, `NODE_ADDRESS`, …).
    pub Parameter: c_ulong,

    /// Value associated with the parameter.
    pub Value: c_ulong,
}

/// Byte array used by several IOCTL operations  (§9.23).
///
/// Used with `FAST_INIT`, `FIVE_BAUD_INIT`, `MSG_LOOKUP_TABLE`, and similar
/// IOCTLs that pass raw byte sequences to or from the pass-thru interface.
#[repr(C)]
pub struct SBYTE_ARRAY {
    /// Number of bytes in the array pointed to by `BytePtr`.
    pub NumOfBytes: c_ulong,

    /// Pointer to the byte array, allocated by the application.
    pub BytePtr: *mut c_uchar,
}
