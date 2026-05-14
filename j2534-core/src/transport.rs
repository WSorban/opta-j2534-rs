//! Raw byte-stream transport abstraction.
//!
//! A [`Transport`] carries framed bytes between the host and a J2534 device.
//! Higher-level framing and protocol logic lives in the device layer; a
//! transport knows nothing about J2534 semantics — it only moves bytes.
//!
//! Implementations:
//! - [`crate::backends::tcp::TcpTransport`]          — network via `TcpStream`
//! - [`crate::backends::serial::SerialTransport`]    — UART / virtual COM port
//! - [`crate::backends::usb_bulk::UsbBulkTransport`] — USB bulk endpoints

use crate::error::TransportError;

/// Raw byte-stream I/O used by transport-backed [`Device`](crate::device::Device) implementations.
///
/// Implementors must be `Send` so they can be moved into a device thread.
/// All operations are blocking; callers are expected to manage timeouts at the
/// device layer, not here.
pub trait Transport: Send {
    /// Write all bytes in `buf` to the transport, blocking until complete.
    fn write_all(&mut self, buf: &[u8]) -> Result<(), TransportError>;

    /// Read bytes from the transport into `buf`, returning the number of bytes
    /// actually read.  A return value of `0` indicates end-of-stream.
    fn read(&mut self, buf: &mut [u8]) -> Result<usize, TransportError>;

    /// Flush any internally buffered bytes to the underlying medium.
    fn flush(&mut self) -> Result<(), TransportError>;
}
