//! Build tool for opta-j2534-rs.
//!
//! Run via `cargo xtask <command> [options]`.
//!
//! # Commands
//!
//! ## build
//!
//! Compiles a J2534 DLL for a specific device and renames the output so the
//! device name is embedded in the filename.
//!
//! ```text
//! cargo xtask build --device <name> [--api <0404|0500>] [--release] [--target <triple>]
//! ```
//!
//! ## install
//!
//! Registers the DLL in the Windows registry so diagnostic software can find
//! it.  Must be run as Administrator.  Display name and registry key are
//! defined statically per device — no extra flags needed.
//!
//! ```text
//! cargo xtask install --device <name> [--api <0404|0500>] [--release] [--target <triple>]
//! ```
//!
//! ## regfile
//!
//! Generates a `.reg` file for the Windows registry entry that matches the
//! built DLL.  This is useful for CI or packaging without writing to the
//! local registry.
//!
//! ```text
//! cargo xtask regfile --device <name> [--api <0404|0500>] [--release] [--target <triple>]
//! ```
//!
//! ## uninstall
//!
//! Removes the registry entry created by `install`.
//!
//! ```text
//! cargo xtask uninstall --device <name> [--api <0404|0500>]
//! ```
//!
//! # Options
//!
//!   --device   Device feature name (required). E.g. `seeedstudio`, `opta`, `loopback`.
//!   --api      J2534 API version. `0404` (default) or `0500`.
//!   --release  Build in release mode (default: debug).
//!   --target   Rust target triple (default: i686-pc-windows-msvc).
//!
//! # Examples
//!
//! ```text
//! cargo xtask build     --device seeedstudio
//! cargo xtask build     --device opta --release
//! cargo xtask install   --device seeedstudio
//! cargo xtask install   --device seeedstudio --release
//! cargo xtask uninstall --device seeedstudio
//! ```

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let task = args.first().map(String::as_str).unwrap_or("help");

    match task {
        "build" => build(&args[1..]),
        "install" => install(&args[1..]),
        "regfile" => regfile(&args[1..]),
        "uninstall" => uninstall(&args[1..]),
        "help" | "--help" | "-h" => {
            print_help();
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("error: unknown task `{other}`. Try `cargo xtask help`.");
            ExitCode::FAILURE
        }
    }
}

// ── build task ────────────────────────────────────────────────────────────────

fn build(args: &[String]) -> ExitCode {
    let opts = match BuildOpts::parse(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    let pkg = format!("j2534-{}", opts.api);
    let feature = format!("device-{}", opts.device);
    let profile = if opts.release { "release" } else { "debug" };

    let mut cmd = cargo();
    cmd.args(["build", "-p", &pkg, "--features", &feature]);
    if opts.release {
        cmd.arg("--release");
    }
    if let Some(ref t) = opts.target {
        cmd.args(["--target", t]);
    }

    eprintln!("+ {cmd:?}");
    let status = cmd.status().expect("failed to spawn cargo");
    if !status.success() {
        return ExitCode::from(status.code().unwrap_or(1) as u8);
    }

    let (src, dst) = dll_paths(&opts.api, &opts.device, &opts.target, profile);

    if !src.exists() {
        eprintln!("error: expected output not found: {}", src.display());
        return ExitCode::FAILURE;
    }

    std::fs::copy(&src, &dst).unwrap_or_else(|e| panic!("copy failed: {e}"));
    eprintln!("output: {}", dst.display());

    let src_stem = format!("j2534_{}", opts.api.replace('-', "_"));
    let dst_stem = format!("{src_stem}_{}", opts.device);
    let profile_dir = dst.parent().unwrap();
    let src_pdb = profile_dir.join(format!("{src_stem}.pdb"));
    if src_pdb.exists() {
        let dst_pdb = profile_dir.join(format!("{dst_stem}.pdb"));
        std::fs::copy(&src_pdb, &dst_pdb).ok();
    }

    ExitCode::SUCCESS
}

fn default_install_dir(target: &Option<String>) -> PathBuf {
    const INSTALL_ROOT: &str = "opta-j2534-rs";

    let root = if let Some(t) = target {
        if t.contains("i686") {
            std::env::var_os("ProgramFiles(x86)")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(r"C:\Program Files (x86)"))
        } else {
            std::env::var_os("ProgramFiles")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"))
        }
    } else {
        std::env::var_os("ProgramFiles")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Program Files"))
    };

    let arch = target
        .as_deref()
        .map(|t| {
            if t.contains("i686") {
                "i686"
            } else if t.contains("x86_64") {
                "x86_64"
            } else if t.contains("aarch64") {
                "aarch64"
            } else {
                "unknown"
            }
        })
        .unwrap_or("unknown");

    root.join(INSTALL_ROOT).join(arch)
}

