//! Device implementations, one per target device.
//!
//! Enable a device at build time by setting its feature flag in the consuming
//! crate (e.g. `--features device-opta`).  The device implementation
//! internally selects and configures the appropriate transport.
//!
//! | Module     | Feature              | Transport       |
//! |------------|----------------------|-----------------|
//! | loopback   | `device-loopback`    | none            |
//! | opta       | `device-opta`        | USB bulk (rusb) |
//! | seeedstudio| `device-seeedstudio` | serial          |
//! | ftdikline  | `device-ftdi-kline`  | serial          |
//! | tactrix    | `device-tactrix`     | USB bulk (rusb) |

#[cfg(feature = "device-loopback")]
pub mod loopback;

#[cfg(feature = "device-opta")]
pub mod opta;

#[cfg(feature = "device-seeedstudio")]
pub mod seeedstudio;

#[cfg(feature = "device-ftdi-kline")]
pub mod ftdikline;

#[cfg(feature = "device-tactrix")]
pub mod tactrix;
