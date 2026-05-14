//! SAE J2534-1 04.04 (DEC2004) Pass-Thru DLL stub.
//!
//! Exports all 14 API functions listed in Figure 4 of the spec.
//! Each function is a skeleton returning an appropriate error code until the
//! real implementation is wired in.
//!
//! Key differences from the v05.00 DLL:
//!   - 14 functions (no ScanForDevices, GetNextDevice, LogicalConnect,
//!     LogicalDisconnect, Select, or QueueMsgs)
//!   - PassThruConnect omits the ResourceStruct parameter
//!   - PassThruStartMsgFilter includes a pFlowControlMsg parameter
//!   - PassThruSetProgrammingVoltage uses a PinNumber instead of ResourceStruct
//!   - PassThruWriteMsgs replaces PassThruQueueMsgs (blocking write semantics)
//!   - PASSTHRU_MSG uses an inline 4128-byte Data array (no heap pointer)
//!   - PassThruOpen reserves pName for future use; callers must pass NULL
//!
//! Build targets:
//!   32-bit (spec-compliant): i686-pc-windows-msvc  (WINAPI = stdcall)
//!   64-bit (dev/testing):    x86_64-pc-windows-msvc
//!
//! Registry key: HKLM\Software\PassThruSupport.04.04
//! DEF file ordinals: @1 PassThruOpen … @14 PassThruIoctl  (Figure 48)

#![allow(non_snake_case, non_camel_case_types, dead_code)]

pub mod consts;
pub mod types;

use std::ffi::{c_char, c_long, c_ulong, c_void};

use consts::*;
use types::*;

// ============================================================================
// Exported API Functions  (§7.2 / Figure 4)
//
// Calling convention: "system" → stdcall on 32-bit Windows (WINAPI),
//                                cdecl   on 64-bit Windows.
// ============================================================================

/// Establishes a connection and initializes the pass-thru device.  §7.2.1
///
/// `pName` is reserved for future use and must be NULL.
/// On success, `pDeviceID` receives the device handle for subsequent calls.
#[unsafe(no_mangle)]
pub extern "system" fn PassThruOpen(
    pName: *mut c_void,
    pDeviceID: *mut c_ulong,
) -> c_long {
    let _ = pName;
    if pDeviceID.is_null() {
        return ERR_NULL_PARAMETER;
    }
    ERR_DEVICE_NOT_CONNECTED
}

/// Closes the connection to the pass-thru device.  §7.2.2
///
/// Stops all periodic messages, clears all filters, and returns all pins to
/// their default (high-impedance) state.
#[unsafe(no_mangle)]
pub extern "system" fn PassThruClose(DeviceID: c_ulong) -> c_long {
    let _ = DeviceID;
    ERR_INVALID_DEVICE_ID
}

/// Establishes a logical connection with a protocol channel.  §7.2.3
///
/// On success, `pChannelID` receives the channel handle used for all
/// subsequent channel-level calls.  The interface blocks all received
/// messages until a filter is set.
#[unsafe(no_mangle)]
pub extern "system" fn PassThruConnect(
    DeviceID: c_ulong,
    ProtocolID: c_ulong,
    Flags: c_ulong,
    BaudRate: c_ulong,
    pChannelID: *mut c_ulong,
) -> c_long {
    let _ = (DeviceID, ProtocolID, Flags, BaudRate);
    if pChannelID.is_null() {
        return ERR_NULL_PARAMETER;
    }
    ERR_INVALID_DEVICE_ID
}

/// Terminates a logical connection with a protocol channel.  §7.2.4
///
/// Clears all filters and periodic messages on the channel and returns its
/// pins to the default state.  The `ChannelID` is no longer valid after this.
#[unsafe(no_mangle)]
pub extern "system" fn PassThruDisconnect(ChannelID: c_ulong) -> c_long {
    let _ = ChannelID;
    ERR_INVALID_CHANNEL_ID
}

/// Reads messages and indications from the receive buffer.  §7.2.5
///
/// `pNumMsgs` specifies how many messages to read on entry and returns the
/// actual count read.  `Timeout` of 0 returns immediately; non-zero blocks
/// until the timeout, an error, or all requested messages are read.
#[unsafe(no_mangle)]
pub extern "system" fn PassThruReadMsgs(
    ChannelID: c_ulong,
    pMsg: *mut PASSTHRU_MSG,
    pNumMsgs: *mut c_ulong,
    Timeout: c_ulong,
) -> c_long {
    let _ = (ChannelID, Timeout);
    if pMsg.is_null() || pNumMsgs.is_null() {
        return ERR_NULL_PARAMETER;
    }
    ERR_INVALID_CHANNEL_ID
}

/// Sends messages on a protocol channel.  §7.2.6
///
/// `pNumMsgs` specifies how many messages to write on entry and returns the
/// actual count transmitted.  `Timeout` of 0 queues as many as possible and
/// returns immediately; non-zero blocks until all messages are sent or the
/// timeout expires.
#[unsafe(no_mangle)]
pub extern "system" fn PassThruWriteMsgs(
    ChannelID: c_ulong,
    pMsg: *mut PASSTHRU_MSG,
    pNumMsgs: *mut c_ulong,
    Timeout: c_ulong,
) -> c_long {
    let _ = (ChannelID, Timeout);
    if pMsg.is_null() || pNumMsgs.is_null() {
        return ERR_NULL_PARAMETER;
    }
    ERR_INVALID_CHANNEL_ID
}

