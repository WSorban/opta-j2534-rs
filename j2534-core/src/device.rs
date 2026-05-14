//! Version-agnostic J2534 device trait.
//!
//! Both shim crates (`j2534-0404`, `j2534-0500`) delegate their exported
//! API functions to an implementation of this trait.  The trait covers the
//! full v5.00 surface; v4.04-only implementations can return
//! [`DeviceError::NotSupported`] for the four v5.00-only methods, which are
//! provided as defaulted methods below.

use crate::error::DeviceError;
use crate::types::{Filter, IoctlData, LogicalDescriptor, Msg, ProgrammingTarget, VersionInfo};

/// Version-agnostic J2534 device.
///
/// Implementors must be `Send` so they can be moved into a
/// `Mutex<Box<dyn Device>>`.  `Mutex<T>` is itself `Sync` whenever `T: Send`,
/// so the global DLL state (`OnceLock<Mutex<Box<dyn Device>>>`) does not
/// require `Device: Sync`.
pub trait Device: Send {
    // ------------------------------------------------------------------
    // Core v4.04 / v5.00 methods (14 functions present in both versions)
    // ------------------------------------------------------------------

    /// Open the device and return a device handle.
    ///
    /// `name` is `None` for v4.04 (reserved / must be NULL in that API) or
    /// a non-empty device name string for v5.00.
    fn open(&mut self, name: Option<&str>) -> Result<u32, DeviceError>;

    /// Close the device identified by `device_id`.
    fn close(&mut self, device_id: u32) -> Result<(), DeviceError>;

    /// Open a protocol channel and return a channel handle.
    fn connect(
        &mut self,
        device_id: u32,
        protocol_id: u32,
        flags: u32,
        baud_rate: u32,
    ) -> Result<u32, DeviceError>;

    /// Close the protocol channel identified by `channel_id`.
    fn disconnect(&mut self, channel_id: u32) -> Result<(), DeviceError>;

    /// Read up to `count` messages from the channel receive buffer.
    ///
    /// `timeout_ms` of `0` returns immediately; non-zero blocks until at
    /// least one message is available or the timeout expires.
    fn read_msgs(
        &mut self,
        channel_id: u32,
        count: u32,
        timeout_ms: u32,
    ) -> Result<Vec<Msg>, DeviceError>;

    /// Write `msgs` to the channel.
    ///
    /// `timeout_ms` of `0` queues as many as possible and returns
    /// immediately; non-zero blocks until all messages are sent.
    /// Returns the number of messages actually transmitted.
    fn write_msgs(
        &mut self,
        channel_id: u32,
        msgs: &[Msg],
        timeout_ms: u32,
    ) -> Result<u32, DeviceError>;

    /// Start transmitting `msg` periodically every `interval_ms` milliseconds.
    ///
    /// Returns a periodic-message handle.
    fn start_periodic_msg(
        &mut self,
        channel_id: u32,
        msg: &Msg,
        interval_ms: u32,
    ) -> Result<u32, DeviceError>;

    /// Stop the periodic message identified by `msg_id`.
    fn stop_periodic_msg(&mut self, channel_id: u32, msg_id: u32) -> Result<(), DeviceError>;

    /// Install a message filter on the channel.
    ///
    /// Returns a filter handle.
    fn start_msg_filter(
        &mut self,
        channel_id: u32,
        filter: &Filter,
    ) -> Result<u32, DeviceError>;

    /// Remove the message filter identified by `filter_id`.
    fn stop_msg_filter(&mut self, channel_id: u32, filter_id: u32) -> Result<(), DeviceError>;

    /// Apply a programming voltage (or ground) to a pin or resource.
    fn set_programming_voltage(
        &mut self,
        device_id: u32,
        target: &ProgrammingTarget,
        voltage_mv: u32,
    ) -> Result<(), DeviceError>;

    /// Return firmware, DLL, and API version strings.
    fn read_version(&self, device_id: u32) -> Result<VersionInfo, DeviceError>;

    /// Return a text description of the last error that occurred.
    ///
    /// Must never fail; implementations should return an empty string on
    /// success rather than an `Err`.
    fn get_last_error(&self) -> String;

    /// Perform a general I/O control operation.
    fn ioctl(
        &mut self,
        control_target: u32,
        ioctl_id: u32,
        input: Option<&IoctlData>,
    ) -> Result<Option<IoctlData>, DeviceError>;

    // ------------------------------------------------------------------
    // v5.00-only methods (default: DeviceError::NotSupported)
    // ------------------------------------------------------------------

    /// Build an enumeration list of accessible pass-thru devices.
    ///
    /// Returns the number of devices found.  Default implementation returns
    /// `DeviceError::NotSupported` for v4.04 devices.
    fn scan_for_devices(&mut self) -> Result<u32, DeviceError> {
        Err(DeviceError::NotSupported)
    }

    /// Return the next [`crate::types::SDevice`]-equivalent from the scan list.
    ///
    /// Default implementation returns `DeviceError::NotSupported`.
    fn get_next_device(&mut self) -> Result<DeviceInfo, DeviceError> {
        Err(DeviceError::NotSupported)
    }

    /// Open a logical ISO 15765 channel over an existing physical CAN channel.
    ///
    /// Default implementation returns `DeviceError::NotSupported`.
    fn logical_connect(
        &mut self,
        physical_channel_id: u32,
        protocol_id: u32,
        flags: u32,
        descriptor: &LogicalDescriptor,
    ) -> Result<u32, DeviceError> {
        let _ = (physical_channel_id, protocol_id, flags, descriptor);
        Err(DeviceError::NotSupported)
    }

    /// Close a logical channel.
    ///
    /// Default implementation returns `DeviceError::NotSupported`.
    fn logical_disconnect(&mut self, channel_id: u32) -> Result<(), DeviceError> {
        let _ = channel_id;
        Err(DeviceError::NotSupported)
    }

    /// Wait for messages to be available on any of the specified channels.
    ///
    /// Default implementation returns `DeviceError::NotSupported`.
    fn select(
        &mut self,
        channel_ids: &[u32],
        threshold: u32,
        timeout_ms: u32,
    ) -> Result<Vec<u32>, DeviceError> {
        let _ = (channel_ids, threshold, timeout_ms);
        Err(DeviceError::NotSupported)
    }

    /// Queue messages for transmission without blocking (v5.00 `PassThruQueueMsgs`).
    ///
    /// Returns the number of messages actually queued.  Default implementation
    /// returns `DeviceError::NotSupported`.
    fn queue_msgs(&mut self, channel_id: u32, msgs: &[Msg]) -> Result<u32, DeviceError> {
        let _ = (channel_id, msgs);
        Err(DeviceError::NotSupported)
    }
}

/// Metadata about a discovered pass-thru device (v5.00 `SDEVICE` equivalent).
#[derive(Clone, Debug, Default)]
pub struct DeviceInfo {
    /// Human-readable device name (≤ 79 UTF-8 characters).
    pub name: String,
    /// Device availability state (0 = unknown, 1 = available, 2 = in use).
    pub available: u32,
    /// DLL/firmware compatibility status.
    pub dll_fw_status: u32,
    /// Connection medium (0 = unknown, 1 = wireless, 2 = wired).
    pub connect_media: u32,
    /// Host-to-device connection speed in bits per second.
    pub connect_speed: u32,
    /// Signal quality percentage (0–100), or `0xFFFF_FFFF` if unknown.
    pub signal_quality: u32,
    /// Signal strength percentage (0–100), or `0xFFFF_FFFF` if unknown.
    pub signal_strength: u32,
}
