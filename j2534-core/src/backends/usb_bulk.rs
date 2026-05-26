//! USB bulk transport backend (stub).
//!
//! Wraps a `rusb` device handle as a [`Transport`](crate::transport::Transport).
//! Requires the `backend-usb-bulk` feature.
//!
//! This is a skeleton: endpoint addresses, interface numbers, VID/PID, and
//! the actual transfer logic must be filled in once the STM32G474 firmware
//! protocol is finalised.
//!
//! Typical configuration for a custom J2534 device:
//! - Interface 0, alternate setting 0
//! - Bulk OUT endpoint (host → device): `0x01`
//! - Bulk IN  endpoint (device → host): `0x81`
//! - Max packet size: 64 bytes (USB FS)

use std::time::Duration;

use rusb::{DeviceHandle, GlobalContext};

use crate::error::TransportError;
use crate::transport::Transport;

/// USB bulk transport wrapping a `rusb` device handle.
pub struct UsbBulkTransport {
    handle: DeviceHandle<GlobalContext>,
    ep_out: u8,
    ep_in: u8,
    timeout: Duration,
}

impl UsbBulkTransport {
    /// Open the first USB device matching `vid`/`pid` and claim `interface`.
    ///
    /// `ep_out` and `ep_in` are the bulk endpoint addresses
    /// (e.g., `0x01` for OUT, `0x81` for IN).
    pub fn open(
        vid: u16,
        pid: u16,
        interface: u8,
        ep_out: u8,
        ep_in: u8,
        timeout: Duration,
    ) -> Result<Self, TransportError> {
        let handle = rusb::open_device_with_vid_pid(vid, pid)
            .ok_or_else(|| TransportError::Io(std::io::Error::other("USB device not found")))?;

        handle
            .claim_interface(interface)
            .map_err(|e| TransportError::Io(std::io::Error::other(e)))?;

        Ok(Self {
            handle,
            ep_out,
            ep_in,
            timeout,
        })
    }
}

impl Transport for UsbBulkTransport {
    fn write_all(&mut self, buf: &[u8]) -> Result<(), TransportError> {
        let mut written = 0;
        while written < buf.len() {
            let n = self
                .handle
                .write_bulk(self.ep_out, &buf[written..], self.timeout)
                .map_err(|e| TransportError::Io(std::io::Error::other(e)))?;
            written += n;
        }
        Ok(())
    }

    fn read(&mut self, buf: &mut [u8]) -> Result<usize, TransportError> {
        self.handle
            .read_bulk(self.ep_in, buf, self.timeout)
            .map_err(|e| {
                if e == rusb::Error::Timeout {
                    TransportError::Timeout
                } else {
                    TransportError::Io(std::io::Error::other(e))
                }
            })
    }

    fn flush(&mut self) -> Result<(), TransportError> {
        Ok(())
    }
}
