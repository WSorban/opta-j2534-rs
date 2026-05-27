# Linux J2534 Passthru Device Discovery Standard

**Version:** 1.0.0  
**Status:** Specification  

---

## 1. Purpose

This document defines a standard for J2534 device discovery on Linux systems, replacing Windows Registry-based discovery with a filesystem-based approach using TOML configuration files.

---

## 2. Required Fields

| Field       | Type             | Description                |
| ----------- | ---------------- | -------------------------- |
| `name`      | String           | Human-readable device name |
| `vendor`    | String           | Vendor name                |
| `library`   | String           | Shared library filename    |
| `protocols` | Array of strings | Supported J2534 protocols  |

---

## 3. Protocol Strings

| Registry Value                                                               | TOML String    |
| ---------------------------------------------------------------------------- | -------------- |
| `CAN`                                                                        | `"CAN"`        |
| `ISO9141`                                                                    | `"ISO9141"`    |
| `ISO14230`                                                                   | `"ISO14230"`   |
| `ISO15765`                                                                   | `"ISO15765"`   |
| `J1850PWM`                                                                   | `"J1850PWM"`   |
| `J1850VPW`                                                                   | `"J1850VPW"`   |
| `SCI_A_ENGINE` / `SCI_A_TRANS` / `SCI_B_ENGINE` / `SCI_B_TRANS` / `J2610_PS` | `"SCI"`        |
| `SW_CAN_PS`                                                                  | `"SWCAN"`      |
| `FD_CAN_PS` / `FD_ISO15765_PS`                                               | `"CANFD"`      |
| `GM_UART_PS`                                                                 | `"GM_UART"`    |
| `HONDA_DIAG_PS`                                                              | `"HONDA_DIAG"` |
| `ETHERNET_NDIS`                                                              | `"ETHERNET"`   |

---

## 4. Optional Fields

| Field                | Type   | Description                   |
| -------------------- | ------ | ----------------------------- |
| `config_application` | String | Path to configuration utility |

---

## 5. File Locations

### 5.1 Configuration Files

Configuration files SHALL be placed at:
`/usr/share/passthru/{api_version}/devices/*.toml`

Where `{api_version}` is the J2534 API version (e.g., `04.04`), and `*` represents any valid filename.

### 5.2 Shared Libraries

Applications SHALL search for libraries in the following order:

1. `/usr/lib/passthru/{api_version}/`
2. `/usr/local/lib/passthru/{api_version}/`
3. `$PASSTHRU_LIBRARY_PATH` (if set)

The `library` field contains only the filename. Applications SHALL prepend search paths to locate the library.

---

## 6. Discovery Process

Applications SHALL:

1. Determine the target J2534 API version (e.g., `04.04`)
2. Enumerate all `.toml` files from `/usr/share/passthru/{api_version}/devices/`
3. Parse each file for required and optional fields
4. Present available devices to user by `vendor` and `name`
5. Load the corresponding library when device is selected

---

## 7. Rules

- One TOML file per device library
- Missing any required field SHALL cause the file to be ignored
- TOML filename SHOULD match the library basename (e.g., `tactrix.toml` for `op20pt32.so`)
- Library filename in TOML SHOULD use `.so` extension on Linux (migrate from `.dll` when porting)
- Unknown protocol strings SHALL be ignored with a warning

---

## 8. Release packaging and install assets

This specification is intended to support release artifacts containing:

- the Linux shared library, named to include the J2534 API and device; e.g. `opta_j2534_0404_tactrix.so`
- a TOML discovery manifest, alongside the shared library, with matching basename; e.g. `opta_j2534_0404_tactrix.toml`
- an install helper script for installing the library and manifest into the expected filesystem locations; e.g. `install-opta-j2534-0404-tactrix.sh`

The CI workflow should build the Linux cdylib, then generate packaging assets from that shared library. The install helper must place files into the spec-defined locations:

- shared libraries: `/usr/lib/passthru/{api_version}/`
- manifest files: `/usr/share/passthru/{api_version}/devices/`

The generated install helper should:

1. require root privileges
2. copy the `.so` into `/usr/lib/passthru/{api_version}/`
3. copy the TOML manifest into `/usr/share/passthru/{api_version}/devices/`
4. document that applications may also rely on `PASSTHRU_LIBRARY_PATH`

### Example workflow command

A build plus packaging flow should resemble:

```bash
cargo xtask build --device tactrix --api 0404 --release --target x86_64-unknown-linux-gnu
cargo xtask linux-package --device tactrix --api 0404 --release --target x86_64-unknown-linux-gnu --output artifact
```

The resulting artifact folder should include:

- `opta_j2534_0404_tactrix.so`
- `opta_j2534_0404_tactrix.toml`
- `install-opta-j2534-0404-tactrix.sh`

---

## 9. Examples

### Example 1: Tactrix OpenPort 2.0

```toml
name = "OpenPort 2.0 J2534 ISO/CAN/VPW/PWM"
vendor = "Tactrix Inc."
library = "op20pt32.so"
config_application = ""

protocols = [
    "CAN",
    "ISO9141",
    "ISO14230",
    "ISO15765"
]