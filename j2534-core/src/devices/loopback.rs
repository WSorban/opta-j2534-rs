//! In-process loopback device.
//!
//! Implements [`Device`] directly — no transport, no hardware.  Messages
//! written to a channel are immediately placed in that channel's receive
//! queue, making it useful for unit tests and CI pipelines.
//!
//! Enable with `--features device-loopback`.

pub const META: super::DeviceMeta = super::DeviceMeta {
    slug: "loopback",
    vendor: "OPTA",
    name: "OPTA: Loopback",
    key: "OPTA_Loopback",
    protocols: super::PROTO_ALL_0404,
};

#[cfg(feature = "device-loopback")]
pub use self::imp::*;

#[cfg(feature = "device-loopback")]
mod imp {

    use std::collections::VecDeque;

    use crate::device::Device;
    use crate::error::DeviceError;
    use crate::types::{Filter, IoctlData, Msg, ProgrammingTarget, VersionInfo};

    const DEVICE_ID: u32 = 1;
    const CHANNEL_ID: u32 = 1;
    const VERSION: &str = env!("CARGO_PKG_VERSION");

    /// In-process loopback [`Device`].
    #[derive(Debug, Default)]
    pub struct LoopbackDevice {
        open: bool,
        channel_open: bool,
        rx_queue: VecDeque<Msg>,
        filters: Vec<(u32, Filter)>,
        periodic_msgs: Vec<(u32, Msg, u32)>,
        next_filter_id: u32,
        next_periodic_id: u32,
        last_error: String,
    }

    impl LoopbackDevice {
        pub fn new() -> Self {
            Self::default()
        }
    }

    impl Device for LoopbackDevice {
        fn open(&mut self, _name: Option<&str>) -> Result<u32, DeviceError> {
            self.open = true;
            self.last_error.clear();
            Ok(DEVICE_ID)
        }

        fn close(&mut self, device_id: u32) -> Result<(), DeviceError> {
            if device_id != DEVICE_ID {
                return Err(DeviceError::InvalidDeviceId);
            }
            *self = Self::default();
            Ok(())
        }

        fn connect(
            &mut self,
            device_id: u32,
            _protocol_id: u32,
            _flags: u32,
            _baud_rate: u32,
        ) -> Result<u32, DeviceError> {
            if !self.open || device_id != DEVICE_ID {
                return Err(DeviceError::InvalidDeviceId);
            }
            if self.channel_open {
                return Err(DeviceError::ExceededLimit);
            }
            self.channel_open = true;
            Ok(CHANNEL_ID)
        }

        fn disconnect(&mut self, channel_id: u32) -> Result<(), DeviceError> {
            if channel_id != CHANNEL_ID || !self.channel_open {
                return Err(DeviceError::InvalidChannelId);
            }
            self.channel_open = false;
            self.rx_queue.clear();
            self.filters.clear();
            self.periodic_msgs.clear();
            Ok(())
        }

        fn read_msgs(
            &mut self,
            channel_id: u32,
            count: u32,
            _timeout_ms: u32,
        ) -> Result<Vec<Msg>, DeviceError> {
            if channel_id != CHANNEL_ID || !self.channel_open {
                return Err(DeviceError::InvalidChannelId);
            }
            let n = (count as usize).min(self.rx_queue.len());
            Ok(self.rx_queue.drain(..n).collect())
        }

        fn write_msgs(
            &mut self,
            channel_id: u32,
            msgs: &[Msg],
            _timeout_ms: u32,
        ) -> Result<u32, DeviceError> {
            if channel_id != CHANNEL_ID || !self.channel_open {
                return Err(DeviceError::InvalidChannelId);
            }
            for msg in msgs {
                self.rx_queue.push_back(msg.clone());
            }
            Ok(msgs.len() as u32)
        }

        fn start_periodic_msg(
            &mut self,
            channel_id: u32,
            msg: &Msg,
            interval_ms: u32,
        ) -> Result<u32, DeviceError> {
            if channel_id != CHANNEL_ID || !self.channel_open {
                return Err(DeviceError::InvalidChannelId);
            }
            let id = self.next_periodic_id;
            self.next_periodic_id += 1;
            self.periodic_msgs.push((id, msg.clone(), interval_ms));
            Ok(id)
        }

        fn stop_periodic_msg(&mut self, channel_id: u32, msg_id: u32) -> Result<(), DeviceError> {
            if channel_id != CHANNEL_ID || !self.channel_open {
                return Err(DeviceError::InvalidChannelId);
            }
            let before = self.periodic_msgs.len();
            self.periodic_msgs.retain(|(id, _, _)| *id != msg_id);
            if self.periodic_msgs.len() == before {
                return Err(DeviceError::InvalidChannelId);
            }
            Ok(())
        }

        fn start_msg_filter(
            &mut self,
            channel_id: u32,
            filter: &Filter,
        ) -> Result<u32, DeviceError> {
            if channel_id != CHANNEL_ID || !self.channel_open {
                return Err(DeviceError::InvalidChannelId);
            }
            let id = self.next_filter_id;
            self.next_filter_id += 1;
            self.filters.push((id, filter.clone()));
            Ok(id)
        }

        fn stop_msg_filter(&mut self, channel_id: u32, filter_id: u32) -> Result<(), DeviceError> {
            if channel_id != CHANNEL_ID || !self.channel_open {
                return Err(DeviceError::InvalidChannelId);
            }
            let before = self.filters.len();
            self.filters.retain(|(id, _)| *id != filter_id);
            if self.filters.len() == before {
                return Err(DeviceError::InvalidChannelId);
            }
            Ok(())
        }

        fn set_programming_voltage(
            &mut self,
            device_id: u32,
            _target: &ProgrammingTarget,
            _voltage_mv: u32,
        ) -> Result<(), DeviceError> {
            if !self.open || device_id != DEVICE_ID {
                return Err(DeviceError::InvalidDeviceId);
            }
            Ok(())
        }

        fn read_version(&self, device_id: u32) -> Result<VersionInfo, DeviceError> {
            if !self.open || device_id != DEVICE_ID {
                return Err(DeviceError::InvalidDeviceId);
            }
            Ok(VersionInfo {
                firmware: VERSION.to_owned(),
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
            Ok(None)
        }
    }
} // mod imp
