//! Device implementations, one per target device.
//!
//! Enable a device at build time by setting its feature flag in the consuming
//! crate (e.g. `--features device-tactrix`).  The device implementation
//! internally selects and configures the appropriate transport.
//!
//! | Module        | Feature                  | Transport       |
//! |---------------|--------------------------|-----------------|
//! | loopback      | `device-loopback`        | none            |
//! | nucleo_f446re | `device-nucleo-f446re`   | USB bulk (rusb) |
//! | seeedstudio   | `device-seeedstudio`     | serial          |
//! | ftdikline     | `device-ftdi-kline`      | serial          |
//! | tactrix       | `device-tactrix`         | USB bulk (rusb) |
//!
//! Every device module also exposes a `META` constant of type [`DeviceMeta`]
//! — installer/build tooling reads these without enabling any device feature.

pub mod loopback;
pub mod nucleo_f446re;
pub mod seeedstudio;
pub mod ftdikline;
pub mod tactrix;

// ── Device metadata ──────────────────────────────────────────────────────────

/// Static branding + capability data for a J2534 device.
///
/// Each device's source file owns its own `META: DeviceMeta` constant and the
/// installer/build tooling (`xtask`) consumes them via [`ALL`] / [`by_slug`].
/// Runtime code does not read these fields; they exist purely to drive
/// Windows registry install, artifact naming, and packaging.
#[derive(Debug, Clone, Copy)]
pub struct DeviceMeta {
    /// CLI / feature-flag slug (e.g. `"tactrix"`, matches `--device tactrix`
    /// and the `device-tactrix` Cargo feature).
    pub slug: &'static str,
    /// Hardware manufacturer — written as the `"Vendor"` registry value.
    /// Keep this matching the real device vendor; some diagnostic apps
    /// filter on it.
    pub vendor: &'static str,
    /// Display name shown in PassThru selection dialogs — written as the
    /// `"Name"` registry value.
    pub name: &'static str,
    /// Windows registry subkey (under `…\PassThruSupport.<api>\`).
    /// Machine-friendly slug, no spaces.
    pub key: &'static str,
    /// `ProtocolsSupported` bitmask (SAE J2534-1:2004 §3.5, bit N-1 = protocol N).
    pub protocols: u32,
}

// J2534 v04.04 `ProtocolsSupported` bitmask (SAE J2534-1:2004 §3.5).
pub const PROTO_J1850VPW: u32 = 1 << 0;
pub const PROTO_J1850PWM: u32 = 1 << 1;
pub const PROTO_ISO9141: u32 = 1 << 2;
pub const PROTO_ISO14230: u32 = 1 << 3;
pub const PROTO_CAN: u32 = 1 << 4;
pub const PROTO_ISO15765: u32 = 1 << 5;
pub const PROTO_SCI_A_ENGINE: u32 = 1 << 6;
pub const PROTO_SCI_A_TRANS: u32 = 1 << 7;
pub const PROTO_SCI_B_ENGINE: u32 = 1 << 8;
pub const PROTO_SCI_B_TRANS: u32 = 1 << 9;
pub const PROTO_ALL_0404: u32 = 0x03FF;

/// Registry value name → bitmask bit, written by the installer as individual
/// DWORD flags alongside the combined `ProtocolsSupported` value.
pub const PROTOCOL_FLAGS: &[(&str, u32)] = &[
    ("J1850VPW", PROTO_J1850VPW),
    ("J1850PWM", PROTO_J1850PWM),
    ("ISO9141", PROTO_ISO9141),
    ("ISO14230", PROTO_ISO14230),
    ("CAN", PROTO_CAN),
    ("ISO15765", PROTO_ISO15765),
    ("SCI_A_ENGINE", PROTO_SCI_A_ENGINE),
    ("SCI_A_TRANS", PROTO_SCI_A_TRANS),
    ("SCI_B_ENGINE", PROTO_SCI_B_ENGINE),
    ("SCI_B_TRANS", PROTO_SCI_B_TRANS),
];

/// Every device known to this workspace, in stable order. Add a new device
/// here when adding a new device module.
pub const ALL: &[DeviceMeta] = &[
    loopback::META,
    nucleo_f446re::META,
    seeedstudio::META,
    ftdikline::META,
    tactrix::META,
];

/// Look up a device by its CLI slug (e.g. `"tactrix"`).
pub fn by_slug(slug: &str) -> Option<&'static DeviceMeta> {
    ALL.iter().find(|d| d.slug == slug)
}
