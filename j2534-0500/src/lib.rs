//! SAE J2534-1 05.00 Pass-Thru DLL stub.
//!
//! Exports all 20 API functions required by section 8.2.2.1 of the spec.
//! Each function is a skeleton returning ERR_DEVICE_NOT_CONNECTED or the
//! appropriate null-check error until the real implementation is wired in.
//!
//! Build targets:
//!   32-bit (spec-compliant): i686-pc-windows-msvc  (WINAPI = stdcall)
//!   64-bit (dev/testing):    x86_64-pc-windows-msvc
//!
//! For a 32-bit compliant DLL, pair with a VENDOR32.DEF file (see section
//! 8.2.2.1) so stdcall-decorated names are exported as plain PassThru* names.

#![allow(non_snake_case, non_camel_case_types, dead_code)]

pub mod consts;
pub mod types;

use std::ffi::{c_char, c_long, c_ulong, c_void};

use consts::*;
use types::*;

// ============================================================================
// Exported API Functions  (§7.3 / §8.2.2.1)
//
// Calling convention: "system" → stdcall on 32-bit Windows (WINAPI),
//                                cdecl   on 64-bit Windows.
// ============================================================================

/// Builds a static list of all accessible pass-thru devices.  §7.3.1
#[unsafe(no_mangle)]
pub extern "system" fn PassThruScanForDevices(pDeviceCount: *mut c_ulong) -> c_long {
    if pDeviceCount.is_null() {
        return ERR_NULL_PARAMETER;
    }
    unsafe {
        *pDeviceCount = 0;
    }
    STATUS_NOERROR
}

/// Returns the next device from the list built by PassThruScanForDevices.  §7.3.2
#[unsafe(no_mangle)]
pub extern "system" fn PassThruGetNextDevice(psDevice: *mut SDEVICE) -> c_long {
    if psDevice.is_null() {
        return ERR_NULL_PARAMETER;
    }
    ERR_BUFFER_EMPTY
}

/// Establishes communication with the named pass-thru device.  §7.3.3
#[unsafe(no_mangle)]
pub extern "system" fn PassThruOpen(pName: *const c_char, pDeviceID: *mut c_ulong) -> c_long {
    if pName.is_null() || pDeviceID.is_null() {
        return ERR_NULL_PARAMETER;
    }
    ERR_DEVICE_NOT_CONNECTED
}

/// Closes communication with the designated pass-thru device.  §7.3.4
#[unsafe(no_mangle)]
pub extern "system" fn PassThruClose(DeviceID: c_ulong) -> c_long {
    let _ = DeviceID;
    ERR_DEVICE_NOT_OPEN
}

/// Establishes a physical communication channel to the vehicle.  §7.3.5
#[unsafe(no_mangle)]
pub extern "system" fn PassThruConnect(
    DeviceID: c_ulong,
    ProtocolID: c_ulong,
    Flags: c_ulong,
    BaudRate: c_ulong,
    ResourceStruct: RESOURCE_STRUCT,
    pChannelID: *mut c_ulong,
) -> c_long {
    let _ = (DeviceID, ProtocolID, Flags, BaudRate, ResourceStruct);
    if pChannelID.is_null() {
        return ERR_NULL_PARAMETER;
    }
    ERR_DEVICE_NOT_OPEN
}

/// Terminates a physical communication channel.  §7.3.6
#[unsafe(no_mangle)]
pub extern "system" fn PassThruDisconnect(ChannelID: c_ulong) -> c_long {
    let _ = ChannelID;
    ERR_DEVICE_NOT_OPEN
}

/// Establishes a logical communication channel over an existing physical channel.  §7.3.7
#[unsafe(no_mangle)]
pub extern "system" fn PassThruLogicalConnect(
    PhysicalChannelID: c_ulong,
    ProtocolID: c_ulong,
    Flags: c_ulong,
    pChannelDescriptor: *mut c_void,
    pChannelID: *mut c_ulong,
) -> c_long {
    let _ = (PhysicalChannelID, ProtocolID, Flags);
    if pChannelDescriptor.is_null() || pChannelID.is_null() {
        return ERR_NULL_PARAMETER;
    }
    ERR_DEVICE_NOT_OPEN
}

/// Terminates a logical communication channel.  §7.3.8
#[unsafe(no_mangle)]
pub extern "system" fn PassThruLogicalDisconnect(ChannelID: c_ulong) -> c_long {
    let _ = ChannelID;
    ERR_DEVICE_NOT_OPEN
}

