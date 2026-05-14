# opta-j2534-rs

A Rust implementation of the SAE J2534 Pass-Thru DLL interface, targeting custom and reverse-engineered automotive diagnostic hardware.

## What is J2534?

SAE J2534 is a standard that defines a Windows DLL interface used by OEM and aftermarket diagnostic software to talk to vehicle ECUs.  The software calls into the DLL using a standardized API, and the DLL translates those calls to whatever hardware is physically connected.  This lets a single scan tool work with many different pass-thru devices just by swapping the DLL registered in the Windows registry.

Two versions of the spec are in common use:

| Version | Functions | Key differences |
|---------|-----------|-----------------|
| 04.04 (Dec 2004) | 14 | Inline message buffer, `PassThruWriteMsgs`, `PinNumber` for voltage |
| 05.00 (Jan 2022) | 20 | Pointer-based message buffer, `MsgHandle`, `RESOURCE_STRUCT`, logical channels |

## Design

The project is a Cargo workspace with three crates:

```
opta-j2534-rs/
  j2534-core/     shared abstraction layer (Device trait, transports, device impls)
  j2534-0404/     v04.04 DLL shim  →  delegates to j2534-core
  j2534-0500/     v05.00 DLL shim  →  delegates to j2534-core
```

### Layers

```
┌──────────────────────────────────────┐
│   j2534-0404.dll / j2534-0500.dll    │  C ABI exported by the OS DLL loader
│   (extern "system" fn PassThru*)     │
└──────────────┬───────────────────────┘
               │ delegates to
┌──────────────▼───────────────────────┐
│   Device trait  (j2534-core)         │  version-agnostic Rust API
│   open / connect / read_msgs / …     │
└──────────────┬───────────────────────┘
               │ implemented by
┌──────────────▼───────────────────────┐
│   Device implementations             │  one per target device
│   devices/opta.rs                    │  → USB bulk transport
│   devices/loopback.rs                │  → in-process echo (no hardware)
└──────────────┬───────────────────────┘
               │ uses (where applicable)
┌──────────────▼───────────────────────┐
│   Transport trait  (j2534-core)      │  raw byte I/O: write_all / read / flush
│   backends/usb_bulk.rs               │  USB bulk via rusb
│   backends/serial.rs                 │  UART / virtual COM via serialport
│   backends/tcp.rs                    │  TCP via std::net::TcpStream
└──────────────────────────────────────┘
```

### Device vs transport

The key design choice is that the **device feature flag selects the target hardware**, not the transport mechanism.  The transport is an implementation detail chosen by the device.

For example, `--features device-opta` compiles in the OPTA device implementation, which internally uses USB bulk transfers.  A hypothetical `--features device-elm327` would compile in an ELM327 implementation that uses a serial transport.  Callers never choose the transport directly.

This makes it straightforward to add support for new hardware: create a new file under `devices/`, implement the `Device` trait, wire up whichever transport(s) that hardware uses, and add a feature flag.

### The `Device` trait

`Device` is the single interface that all hardware implementations must satisfy.  It covers the full J2534 v05.00 surface; v04.04-only devices return `DeviceError::NotSupported` for the six v05.00-only methods, which have default implementations in the trait.

### API shim crates

`j2534-0404` and `j2534-0500` are thin `cdylib` crates.  They export the C ABI functions required by each version of the spec, convert between the C structs and the Rust types in `j2534-core`, and delegate all logic to a `Device` implementation held in a global `OnceLock<Mutex<Box<dyn Device>>>`.

Both shims are kept intentionally thin.  All protocol logic lives in `j2534-core`.

## Building

### Prerequisites

- Rust toolchain via [rustup](https://rustup.rs)
- For `device-opta` (USB bulk): a working `libusb` installation or the bundled vendored build via `rusb`
- For 32-bit spec-compliant builds: `rustup target add i686-pc-windows-msvc`

### Development build (current machine architecture)

```powershell
# Default build — no device selected, DLL returns stub error codes
cargo build --workspace

# Build for a specific device
cargo build -p j2534-0404 --features device-opta
cargo build -p j2534-0404 --features device-loopback
```

Output: `target\debug\j2534_0404.dll`

### Release build

```powershell
cargo build --release -p j2534-0404 --features device-opta
```

Output: `target\release\j2534_0404.dll`

### Spec-compliant 32-bit build

The J2534 spec requires a 32-bit DLL on Windows so that stdcall (`WINAPI`) calling conventions are correct.  The `extern "system"` annotation in Rust maps to stdcall on 32-bit and cdecl on 64-bit automatically.

```powershell
cargo build --release -p j2534-0404 --target i686-pc-windows-msvc --features device-opta
```

Output: `target\i686-pc-windows-msvc\release\j2534_0404.dll`

> **Note:** On 32-bit Windows the linker decorates stdcall exports as `_PassThruOpen@8` rather than `PassThruOpen`.  A `.def` file is needed to strip the decoration so the DLL loader finds the plain names.  This is handled via a `build.rs` + linker argument (not yet wired up).

### Loopback build for CI / testing

```powershell
cargo build -p j2534-0404 --features device-loopback
cargo build -p j2534-0500 --features device-loopback
```

The loopback device requires no hardware and no elevated privileges.  Messages written to a channel are immediately available to read back, making it useful for integration tests that exercise J2534 code paths end-to-end.

## Adding a new device

1. Create `j2534-core/src/devices/my_device.rs` and implement the `Device` trait.
2. Choose a transport:
   - USB bulk → use `backends::usb_bulk::UsbBulkTransport`
   - Serial / CDC → use `backends::serial::SerialTransport`
   - Network → use `backends::tcp::TcpTransport`
   - No hardware → implement `Device` directly (like loopback)
3. Add a feature flag in `j2534-core/Cargo.toml`:
   ```toml
   device-my-device = ["dep:rusb", "_transport-usb"]   # if it needs USB
   ```
4. Add the module to `j2534-core/src/devices/mod.rs`:
   ```rust
   #[cfg(feature = "device-my-device")]
   pub mod my_device;
   ```
5. Forward the feature in `j2534-0404/Cargo.toml` and `j2534-0500/Cargo.toml`:
   ```toml
   device-my-device = ["j2534-core/device-my-device"]
   ```

## Windows registry

To register the DLL so diagnostic software can find it, add the following registry keys.

**v04.04:**
```
HKLM\Software\PassThruSupport.04.04\<YourDeviceName>
  Name    = REG_SZ  "OPTA J2534"
  FunctionLibrary = REG_SZ  "C:\path\to\j2534_0404.dll"
  ProtocolsSupported = REG_DWORD  <bitmask of supported protocols>
```

**v05.00:**
```
HKLM\Software\PassThruSupport.05.00\<YourDeviceName>
  ...same structure...
```

On 64-bit Windows, 32-bit software reads from `HKLM\Software\WOW6432Node\PassThruSupport.*` automatically via registry redirection.

## Project status

| Component | Status |
|-----------|--------|
| v04.04 API shim | Skeleton — exports all 14 functions |
| v05.00 API shim | Skeleton — exports all 20 functions |
| `Device` trait | Complete |
| `Transport` trait | Complete |
| Loopback device | Functional |
| OPTA USB bulk device | `open()` connects; all channel ops are stubs pending framing protocol |
| TCP transport | Complete |
| Serial transport | Complete |
| USB bulk transport | Complete |
| Shim → Device wiring | Not yet implemented |
| 32-bit DEF file | Not yet implemented |