fn installed_dll_path(api: &str, device: &str, target: &Option<String>) -> PathBuf {
    let stem = format!("j2534_{}_{}", api.replace('-', "_"), device);
    default_install_dir(target).join(format!("{stem}.dll"))
}

// ── install task ──────────────────────────────────────────────────────────────

fn install(args: &[String]) -> ExitCode {
    #[cfg(windows)]
    if !is_elevated() {
        let mut full = vec!["install".to_owned()];
        full.extend_from_slice(args);
        return relaunch_elevated(&full);
    }

    let opts = match BuildOpts::parse(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    let meta = match device_meta(&opts.device) {
        Some(m) => m,
        None => {
            eprintln!(
                "error: unknown device `{}` — add it to device_meta()",
                opts.device
            );
            return ExitCode::FAILURE;
        }
    };

    let profile = if opts.release { "release" } else { "debug" };
    let (_, dll) = dll_paths(&opts.api, &opts.device, &opts.target, profile);

    if !dll.exists() {
        eprintln!(
            "error: DLL not found: {}\n       Run `cargo xtask build --device {}` first.",
            dll.display(),
            opts.device
        );
        return ExitCode::FAILURE;
    }

    let install_path = installed_dll_path(&opts.api, &opts.device, &opts.target);
    if let Some(parent) = install_path.parent() {
        if let Err(e) = std::fs::create_dir_all(parent) {
            eprintln!("error: failed to create install directory: {e}");
            return ExitCode::FAILURE;
        }
    }

    if let Err(e) = std::fs::copy(&dll, &install_path) {
        eprintln!("error: failed to copy DLL to install location: {e}");
        return ExitCode::FAILURE;
    }

    let dll_abs = std::fs::canonicalize(&install_path).unwrap_or(install_path);
    let dll_str = dll_abs.to_str().unwrap();
    // canonicalize on Windows prepends \\?\ — strip it for registry compatibility.
    let dll_str = dll_str.strip_prefix(r"\\?\").unwrap_or(dll_str);

    install_platform(
        &opts.api,
        meta.key,
        meta.vendor,
        meta.name,
        dll_str,
        meta.protocols,
    )
}

#[cfg(windows)]
fn is_elevated() -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut token = 0isize;
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elev = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut size = std::mem::size_of::<TOKEN_ELEVATION>() as u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elev as *mut _ as *mut _,
            size,
            &mut size,
        );
        CloseHandle(token);
        ok != 0 && elev.TokenIsElevated != 0
    }
}

