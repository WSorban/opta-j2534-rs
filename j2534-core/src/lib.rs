//! Core J2534 device and transport abstractions.
//!
//! This crate provides:
//!
//! - [`device::Device`] — version-agnostic J2534 device trait (14 required
//!   methods + 6 defaulted v5.00-only methods).
//! - [`transport::Transport`] — raw byte-stream trait implemented by the
//!   network, serial, and USB bulk backends.
//! - [`types`] — Rust-native equivalents of the J2534 C structs, used as
//!   the common currency between the API shim crates and the backends.
//! - [`error`] — [`error::TransportError`] and [`error::DeviceError`] enums.
//! - [`backends`] — pluggable backend implementations, each gated behind a
//!   Cargo feature flag.
//!
//! # Feature flags
//!
//! | Flag               | Enables                          | Extra dep     |
//! |--------------------|----------------------------------|---------------|
//! | `backend-loopback` | [`backends::loopback`]           | none          |
//! | `backend-tcp`      | [`backends::tcp`]                | none          |
//! | `backend-serial`   | [`backends::serial`]             | `serialport`  |
//! | `backend-usb-bulk` | [`backends::usb_bulk`]           | `rusb`        |

#![allow(dead_code)]

pub mod backends;
pub mod device;
pub mod devices;
pub mod discover;
pub mod error;
pub mod isotp;
pub mod transport;
pub mod types;