/// Queues a message for repeated transmission at a fixed interval.  §7.2.7
///
/// `TimeInterval` is in milliseconds (valid range: 5–65 535 ms).
/// On success, `pMsgID` receives the handle used with
/// [`PassThruStopPeriodicMsg`].
#[unsafe(no_mangle)]
pub extern "system" fn PassThruStartPeriodicMsg(
    ChannelID: c_ulong,
    pMsg: *const PASSTHRU_MSG,
    pMsgID: *mut c_ulong,
    TimeInterval: c_ulong,
) -> c_long {
    let _ = (ChannelID, TimeInterval);
    if pMsg.is_null() || pMsgID.is_null() {
        return ERR_NULL_PARAMETER;
    }
    ERR_INVALID_CHANNEL_ID
}

/// Stops a previously started periodic message.  §7.2.8
///
/// The `MsgID` is no longer valid after this call.  Messages already queued
/// for transmission may not be cancelled immediately.
#[unsafe(no_mangle)]
pub extern "system" fn PassThruStopPeriodicMsg(
    ChannelID: c_ulong,
    MsgID: c_ulong,
) -> c_long {
    let _ = (ChannelID, MsgID);
    ERR_INVALID_CHANNEL_ID
}

/// Starts filtering incoming messages on a protocol channel.  §7.2.9
///
/// `FilterType` must be one of [`PASS_FILTER`], [`BLOCK_FILTER`], or
/// [`FLOW_CONTROL_FILTER`].  For `PASS_FILTER` / `BLOCK_FILTER`,
/// `pFlowControlMsg` must be NULL.  For `FLOW_CONTROL_FILTER` (ISO 15765
/// only), all three message pointers must be non-NULL and share the same
/// `DataSize` and `TxFlags`.
///
/// On success, `pFilterID` receives the handle used with
/// [`PassThruStopMsgFilter`].
#[unsafe(no_mangle)]
pub extern "system" fn PassThruStartMsgFilter(
    ChannelID: c_ulong,
    FilterType: c_ulong,
    pMaskMsg: *const PASSTHRU_MSG,
    pPatternMsg: *const PASSTHRU_MSG,
    pFlowControlMsg: *const PASSTHRU_MSG,
    pFilterID: *mut c_ulong,
) -> c_long {
    let _ = (ChannelID, FilterType, pFlowControlMsg);
    if pMaskMsg.is_null() || pPatternMsg.is_null() || pFilterID.is_null() {
        return ERR_NULL_PARAMETER;
    }
    ERR_INVALID_CHANNEL_ID
}

/// Removes a previously set message filter from a channel.  §7.2.10
///
/// The `FilterID` is no longer valid after this call.
#[unsafe(no_mangle)]
pub extern "system" fn PassThruStopMsgFilter(
    ChannelID: c_ulong,
    FilterID: c_ulong,
) -> c_long {
    let _ = (ChannelID, FilterID);
    ERR_INVALID_CHANNEL_ID
}

/// Sets a programming voltage on a specific J1962 connector pin.  §7.2.11
///
/// Valid pins: 0 (auxiliary), 6, 9, 11, 12, 13, 14.
/// Pin 15 may only be driven with [`SHORT_TO_GROUND`].
/// `Voltage` is in millivolts (5 000–20 000 mV), [`SHORT_TO_GROUND`], or
/// [`VOLTAGE_OFF`].
#[unsafe(no_mangle)]
pub extern "system" fn PassThruSetProgrammingVoltage(
    DeviceID: c_ulong,
    PinNumber: c_ulong,
    Voltage: c_ulong,
) -> c_long {
    let _ = (DeviceID, PinNumber, Voltage);
    ERR_INVALID_DEVICE_ID
}

/// Returns firmware, DLL, and API version strings.  §7.2.12
///
/// Each output buffer must be at least 80 characters.
/// The API version string is in `"YY.MM"` format; this DLL returns `"04.04"`.
/// This function may only be called after a successful [`PassThruOpen`].
#[unsafe(no_mangle)]
pub extern "system" fn PassThruReadVersion(
    DeviceID: c_ulong,
    pFirmwareVersion: *mut c_char,
    pDllVersion: *mut c_char,
    pApiVersion: *mut c_char,
) -> c_long {
    let _ = DeviceID;
    if pFirmwareVersion.is_null() || pDllVersion.is_null() || pApiVersion.is_null() {
        return ERR_NULL_PARAMETER;
    }
    ERR_INVALID_DEVICE_ID
}

/// Returns a text description of the last error.  §7.2.13
///
/// Must always succeed — the spec forbids any other return code.
/// May be called before [`PassThruOpen`]; the buffer must hold ≥ 80 bytes.
/// The error string must be retrieved before calling any other function.
#[unsafe(no_mangle)]
pub extern "system" fn PassThruGetLastError(pErrorDescription: *mut c_char) -> c_long {
    if pErrorDescription.is_null() {
        return ERR_NULL_PARAMETER;
    }
    unsafe { *pErrorDescription = 0; }
    STATUS_NOERROR
}

/// General I/O control for reading and writing protocol configuration.  §7.2.14
///
/// `ChannelID` may be a device ID for Ioctl operations that do not require an
/// active channel (e.g., `READ_VBATT`, `READ_PROG_VOLTAGE`).
/// The types pointed to by `pInput` and `pOutput` depend on `IoctlID`; see
/// §7.3 (IOCTL Section) for details.
#[unsafe(no_mangle)]
pub extern "system" fn PassThruIoctl(
    ChannelID: c_ulong,
    IoctlID: c_ulong,
    pInput: *mut c_void,
    pOutput: *mut c_void,
) -> c_long {
    let _ = (ChannelID, IoctlID, pInput, pOutput);
    ERR_INVALID_CHANNEL_ID
}