/// Relaunch this binary with the given args under a UAC elevation prompt.
/// Waits for the elevated process to exit and forwards its exit code.
#[cfg(windows)]
fn relaunch_elevated(args: &[String]) -> ExitCode {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{SHELLEXECUTEINFOW, ShellExecuteExW};
    const SEE_MASK_NOCLOSEPROCESS: u32 = 0x0000_0040;
    const SEE_MASK_NOASYNC: u32 = 0x0000_0100;
    const INFINITE: u32 = 0xFFFF_FFFF;

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    let exe = match std::env::current_exe() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    let params: String = args
        .iter()
        .map(|a| {
            if a.contains(' ') {
                format!("\"{a}\"")
            } else {
                a.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ");

    let exe_w = wide(exe.to_str().unwrap_or_default());
    let params_w = wide(&params);
    let verb_w = wide("runas");

    let mut info: SHELLEXECUTEINFOW = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of_val(&info) as u32;
    info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC;
    info.lpVerb = verb_w.as_ptr();
    info.lpFile = exe_w.as_ptr();
    info.lpParameters = params_w.as_ptr();
    info.nShow = 1; // SW_SHOWNORMAL

    unsafe {
        if ShellExecuteExW(&mut info) == 0 {
            eprintln!("error: elevation request failed or was cancelled");
            return ExitCode::FAILURE;
        }
        WaitForSingleObject(info.hProcess, INFINITE);
        let mut code = 1u32;
        GetExitCodeProcess(info.hProcess, &mut code);
        CloseHandle(info.hProcess);
        ExitCode::from(code as u8)
    }
}

enum RegistryValue {
    String(String),
    Dword(u32),
}

fn registry_values(
    vendor: &str,
    name: &str,
    dll: &str,
    protocols: u32,
) -> Vec<(&'static str, RegistryValue)> {
    let mut values = Vec::new();
    values.push(("Vendor", RegistryValue::String(vendor.to_owned())));
    values.push(("Name", RegistryValue::String(name.to_owned())));
    values.push(("FunctionLibrary", RegistryValue::String(dll.to_owned())));
    values.push(("ProtocolsSupported", RegistryValue::Dword(protocols)));
    for (flag_name, bit) in PROTOCOL_FLAGS {
        let v = if protocols & *bit != 0 { 1 } else { 0 };
        values.push((*flag_name, RegistryValue::Dword(v)));
    }
    values
}

fn reg_file_contents(
    api: &str,
    key_name: &str,
    vendor: &str,
    name: &str,
    dll: &str,
    protocols: u32,
) -> String {
    let api_ver = format!("{}.{}", &api[..2], &api[2..]);
    let root_path = format!(
        r"HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\PassThruSupport.{api_ver}\{key_name}"
    );

    let mut out = String::new();
    out.push_str("Windows Registry Editor Version 5.00\r\n\r\n");
    out.push_str(&format!("[{root_path}]\r\n"));
    for (value_name, value) in registry_values(vendor, name, dll, protocols) {
        match value {
            RegistryValue::String(s) => {
                let escaped = s.replace('\\', r"\\").replace('"', "\\\"");
                out.push_str(&format!("\"{value_name}\"=\"{escaped}\"\r\n"));
            }
            RegistryValue::Dword(v) => {
                out.push_str(&format!("\"{value_name}\"=dword:{v:08x}\r\n"));
            }
        }
    }
    out
}

#[cfg(windows)]
fn install_platform(
    api: &str,
    key_name: &str,
    vendor: &str,
    name: &str,
    dll: &str,
    protocols: u32,
) -> ExitCode {
    use winreg::RegKey;
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY, KEY_WRITE};

    let api_ver = format!("{}.{}", &api[..2], &api[2..]); // "0404" → "04.04"
    let root_path = format!(r"SOFTWARE\PassThruSupport.{api_ver}\{key_name}");

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let (key, _) = match hklm.create_subkey_with_flags(&root_path, KEY_WRITE | KEY_WOW64_32KEY) {
        Ok(pair) => pair,
        Err(e) => {
            eprintln!("error: registry write failed: {e}");
            return ExitCode::FAILURE;
        }
    };

    let write = || -> Result<(), std::io::Error> {
        for (value_name, value) in registry_values(vendor, name, dll, protocols) {
            match value {
                RegistryValue::String(s) => key.set_value(value_name, &s)?,
                RegistryValue::Dword(v) => key.set_value(value_name, &v)?,
            }
        }
        Ok(())
    };

    if let Err(e) = write() {
        eprintln!("error: failed to set registry values: {e}");
        return ExitCode::FAILURE;
    }

    eprintln!("installed: HKLM\\SOFTWARE\\WOW6432Node\\PassThruSupport.{api_ver}\\{key_name}");
    eprintln!("      dll: {dll}");
    ExitCode::SUCCESS
}

fn regfile(args: &[String]) -> ExitCode {
    let opts = match BuildOpts::parse(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    let meta = match device_meta(&opts.device) {
        Some(m) => m,
        None => {
            eprintln!(
                "error: unknown device `{}` — add it to device_meta()",
                opts.device
            );
            return ExitCode::FAILURE;
        }
    };

    let profile = if opts.release { "release" } else { "debug" };
    let (_, dll) = dll_paths(&opts.api, &opts.device, &opts.target, profile);

    let install_path = installed_dll_path(&opts.api, &opts.device, &opts.target);
    let install_str = install_path.to_str().unwrap();
    let install_str = install_str.strip_prefix(r"\\?\").unwrap_or(install_str);

    let dst_stem = format!("j2534_{}_{}", opts.api.replace('-', "_"), opts.device);
    let reg_path = dll
        .parent()
        .expect("DLL parent directory must exist")
        .join(format!("{dst_stem}.reg"));
    if let Some(parent) = reg_path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    let contents = reg_file_contents(
        &opts.api,
        meta.key,
        meta.vendor,
        meta.name,
        install_str,
        meta.protocols,
    );

    std::fs::write(&reg_path, contents).unwrap_or_else(|e| panic!("write failed: {e}"));
    eprintln!("output: {}", reg_path.display());
    ExitCode::SUCCESS
}

#[cfg(not(windows))]
fn install_platform(
    _api: &str,
    _key: &str,
    _vendor: &str,
    _name: &str,
    _dll: &str,
    _proto: u32,
) -> ExitCode {
    eprintln!("error: install is only supported on Windows");
    ExitCode::FAILURE
}

// ── uninstall task ────────────────────────────────────────────────────────────

fn uninstall(args: &[String]) -> ExitCode {
    #[cfg(windows)]
    if !is_elevated() {
        let mut full = vec!["uninstall".to_owned()];
        full.extend_from_slice(args);
        return relaunch_elevated(&full);
    }

    let opts = match UninstallOpts::parse(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };

    let meta = match device_meta(&opts.device) {
        Some(m) => m,
        None => {
            eprintln!(
                "error: unknown device `{}` — add it to device_meta()",
                opts.device
            );
            return ExitCode::FAILURE;
        }
    };

    uninstall_platform(&opts.api, meta.key)
}

#[cfg(windows)]
fn uninstall_platform(api: &str, key_name: &str) -> ExitCode {
    use winreg::RegKey;
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_WOW64_32KEY, KEY_WRITE};

    let api_ver = format!("{}.{}", &api[..2], &api[2..]); // "0404" → "04.04"
    let parent_path = format!(r"SOFTWARE\PassThruSupport.{api_ver}");

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let parent = match hklm.open_subkey_with_flags(&parent_path, KEY_WRITE | KEY_WOW64_32KEY) {
        Ok(k) => k,
        Err(e) => {
            eprintln!("error: could not open registry key: {e}");
            eprintln!("       Try running xtask as Administrator.");
            return ExitCode::FAILURE;
        }
    };

    match parent.delete_subkey_all(key_name) {
        Ok(_) => {
            eprintln!(
                "removed: HKLM\\SOFTWARE\\WOW6432Node\\PassThruSupport.{api_ver}\\{key_name}"
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}  (key may not exist)");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(windows))]
fn uninstall_platform(_api: &str, _key: &str) -> ExitCode {
    eprintln!("error: uninstall is only supported on Windows");
    ExitCode::FAILURE
}

// ── device metadata ───────────────────────────────────────────────────────────

/// Static per-device metadata used for registry install.
struct DeviceMeta {
    /// Company / manufacturer name  → written as `"Vendor"` registry value.
    vendor: &'static str,
    /// Product name (no vendor prefix) → written as `"Name"` registry value.
    name: &'static str,
    /// Windows registry subkey — machine-friendly slug, no spaces.
    key: &'static str,
    /// `ProtocolsSupported` bitmask (SAE J2534-1:2004 §3.5).
    protocols: u32,
}

/// J2534 v04.04 `ProtocolsSupported` bitmask (SAE J2534-1:2004 §3.5, bit N-1 = protocol N).
const PROTO_J1850VPW: u32 = 1 << 0;
const PROTO_J1850PWM: u32 = 1 << 1;
const PROTO_ISO9141: u32 = 1 << 2;
const PROTO_ISO14230: u32 = 1 << 3;
const PROTO_CAN: u32 = 1 << 4;
const PROTO_ISO15765: u32 = 1 << 5; // unused until SW ISO-TP layer lands
const PROTO_SCI_A_ENGINE: u32 = 1 << 6;
const PROTO_SCI_A_TRANS: u32 = 1 << 7;
const PROTO_SCI_B_ENGINE: u32 = 1 << 8;
const PROTO_SCI_B_TRANS: u32 = 1 << 9;
const PROTO_ALL_0404: u32 = 0x03FF;

/// Registry value name → bitmask bit, written as individual DWORD flags.
const PROTOCOL_FLAGS: &[(&str, u32)] = &[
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

/// Return static metadata for a known device, or `None` for an unrecognised name.
///
/// **Add a new entry here when adding a new device.**
fn device_meta(name: &str) -> Option<DeviceMeta> {
    match name {
        "seeedstudio" => Some(DeviceMeta {
            vendor: "Seeed Studio",
            name: "USB-CAN Analyzer",
            key: "Seeed_USB-CAN_Analyzer",
            protocols: PROTO_CAN | PROTO_ISO15765,
        }),
        "opta" => Some(DeviceMeta {
            vendor: "Arduino",
            name: "OPTA J2534",
            key: "Arduino_OPTA_J2534",
            protocols: PROTO_CAN,
        }),
        "loopback" => Some(DeviceMeta {
            vendor: "opta-j2534-rs",
            name: "Loopback",
            key: "J2534_Loopback",
            protocols: PROTO_ALL_0404,
        }),
        "ftdi-kline" => Some(DeviceMeta {
            vendor: "FTDI",
            name: "K-Line Adapter",
            key: "FTDI_KLine_Adapter",
            protocols: PROTO_ISO9141 | PROTO_ISO14230,
        }),
        "tactrix" => Some(DeviceMeta {
            vendor: "Tactrix",
            name: "Openport 2.0",
            key: "Tactrix_Openport_2_0",
            protocols: PROTO_ISO9141 | PROTO_ISO14230 | PROTO_CAN | PROTO_ISO15765,
        }),
        _ => None,
    }
}

/// Return (generic_dll_path, device_named_dll_path) for the given build config.
fn dll_paths(
    api: &str,
    device: &str,
    target: &Option<String>,
    profile: &str,
) -> (PathBuf, PathBuf) {
    let target_dir = workspace_root().join("target");
    let profile_dir = match target {
        Some(t) => target_dir.join(t).join(profile),
        None => target_dir.join(profile),
    };
    let pkg_stem = format!("j2534_{}", api.replace('-', "_"));
    let src = dll_path(&profile_dir, &pkg_stem);
    let dst = dll_path(&profile_dir, &format!("{pkg_stem}_{device}"));
    (src, dst)
}

struct BuildOpts {
    device: String,
    api: String,
    release: bool,
    target: Option<String>,
}

impl BuildOpts {
    fn parse(args: &[String]) -> Result<Self, String> {
        let mut device = None::<String>;
        let mut api = String::from("0404");
        let mut release = false;
        let mut target = Some(String::from("i686-pc-windows-msvc"));

        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--device" => {
                    i += 1;
                    device = Some(next(args, i, "--device")?);
                }
                "--api" => {
                    i += 1;
                    api = next(args, i, "--api")?;
                }
                "--target" => {
                    i += 1;
                    target = Some(next(args, i, "--target")?);
                }
                "--release" => {
                    release = true;
                }
                other => return Err(format!("unknown option `{other}`")),
            }
            i += 1;
        }

        let device = device.ok_or("--device is required")?;
        validate_api(&api)?;
        Ok(Self {
            device,
            api,
            release,
            target,
        })
    }
}

struct UninstallOpts {
    device: String,
    api: String,
}

impl UninstallOpts {
    fn parse(args: &[String]) -> Result<Self, String> {
        let mut device = None::<String>;
        let mut api = String::from("0404");

        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--device" => {
                    i += 1;
                    device = Some(next(args, i, "--device")?);
                }
                "--api" => {
                    i += 1;
                    api = next(args, i, "--api")?;
                }
                other => return Err(format!("unknown option `{other}`")),
            }
            i += 1;
        }

        let device = device.ok_or("--device is required")?;
        validate_api(&api)?;
        Ok(Self { device, api })
    }
}

fn validate_api(api: &str) -> Result<(), String> {
    if api != "0404" && api != "0500" {
        return Err(format!("--api must be `0404` or `0500`, got `{api}`"));
    }
    Ok(())
}

fn next(args: &[String], i: usize, flag: &str) -> Result<String, String> {
    args.get(i)
        .cloned()
        .ok_or_else(|| format!("{flag} requires a value"))
}

fn dll_path(dir: &Path, stem: &str) -> PathBuf {
    let ext = if cfg!(target_os = "windows") {
        "dll"
    } else if cfg!(target_os = "macos") {
        "dylib"
    } else {
        "so"
    };
    dir.join(format!("{stem}.{ext}"))
}

fn cargo() -> Command {
    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut cmd = Command::new(cargo);
    cmd.current_dir(workspace_root());
    cmd
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask must be inside the workspace")
        .to_path_buf()
}

fn print_help() {
    println!("opta-j2534-rs build tool");
    println!();
    println!("USAGE:");
    println!("    cargo xtask <command> [OPTIONS]");
    println!();
    println!("COMMANDS:");
    println!("    build      Compile the DLL and embed the device name in the filename");
    println!("    install    Register the DLL in the Windows registry (requires Admin)");
    println!("    regfile    Generate a .reg file for Windows registry installation");
    println!("    uninstall  Remove the registry entry (requires Admin)");
    println!("    help       Show this message");
    println!();
    println!("OPTIONS:");
    println!(
        "    --device <name>     Device to target (seeedstudio | opta | loopback | ftdi-kline)"
    );
    println!("    --api <ver>         J2534 API version: 0404 (default) or 0500");
    println!("    --release           Build/install in release mode");
    println!("    --target <triple>   Rust target triple (default: i686-pc-windows-msvc)");
    println!();
    println!("    Display name and registry key are defined per-device in device_meta().");
    println!("    No extra flags are needed for install/uninstall.");
    println!();
    println!("EXAMPLES:");
    println!("    cargo xtask build     --device seeedstudio");
    println!("    cargo xtask build     --device opta --release");
    println!("    cargo xtask install   --device seeedstudio");
    println!("    cargo xtask install   --device seeedstudio --release");
    println!("    cargo xtask uninstall --device seeedstudio");
}
