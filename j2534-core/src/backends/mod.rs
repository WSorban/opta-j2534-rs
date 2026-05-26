//! Raw transport implementations.
//!
//! These are internal to `j2534-core`.  Select a device via its feature flag
//! (e.g. `device-tactrix`) — the device pulls in whichever transport it needs.
//!
//! | Module     | Internal gate       | Dep              |
//! |------------|---------------------|------------------|
//! | tcp        | always              | none             |
//! | usb_bulk   | `_transport-usb`    | `rusb`           |
//! | serial     | `_transport-serial` | `serialport`     |

pub mod tcp;

#[cfg(feature = "_transport-usb")]
pub mod usb_bulk;

#[cfg(feature = "_transport-serial")]
pub mod serial;
