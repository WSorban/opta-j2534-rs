//! Error types for transport and device layers.

use std::fmt;

/// Errors produced by a [`Transport`](crate::transport::Transport) implementation.
#[derive(Debug)]
pub enum TransportError {
    /// The underlying I/O operation failed.
    Io(std::io::Error),
    /// The transport was closed or disconnected.
    Disconnected,
    /// A frame exceeded the maximum allowed length.
    FrameTooLarge { len: usize, max: usize },
    /// The received frame was malformed (bad header, checksum, etc.).
    MalformedFrame,
    /// The operation timed out before completing.
    Timeout,
}

impl fmt::Display for TransportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e)                    => write!(f, "I/O error: {e}"),
            Self::Disconnected             => write!(f, "transport disconnected"),
            Self::FrameTooLarge { len, max } => {
                write!(f, "frame length {len} exceeds maximum {max}")
            }
            Self::MalformedFrame           => write!(f, "malformed frame"),
            Self::Timeout                  => write!(f, "operation timed out"),
        }
    }
}

impl std::error::Error for TransportError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        if let Self::Io(e) = self { Some(e) } else { None }
    }
}

impl From<std::io::Error> for TransportError {
    fn from(e: std::io::Error) -> Self { Self::Io(e) }
}

/// Errors produced by a [`Device`](crate::device::Device) implementation.
#[derive(Debug)]
pub enum DeviceError {
    /// The device is not physically connected or powered.
    NotConnected,
    /// The device handle is not open / `PassThruOpen` has not been called.
    NotOpen,
    /// The supplied device ID does not refer to an open device.
    InvalidDeviceId,
    /// The supplied channel ID does not refer to an open channel.
    InvalidChannelId,
    /// The requested operation is not supported by this device or API version.
    NotSupported,
    /// A required output pointer argument was null.
    NullParameter,
    /// The supplied protocol ID is not supported.
    InvalidProtocolId,
    /// A configuration or IOCTL parameter value was out of range.
    InvalidParam { param: u32, value: u32 },
    /// The channel already has the maximum number of filters.
    ExceededLimit,
    /// The receive buffer was empty when a read was attempted.
    BufferEmpty,
    /// The transmit buffer is full.
    BufferFull,
    /// The transport layer reported an error.
    Transport(TransportError),
    /// An unexpected internal error occurred.
    Internal(String),
}

impl fmt::Display for DeviceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotConnected           => write!(f, "device not connected"),
            Self::NotOpen                => write!(f, "device not open"),
            Self::InvalidDeviceId        => write!(f, "invalid device ID"),
            Self::InvalidChannelId       => write!(f, "invalid channel ID"),
            Self::NotSupported           => write!(f, "operation not supported"),
            Self::NullParameter          => write!(f, "null parameter"),
            Self::InvalidProtocolId      => write!(f, "invalid protocol ID"),
            Self::InvalidParam { param, value } => {
                write!(f, "invalid value {value:#010x} for parameter {param:#010x}")
            }
            Self::ExceededLimit          => write!(f, "exceeded maximum resource count"),
            Self::BufferEmpty            => write!(f, "receive buffer empty"),
            Self::BufferFull             => write!(f, "transmit buffer full"),
            Self::Transport(e)           => write!(f, "transport error: {e}"),
            Self::Internal(s)            => write!(f, "internal error: {s}"),
        }
    }
}

impl std::error::Error for DeviceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        if let Self::Transport(e) = self { Some(e) } else { None }
    }
}

impl From<TransportError> for DeviceError {
    fn from(e: TransportError) -> Self { Self::Transport(e) }
}