/// Waits for messages to become available on a set of channels.  §7.3.9
#[unsafe(no_mangle)]
pub extern "system" fn PassThruSelect(
    ChannelSetPtr: *mut SCHANNELSET,
    SelectType: c_ulong,
    Timeout: c_ulong,
) -> c_long {
    let _ = (SelectType, Timeout);
    if ChannelSetPtr.is_null() {
        return ERR_NULL_PARAMETER;
    }
    ERR_DEVICE_NOT_OPEN
}

/// Reads messages and indications from a channel.  §7.3.10
#[unsafe(no_mangle)]
pub extern "system" fn PassThruReadMsgs(
    ChannelID: c_ulong,
    pMsgs: *mut PASSTHRU_MSG,
    pNumMsgs: *mut c_ulong,
    Timeout: c_ulong,
) -> c_long {
    let _ = (ChannelID, Timeout);
    if pMsgs.is_null() || pNumMsgs.is_null() {
        return ERR_NULL_PARAMETER;
    }
    ERR_DEVICE_NOT_OPEN
}

/// Queues messages on a channel for transmission.  §7.3.11
#[unsafe(no_mangle)]
pub extern "system" fn PassThruQueueMsgs(
    ChannelID: c_ulong,
    pMsgs: *mut PASSTHRU_MSG,
    pNumMsgs: *mut c_ulong,
) -> c_long {
    let _ = ChannelID;
    if pMsgs.is_null() || pNumMsgs.is_null() {
        return ERR_NULL_PARAMETER;
    }
    ERR_DEVICE_NOT_OPEN
}

/// Starts transmitting a message periodically on a channel.  §7.3.12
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
    ERR_DEVICE_NOT_OPEN
}

/// Stops a periodic message.  §7.3.13
#[unsafe(no_mangle)]
pub extern "system" fn PassThruStopPeriodicMsg(ChannelID: c_ulong, MsgID: c_ulong) -> c_long {
    let _ = (ChannelID, MsgID);
    ERR_DEVICE_NOT_OPEN
}

/// Starts a pass or block message filter on a physical channel.  §7.3.14
#[unsafe(no_mangle)]
pub extern "system" fn PassThruStartMsgFilter(
    ChannelID: c_ulong,
    FilterType: c_ulong,
    pMaskMsg: *const PASSTHRU_MSG,
    pPatternMsg: *const PASSTHRU_MSG,
    pFilterID: *mut c_ulong,
) -> c_long {
    let _ = (ChannelID, FilterType);
    if pMaskMsg.is_null() || pPatternMsg.is_null() || pFilterID.is_null() {
        return ERR_NULL_PARAMETER;
    }
    ERR_DEVICE_NOT_OPEN
}

/// Removes a message filter from a channel.  §7.3.15
#[unsafe(no_mangle)]
pub extern "system" fn PassThruStopMsgFilter(ChannelID: c_ulong, FilterID: c_ulong) -> c_long {
    let _ = (ChannelID, FilterID);
    ERR_DEVICE_NOT_OPEN
}

/// Applies a programming voltage or ground to a specific pin.  §7.3.16
#[unsafe(no_mangle)]
pub extern "system" fn PassThruSetProgrammingVoltage(
    DeviceID: c_ulong,
    ResourceStruct: RESOURCE_STRUCT,
    Voltage: c_ulong,
) -> c_long {
    let _ = (DeviceID, ResourceStruct, Voltage);
    ERR_DEVICE_NOT_OPEN
}

/// Returns firmware, DLL, and API version strings.  §7.3.17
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
    ERR_DEVICE_NOT_OPEN
}

/// Returns a text description of the last error.  §7.3.18
///
/// Must always succeed — spec forbids returning ERR_NOT_SUPPORTED here.
/// May be called before PassThruOpen, so no device-open check is performed.
#[unsafe(no_mangle)]
pub extern "system" fn PassThruGetLastError(pErrorDescription: *mut c_char) -> c_long {
    if pErrorDescription.is_null() {
        return ERR_NULL_PARAMETER;
    }
    unsafe {
        *pErrorDescription = 0;
    }
    STATUS_NOERROR
}

/// General I/O control for channel and device configuration.  §7.3.19
#[unsafe(no_mangle)]
pub extern "system" fn PassThruIoctl(
    ControlTarget: c_ulong,
    IoctlID: c_ulong,
    InputPtr: *mut c_void,
    OutputPtr: *mut c_void,
) -> c_long {
    let _ = (ControlTarget, IoctlID, InputPtr, OutputPtr);
    ERR_DEVICE_NOT_OPEN
}
