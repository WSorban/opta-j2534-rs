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

use serialport::SerialPort;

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

    /// Clone the underlying port handle and spawn a reader thread that
    /// continuously reads bytes and forwards them via the returned channel.
    /// The thread exits when the [`Receiver`] end is dropped.
    ///
    /// [`Receiver`]: std::sync::mpsc::Receiver
    pub fn spawn_reader(
        &self,
    ) -> Result<
        (std::sync::mpsc::Receiver<Vec<u8>>, std::thread::JoinHandle<()>),
        TransportError,
    > {
        let mut port = self.port
            .try_clone()
            .map_err(|e| TransportError::Io(std::io::Error::other(e)))?;
        let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
        let handle = std::thread::spawn(move || {
            let mut tmp = [0u8; 256];
            loop {
                match port.read(&mut tmp) {
                    Ok(n) if n > 0 => {
                        if tx.send(tmp[..n].to_vec()).is_err() {
                            break; // receiver dropped — main thread shutting down
                        }
                    }
                    Ok(_) => {}
                    Err(ref e)
                        if e.kind() == std::io::ErrorKind::TimedOut
                            || e.kind() == std::io::ErrorKind::WouldBlock => {}
                    Err(_) => break, // device disconnected or fatal I/O error
                }
            }
        });
        Ok((rx, handle))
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
