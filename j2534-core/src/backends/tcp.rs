//! TCP transport backend.
//!
//! Wraps a [`std::net::TcpStream`] as a [`Transport`](crate::transport::Transport).
//! Uses only the standard library — no external crate dependency.
//!
//! Typical use: connect to a network-attached J2534 device that exposes a
//! raw TCP socket on a well-known port.  The framing protocol (header,
//! length, checksum) is identical to the USB bulk and serial transports and
//! lives in the device layer, not here.

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use crate::error::TransportError;
use crate::transport::Transport;

/// TCP transport wrapping a [`TcpStream`].
pub struct TcpTransport {
    stream: TcpStream,
}

impl TcpTransport {
    /// Connect to `addr` with the given read/write timeout.
    ///
    /// Pass `None` for `timeout` to use the OS default (blocking forever).
    pub fn connect<A: ToSocketAddrs>(
        addr: A,
        timeout: Option<Duration>,
    ) -> Result<Self, TransportError> {
        let stream = TcpStream::connect(addr)?;
        if let Some(t) = timeout {
            stream.set_read_timeout(Some(t))?;
            stream.set_write_timeout(Some(t))?;
        }
        Ok(Self { stream })
    }

    /// Return the remote address of the connection.
    pub fn peer_addr(&self) -> std::io::Result<std::net::SocketAddr> {
        self.stream.peer_addr()
    }
}

impl Transport for TcpTransport {
    fn write_all(&mut self, buf: &[u8]) -> Result<(), TransportError> {
        self.stream.write_all(buf).map_err(TransportError::Io)
    }

    fn read(&mut self, buf: &mut [u8]) -> Result<usize, TransportError> {
        self.stream.read(buf).map_err(|e| {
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
        self.stream.flush().map_err(TransportError::Io)
    }
}
