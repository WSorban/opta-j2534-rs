//! OPTA pass-thru device — STM32G474 USB FS via bulk transfer.
//!
//! Enable with `--features device-opta`.
//!
//! # Status
//! Skeleton only.  `open` establishes the USB connection; all channel and
//! message operations return [`DeviceError::NotConnected`] until the
//! framing protocol is implemented.
//!
//! # USB identifiers
//! `OPTA_VID` and `OPTA_PID` are placeholders; fill them in once the
//! firmware assigns permanent identifiers.

use std::time::Duration;

use crate::backends::usb_bulk::UsbBulkTransport;
use crate::device::Device;
use crate::error::DeviceError;
use crate::types::{Filter, IoctlData, Msg, ProgrammingTarget, VersionInfo};

const OPTA_VID: u16 = 0x0000; // TODO: assign firmware VID
const OPTA_PID: u16 = 0x0000; // TODO: assign firmware PID
const OPTA_INTERFACE: u8 = 0;
const OPTA_EP_OUT: u8 = 0x01;
const OPTA_EP_IN: u8 = 0x81;
const USB_TIMEOUT: Duration = Duration::from_millis(1000);

const DEVICE_ID: u32 = 1;
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// OPTA pass-thru [`Device`] backed by USB bulk transfer.
pub struct OptaDevice {
    transport: Option<UsbBulkTransport>,
    last_error: String,
}

impl OptaDevice {
    pub fn new() -> Self {
        Self {
            transport: None,
            last_error: String::new(),
        }
    }
}

impl Default for OptaDevice {
    fn default() -> Self {
        Self::new()
    }
}

impl Device for OptaDevice {
    fn open(&mut self, _name: Option<&str>) -> Result<u32, DeviceError> {
        let t = UsbBulkTransport::open(
            OPTA_VID,
            OPTA_PID,
            OPTA_INTERFACE,
            OPTA_EP_OUT,
            OPTA_EP_IN,
            USB_TIMEOUT,
        )?;
        self.transport = Some(t);
        Ok(DEVICE_ID)
    }

    fn close(&mut self, device_id: u32) -> Result<(), DeviceError> {
        if device_id != DEVICE_ID {
            return Err(DeviceError::InvalidDeviceId);
        }
        self.transport = None;
        Ok(())
    }

    fn connect(
        &mut self,
        device_id: u32,
        _protocol_id: u32,
        _flags: u32,
        _baud_rate: u32,
    ) -> Result<u32, DeviceError> {
        if device_id != DEVICE_ID || self.transport.is_none() {
            return Err(DeviceError::InvalidDeviceId);
        }
        Err(DeviceError::NotConnected) // TODO: implement channel open via framing protocol
    }

    fn disconnect(&mut self, _channel_id: u32) -> Result<(), DeviceError> {
        Err(DeviceError::NotConnected)
    }

    fn read_msgs(
        &mut self,
        _channel_id: u32,
        _count: u32,
        _timeout_ms: u32,
    ) -> Result<Vec<Msg>, DeviceError> {
        Err(DeviceError::NotConnected)
    }

    fn write_msgs(
        &mut self,
        _channel_id: u32,
        _msgs: &[Msg],
        _timeout_ms: u32,
    ) -> Result<u32, DeviceError> {
        Err(DeviceError::NotConnected)
    }

    fn start_periodic_msg(
        &mut self,
        _channel_id: u32,
        _msg: &Msg,
        _interval_ms: u32,
    ) -> Result<u32, DeviceError> {
        Err(DeviceError::NotConnected)
    }

    fn stop_periodic_msg(&mut self, _channel_id: u32, _msg_id: u32) -> Result<(), DeviceError> {
        Err(DeviceError::NotConnected)
    }

    fn start_msg_filter(&mut self, _channel_id: u32, _filter: &Filter) -> Result<u32, DeviceError> {
        Err(DeviceError::NotConnected)
    }

    fn stop_msg_filter(&mut self, _channel_id: u32, _filter_id: u32) -> Result<(), DeviceError> {
        Err(DeviceError::NotConnected)
    }

    fn set_programming_voltage(
        &mut self,
        device_id: u32,
        _target: &ProgrammingTarget,
        _voltage_mv: u32,
    ) -> Result<(), DeviceError> {
        if device_id != DEVICE_ID || self.transport.is_none() {
            return Err(DeviceError::InvalidDeviceId);
        }
        Err(DeviceError::NotConnected)
    }

    fn read_version(&self, device_id: u32) -> Result<VersionInfo, DeviceError> {
        if device_id != DEVICE_ID || self.transport.is_none() {
            return Err(DeviceError::InvalidDeviceId);
        }
        Ok(VersionInfo {
            firmware: "unknown".to_owned(),
            dll: VERSION.to_owned(),
            api: "04.04".to_owned(),
        })
    }

    fn get_last_error(&self) -> String {
        self.last_error.clone()
    }

    fn ioctl(
        &mut self,
        _control_target: u32,
        _ioctl_id: u32,
        _input: Option<&IoctlData>,
    ) -> Result<Option<IoctlData>, DeviceError> {
        Err(DeviceError::NotConnected)
    }
}
