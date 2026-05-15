//! Serial / UART transport backend.
//!
//! Wraps a [`serialport::SerialPort`] as a [`Transport`](crate::transport::Transport).
//! Requires the `backend-serial` feature.
//!
//! Covers both:
//! - Physical UART connected via a USB-UART adapter (FTDI, CP2102, CH340, …)
//! - USB CDC-ACM virtual COM ports (same `COMn` / `/dev/ttyACMn` interface)
//!
//! The framing protocol is identical to the USB bulk transport; only the
//! underlying byte channel differs.

use std::io::{Read, Write};
use std::time::Duration;

use serialport::{ClearBuffer, SerialPort};

use crate::error::TransportError;
use crate::transport::Transport;

/// Serial transport wrapping a [`SerialPort`] trait object.
pub struct SerialTransport {
    port: Box<dyn SerialPort>,
}

impl SerialTransport {
    /// Open the serial port at `path` with the given baud rate and timeout.
    ///
    /// `path` is a port name like `"COM3"` on Windows or `"/dev/ttyUSB0"` on Linux.
    pub fn open(path: &str, baud_rate: u32, timeout: Duration) -> Result<Self, TransportError> {
        let port = serialport::new(path, baud_rate)
            .timeout(timeout)
            .open()
            .map_err(|e| TransportError::Io(std::io::Error::other(e)))?;
        Ok(Self { port })
    }

    /// Return the port name as reported by the underlying driver.
    pub fn name(&self) -> Option<String> { self.port.name() }

    /// Discard all bytes waiting in the OS RX and TX buffers.
    pub fn clear(&mut self) -> Result<(), TransportError> {
        self.port.clear(ClearBuffer::All).map_err(|e| TransportError::Io(std::io::Error::other(e)))
    }

    /// Discard only the OS RX (receive) buffer.
    pub fn clear_rx(&mut self) -> Result<(), TransportError> {
        self.port.clear(ClearBuffer::Input).map_err(|e| TransportError::Io(std::io::Error::other(e)))
    }
}

impl Transport for SerialTransport {
    fn write_all(&mut self, buf: &[u8]) -> Result<(), TransportError> {
        self.port.write_all(buf).map_err(TransportError::Io)
    }

    fn read(&mut self, buf: &mut [u8]) -> Result<usize, TransportError> {
        self.port.read(buf).map_err(|e| {
            if e.kind() == std::io::ErrorKind::TimedOut
                || e.kind() == std::io::ErrorKind::WouldBlock
            {
                TransportError::Timeout
            } else {
                TransportError::Io(e)
            }
        })
    }

    fn flush(&mut self) -> Result<(), TransportError> {
        self.port.flush().map_err(TransportError::Io)
    }
}
