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
//! ## sign
//!
//! Signs the built DLL via the internal signing service.  For `--device tactrix`
//! also runs `inf2cat` to generate `driver/opta_j2534_0404.cat` and signs that too.
//!
//! ```text
//! cargo xtask sign --device <name> [--api <0404|0500>] [--release] [--target <triple>]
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
//! ## linux-package
//!
//! Generates Linux J2534 release assets from an already-built shared library:
//! the `.so` artifact, a TOML discovery manifest, and a shell install helper.
//!
//! ```text
//! cargo xtask linux-package --device <name> [--api <0404|0500>] [--release] [--target <triple>] [--output <dir>]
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
//!   --device   Device feature name (required). E.g. `seeedstudio`, `nucleo-f446re`, `loopback`.
//!   --api      J2534 API version. `0404` (default) or `0500`.
//!   --release  Build in release mode (default: debug).
//!   --target   Rust target triple (default: i686-pc-windows-msvc).
//!   --msi-timestamp  Append `YYYYMMDD` to MSI filenames (`msi` command).
//!
//! # Examples
//!
//! ```text
//! cargo xtask build     --device seeedstudio
//! cargo xtask build     --device nucleo-f446re --release
//! cargo xtask install   --device seeedstudio
//! cargo xtask install   --device seeedstudio --release
//! cargo xtask uninstall --device seeedstudio
//! ```

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

use j2534_core::devices::{DeviceMeta, PROTOCOL_FLAGS, by_slug as device_meta};
use serde::Serialize;
use tinytemplate::{TinyTemplate, format_unescaped};

/// Publisher/brand written as the J2534 `Vendor` registry value for signed
/// Windows assets (xtask install, regfile, and the MSI). This is the company
/// that signs and ships the drivers, independent of the hardware manufacturer
/// recorded in `DeviceMeta::vendor` (which is still used for Linux packaging).
const PUBLISHER: &str = "MCU Innovations, Inc.";
const DRIVER_VERSION: &str = "1.0.0.5";
const WXS_UPGRADE_CODE: &str = "{F3A7D8B2-4E91-4C2D-A835-9B6E1F0C7D43}";
const WXS_DLL_GUID: &str = "{2B4F8A1C-7E3D-4891-B25A-6C9F0E3D7B42}";
const WXS_DRIVER_GUID: &str = "{8D1C3F7A-2B4E-4A91-95D3-1F6B8E2C4A7D}";
const WXS_REG_GUID: &str = "{C4F2A8D1-3B7E-4C91-A5B2-8D9F1E3C6A7B}";
const INF_CLASS_GUID: &str = "88BAE032-5A81-49f0-BC3D-A4FF138216D6";
const INF_DEVICE_INTERFACE_GUID: &str = "C2E6EBE6-2FC5-4781-A4E5-B993B37CB069";

// ── templates ─────────────────────────────────────────────────────────────────
//
// The text/config files emitted by xtask live as real template files under
// `xtask/templates/` and are rendered with TinyTemplate. Literal `{` characters
// inside the templates are escaped as `\{`.

const TACTRIX_INF_TEMPLATE: &str = include_str!("../templates/tactrix.inf");
const TACTRIX_CDF_TEMPLATE: &str = include_str!("../templates/tactrix.cdf");
const DRIVER_WXS_TEMPLATE: &str = include_str!("../templates/driver.wxs");
const REGISTRY_REG_TEMPLATE: &str = include_str!("../templates/registry.reg");
const LINUX_TOML_TEMPLATE: &str = include_str!("../templates/linux_device.toml");
const LINUX_INSTALL_SH_TEMPLATE: &str = include_str!("../templates/linux_install.sh");

/// Render a template with the given context. Values are inserted verbatim
/// (the default HTML-escaping formatter is disabled — none of these outputs
/// are HTML).
fn render<C: Serialize>(name: &str, template: &str, ctx: &C) -> String {
    let mut tt = TinyTemplate::new();
    tt.set_default_formatter(&format_unescaped);
    tt.add_template(name, template)
        .unwrap_or_else(|e| panic!("failed to parse template `{name}`: {e}"));
    tt.render(name, ctx)
        .unwrap_or_else(|e| panic!("failed to render template `{name}`: {e}"))
}

/// Normalize all line endings to CRLF (for files that require it: INF, CDF, REG).
fn to_crlf(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\n', "\r\n")
}

/// Normalize all line endings to LF (for WXS, TOML and shell scripts).
fn to_lf(s: &str) -> String {
    s.replace("\r\n", "\n")
}

#[derive(Serialize)]
struct CdfContext {
    result_dir: String,
    inf_path: String,
}

#[derive(Serialize)]
struct InfContext {
    provider: String,
    driver_ver_date: String,
    driver_version: String,
    class_guid: String,
    device_interface_guid: String,
}

#[derive(Serialize)]
struct WxsContext {
    package_name: String,
    version: String,
    upgrade_code: String,
    dll_guid: String,
    driver_guid: String,
    reg_guid: String,
    publisher: String,
    install_folder: String,
    reg_key: String,
    dll_src: String,
    inf_src: String,
    cat_src: String,
    dll_name: String,
    reg_values: Vec<WxsRegValue>,
}

#[derive(Serialize)]
struct WxsRegValue {
    name: String,
    /// WiX registry value type: `"string"` or `"integer"`.
    wtype: String,
    /// XML-escaped value (decimal for integers).
    value: String,
    /// Exactly one value per component carries the registry key path.
    keypath: bool,
}

#[derive(Serialize)]
struct RegEntry {
    name: String,
    rhs: String,
}

#[derive(Serialize)]
struct RegContext {
    root_path: String,
    entries: Vec<RegEntry>,
}

#[derive(Serialize)]
struct LinuxTomlContext {
    name: String,
    vendor: String,
    library: String,
    config_application: String,
    protocols: Vec<String>,
}

#[derive(Serialize)]
struct LinuxInstallContext {
    lib_name: String,
    toml_name: String,
    api_dir: String,
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let task = args.first().map(String::as_str).unwrap_or("help");

    match task {
        "build" => build(&args[1..]),
        "sign" => sign(&args[1..]),
        "msi" => msi(&args[1..]),
        "install" => install(&args[1..]),
        "regfile" => regfile(&args[1..]),
        "linux-package" => linux_package(&args[1..]),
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

    let src_stem = format!("opta_j2534_{}", opts.api.replace('-', "_"));
    let dst_stem = format!("{src_stem}_{}", opts.device);
    let profile_dir = dst.parent().unwrap();
    let src_pdb = profile_dir.join(format!("{src_stem}.pdb"));
    if src_pdb.exists() {
        let dst_pdb = profile_dir.join(format!("{dst_stem}.pdb"));
        std::fs::copy(&src_pdb, &dst_pdb).ok();
    }

    #[cfg(windows)]
    if opts.device == "tactrix" && is_windows_target(&opts.target) {
        let profile_dir = dst.parent().unwrap().to_path_buf();
        if let Some(code) = generate_tactrix_cat(&profile_dir) {
            return code;
        }
    }

    ExitCode::SUCCESS
}

/// Capitalize a device slug into its install-folder name (e.g. `tactrix` →
/// `Tactrix`). Both the native `install` path and the MSI's `INSTALLFOLDER`
/// use this so they resolve to the same on-disk location.
fn device_dir_name(slug: &str) -> String {
    let mut chars = slug.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn default_install_dir(target: &Option<String>, dir_name: &str) -> PathBuf {
    const INSTALL_ROOT: &str = "OPTA";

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

    root.join(INSTALL_ROOT).join(dir_name)
}

fn installed_dll_path(api: &str, device: &str, target: &Option<String>) -> PathBuf {
    let stem = format!("opta_j2534_{}_{}", api.replace('-', "_"), device);
    default_install_dir(target, &device_dir_name(device))
        .join(format!("{stem}.{}", dll_extension_for_target(target)))
}

// ── sign task ─────────────────────────────────────────────────────────────────

/// Signing-service credentials. Read from the `OPTA_SIGN_URL` / `OPTA_SIGN_USER`
/// environment variables, falling back to a git-ignored `xtask/sign.env` file
/// (see `sign.env.example`). Keeping these out of source avoids committing the
/// internal endpoint and credentials.
fn sign_config() -> Result<(String, String), ()> {
    let url = sign_var("OPTA_SIGN_URL");
    let user = sign_var("OPTA_SIGN_USER");
    match (url, user) {
        (Some(url), Some(user)) => Ok((url, user)),
        _ => {
            eprintln!(
                "error: signing credentials not configured.\n       \
                 Set OPTA_SIGN_URL and OPTA_SIGN_USER, or copy \
                 xtask/sign.env.example to xtask/sign.env and fill it in."
            );
            Err(())
        }
    }
}

/// Look up a signing variable: environment first, then `xtask/sign.env`.
fn sign_var(key: &str) -> Option<String> {
    if let Ok(v) = env::var(key) {
        if !v.is_empty() {
            return Some(v);
        }
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("sign.env");
    let contents = std::fs::read_to_string(path).ok()?;
    for line in contents.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            if k.trim() == key {
                let v = v.trim().trim_matches('"').to_owned();
                if !v.is_empty() {
                    return Some(v);
                }
            }
        }
    }
    None
}

fn sign(args: &[String]) -> ExitCode {
    let opts = match BuildOpts::parse(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("error: {e}");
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

    if sign_file(&dll).is_err() {
        return ExitCode::FAILURE;
    }

    if opts.device == "tactrix" {
        let profile_dir = dll.parent().unwrap().to_path_buf();
        if let Some(code) = sign_tactrix_driver(&profile_dir) {
            return code;
        }
    }

    ExitCode::SUCCESS
}

fn generate_tactrix_cat(out_dir: &Path) -> Option<ExitCode> {
    let inf_path = out_dir.join("opta_j2534_0404.inf");
    let cdf_path = out_dir.join("opta_j2534_0404.cdf");
    let cat_path = out_dir.join("opta_j2534_0404.cat");

    let inf = to_crlf(&render(
        "tactrix_inf",
        TACTRIX_INF_TEMPLATE,
        &InfContext {
            provider: PUBLISHER.to_owned(),
            driver_ver_date: driver_ver_date(),
            driver_version: DRIVER_VERSION.to_owned(),
            class_guid: INF_CLASS_GUID.to_owned(),
            device_interface_guid: INF_DEVICE_INTERFACE_GUID.to_owned(),
        },
    ));
    std::fs::write(&inf_path, inf).unwrap_or_else(|e| panic!("failed to write INF: {e}"));
    eprintln!("output: {}", inf_path.display());

    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        _ => "x86",
    };
    let makecat = PathBuf::from(format!(
        r"C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\{arch}\makecat.exe"
    ));
    if !makecat.exists() {
        eprintln!("error: makecat.exe not found at {}", makecat.display());
        return Some(ExitCode::FAILURE);
    }

    let cdf = to_crlf(&render(
        "tactrix_cdf",
        TACTRIX_CDF_TEMPLATE,
        &CdfContext {
            result_dir: out_dir.display().to_string(),
            inf_path: inf_path.display().to_string(),
        },
    ));
    std::fs::write(&cdf_path, cdf).unwrap_or_else(|e| panic!("failed to write .cdf: {e}"));

    eprintln!("generating: {}", cat_path.display());
    let status = Command::new(&makecat)
        .arg(&cdf_path)
        .status()
        .expect("failed to spawn makecat.exe");

    let _ = std::fs::remove_file(&cdf_path);

    if !status.success() {
        eprintln!("error: makecat failed");
        return Some(ExitCode::FAILURE);
    }
    if !cat_path.exists() {
        eprintln!("error: makecat succeeded but .cat was not created");
        return Some(ExitCode::FAILURE);
    }

    None
}

fn sign_tactrix_driver(out_dir: &Path) -> Option<ExitCode> {
    let cat_path = out_dir.join("opta_j2534_0404.cat");
    if !cat_path.exists() {
        eprintln!(
            "error: {} not found — run `cargo xtask build --device tactrix` first",
            cat_path.display()
        );
        return Some(ExitCode::FAILURE);
    }
    if sign_file(&cat_path).is_err() {
        return Some(ExitCode::FAILURE);
    }
    None
}

fn sign_file(path: &Path) -> Result<(), ()> {
    let (sign_url, sign_user) = sign_config()?;
    let tmp = PathBuf::from(format!("{}.tmp", path.display()));

    eprintln!("signing: {}", path.display());
    let status = Command::new("curl.exe")
        .args(["-k", "-sSL"])
        .arg("-F")
        .arg(format!("file=@{}", path.display()))
        .arg("-u")
        .arg(&sign_user)
        .arg(&sign_url)
        .arg("-o")
        .arg(&tmp)
        .status()
        .expect("failed to spawn curl.exe");

    if !status.success() || !tmp.exists() {
        eprintln!("error: signing service failed for: {}", path.display());
        return Err(());
    }

    std::fs::rename(&tmp, path).unwrap_or_else(|e| panic!("rename failed: {e}"));
    eprintln!("signed:   {}", path.display());
    Ok(())
}

// ── msi task ──────────────────────────────────────────────────────────────────

fn msi(args: &[String]) -> ExitCode {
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
    let profile_dir = dll.parent().unwrap().to_path_buf();
    let inf_path = profile_dir.join("opta_j2534_0404.inf");
    let cat_path = profile_dir.join("opta_j2534_0404.cat");
    let wxs_path = profile_dir.join("opta_j2534_0404.wxs");
    let mut msi_stem = format!("opta_j2534_{}_{}", opts.api.replace('-', "_"), opts.device);
    if opts.msi_timestamp {
        msi_stem.push('_');
        msi_stem.push_str(&build_timestamp());
    }
    let msi_path = profile_dir.join(format!("{msi_stem}.msi"));

    for p in [&dll, &inf_path, &cat_path] {
        if !p.exists() {
            eprintln!(
                "error: {} not found — run `cargo xtask build` and `cargo xtask sign` first",
                p.display()
            );
            return ExitCode::FAILURE;
        }
    }

    let arch = match opts.target.as_deref() {
        Some(t) if t.contains("x86_64") => "x64",
        Some(t) if t.contains("aarch64") => "arm64",
        _ => "x86",
    };

    let dll_name = dll.file_name().unwrap().to_string_lossy();
    let wxs = generate_wxs(meta, &opts.api, &dll, &inf_path, &cat_path, &dll_name);
    std::fs::write(&wxs_path, &wxs).unwrap_or_else(|e| panic!("failed to write WXS: {e}"));
    eprintln!("generated: {}", wxs_path.display());

    // Ensure the Util extension is available (idempotent).
    let _ = Command::new("wix")
        .args(["extension", "add", "WixToolset.Util.wixext", "--global"])
        .status();

    eprintln!("building MSI...");
    let status = Command::new("wix")
        .arg("build")
        .arg(&wxs_path)
        .args(["-arch", arch])
        .args(["-ext", "WixToolset.Util.wixext"])
        .arg("-o")
        .arg(&msi_path)
        .status()
        .expect("failed to spawn wix");

    if !status.success() {
        eprintln!("error: wix build failed");
        return ExitCode::FAILURE;
    }

    if sign_file(&msi_path).is_err() {
        eprintln!("error: failed to sign MSI");
        return ExitCode::FAILURE;
    }

    eprintln!("output: {}", msi_path.display());
    ExitCode::SUCCESS
}

/// Escape a string for use inside a double-quoted XML attribute value.
fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn generate_wxs(
    meta: &DeviceMeta,
    api: &str,
    dll: &Path,
    inf: &Path,
    cat: &Path,
    dll_name: &str,
) -> String {
    let api_ver = format!("{}.{}", &api[..2], &api[2..]);
    let reg_key = format!(r"SOFTWARE\PassThruSupport.{api_ver}\{}", meta.key);
    // The installed library resolves to `[INSTALLFOLDER]<dll>` at install time,
    // matching the absolute path the native install writes.
    let func_lib = format!("[INSTALLFOLDER]{dll_name}");

    let reg_values = registry_values(meta.name, &func_lib, meta.protocols)
        .into_iter()
        .enumerate()
        .map(|(i, (name, value))| {
            let (wtype, value) = match value {
                RegistryValue::String(s) => ("string", xml_escape(&s)),
                RegistryValue::Dword(v) => ("integer", v.to_string()),
            };
            WxsRegValue {
                name: name.to_owned(),
                wtype: wtype.to_owned(),
                value,
                keypath: i == 0,
            }
        })
        .collect();

    let package_name = format!("{} J2534 Driver", meta.name);
    to_lf(&render(
        "driver_wxs",
        DRIVER_WXS_TEMPLATE,
        &WxsContext {
            package_name,
            version: DRIVER_VERSION.to_owned(),
            upgrade_code: WXS_UPGRADE_CODE.to_owned(),
            dll_guid: WXS_DLL_GUID.to_owned(),
            driver_guid: WXS_DRIVER_GUID.to_owned(),
            reg_guid: WXS_REG_GUID.to_owned(),
            publisher: PUBLISHER.to_owned(),
            install_folder: device_dir_name(meta.slug),
            reg_key,
            dll_src: dll.display().to_string(),
            inf_src: inf.display().to_string(),
            cat_src: cat.display().to_string(),
            dll_name: dll_name.to_string(),
            reg_values,
        },
    ))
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

    let dll_str = if cfg!(windows) {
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
        dll_str.strip_prefix(r"\\?\").unwrap_or(dll_str).to_owned()
    } else {
        dll.to_str().unwrap().to_owned()
    };

    let result = install_platform(
        &opts.api,
        meta.key,
        meta.vendor,
        meta.name,
        &dll_str,
        meta.protocols,
    );
    if result != ExitCode::SUCCESS {
        return result;
    }

    #[cfg(windows)]
    if opts.device == "tactrix" {
        let inf = workspace_root().join("driver").join("opta_j2534_0404.inf");
        if !inf.exists() {
            eprintln!("warning: driver\\opta_j2534_0404.inf not found — skipping pnputil");
        } else {
            eprintln!("installing WinUSB driver via pnputil...");
            let status = Command::new("pnputil")
                .args(["/add-driver"])
                .arg(&inf)
                .arg("/install")
                .status()
                .expect("failed to spawn pnputil");
            if !status.success() {
                eprintln!(
                    "error: pnputil failed — run `cargo xtask sign --device tactrix` first if the .cat is missing or unsigned"
                );
                return ExitCode::FAILURE;
            }
        }
    }

    result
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

/// The registry value set written for a device, shared by the native Windows
/// install, the `.reg` file, and the MSI so all three stay byte-identical. The
/// `Vendor` value is the signing `PUBLISHER`, not `DeviceMeta::vendor`.
fn registry_values(name: &str, dll: &str, protocols: u32) -> Vec<(&'static str, RegistryValue)> {
    let mut values = Vec::new();
    values.push(("Vendor", RegistryValue::String(PUBLISHER.to_owned())));
    values.push(("Name", RegistryValue::String(name.to_owned())));
    values.push(("FunctionLibrary", RegistryValue::String(dll.to_owned())));
    values.push(("ConfigApplication", RegistryValue::String(String::new())));
    values.push(("ProtocolsSupported", RegistryValue::Dword(protocols)));
    for (flag_name, bit) in PROTOCOL_FLAGS {
        let v = if protocols & *bit != 0 { 1 } else { 0 };
        values.push((*flag_name, RegistryValue::Dword(v)));
    }
    values
}

fn reg_file_contents(api: &str, key_name: &str, name: &str, dll: &str, protocols: u32) -> String {
    let api_ver = format!("{}.{}", &api[..2], &api[2..]);
    let root_path =
        format!(r"HKEY_LOCAL_MACHINE\SOFTWARE\WOW6432Node\PassThruSupport.{api_ver}\{key_name}");

    let entries = registry_values(name, dll, protocols)
        .into_iter()
        .map(|(value_name, value)| {
            let rhs = match value {
                RegistryValue::String(s) => {
                    let escaped = s.replace('\\', r"\\").replace('"', "\\\"");
                    format!("\"{escaped}\"")
                }
                RegistryValue::Dword(v) => format!("dword:{v:08x}"),
            };
            RegEntry {
                name: value_name.to_owned(),
                rhs,
            }
        })
        .collect();

    to_crlf(&render(
        "registry_reg",
        REGISTRY_REG_TEMPLATE,
        &RegContext { root_path, entries },
    ))
}

#[cfg(windows)]
fn install_platform(
    api: &str,
    key_name: &str,
    _vendor: &str,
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
        for (value_name, value) in registry_values(name, dll, protocols) {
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

    let dst_stem = format!("opta_j2534_{}_{}", opts.api.replace('-', "_"), opts.device);
    let reg_path = dll
        .parent()
        .expect("DLL parent directory must exist")
        .join(format!("{dst_stem}.reg"));
    if let Some(parent) = reg_path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    let contents = reg_file_contents(&opts.api, meta.key, meta.name, install_str, meta.protocols);

    std::fs::write(&reg_path, contents).unwrap_or_else(|e| panic!("write failed: {e}"));
    eprintln!("output: {}", reg_path.display());
    ExitCode::SUCCESS
}

fn linux_package(args: &[String]) -> ExitCode {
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
    let (src, dll) = dll_paths(&opts.api, &opts.device, &opts.target, profile);

    if !dll.exists() {
        if src.exists() {
            if let Some(parent) = dll.parent() {
                if let Err(e) = std::fs::create_dir_all(parent) {
                    eprintln!("error: failed to create output directory: {e}");
                    return ExitCode::FAILURE;
                }
            }
            if let Err(e) = std::fs::copy(&src, &dll) {
                eprintln!("error: failed to stage device-named library: {e}");
                return ExitCode::FAILURE;
            }
        } else {
            eprintln!(
                "error: expected output not found: {}\n       Run `cargo xtask build --device {}` first.",
                dll.display(),
                opts.device
            );
            return ExitCode::FAILURE;
        }
    }

    let artifact_dir = opts
        .output
        .clone()
        .unwrap_or_else(|| dll.parent().unwrap().to_path_buf());
    if let Err(e) = std::fs::create_dir_all(&artifact_dir) {
        eprintln!("error: failed to create artifact directory: {e}");
        return ExitCode::FAILURE;
    }

    let packaged_lib = artifact_dir.join(dll.file_name().unwrap());
    if packaged_lib != dll {
        if let Err(e) = std::fs::copy(&dll, &packaged_lib) {
            eprintln!("error: failed to stage library: {e}");
            return ExitCode::FAILURE;
        }
    }

    let lib_name = packaged_lib.file_name().unwrap().to_string_lossy();
    let toml_name = format!(
        "{}.toml",
        packaged_lib.file_stem().unwrap().to_string_lossy()
    );
    let toml_path = artifact_dir.join(&toml_name);
    let toml_contents = linux_toml_contents(meta.name, meta.vendor, &lib_name, meta.protocols);
    if let Err(e) = std::fs::write(&toml_path, toml_contents) {
        eprintln!("error: failed to write TOML: {e}");
        return ExitCode::FAILURE;
    }

    let install_script_name = format!("install-opta-j2534-{}-{}.sh", &opts.api, &opts.device);
    let install_script_path = artifact_dir.join(&install_script_name);
    let script_contents = linux_install_script(&lib_name, &toml_name, &opts.api);
    if let Err(e) = std::fs::write(&install_script_path, script_contents) {
        eprintln!("error: failed to write install script: {e}");
        return ExitCode::FAILURE;
    }

    if let Err(e) = set_executable(&install_script_path) {
        eprintln!("warning: failed to make install script executable: {e}");
    }

    eprintln!("packaged library: {}", packaged_lib.display());
    eprintln!("packaged TOML: {}", toml_path.display());
    eprintln!("install script: {}", install_script_path.display());
    eprintln!("artifact directory: {}", artifact_dir.display());
    ExitCode::SUCCESS
}

fn linux_toml_contents(name: &str, vendor: &str, library: &str, protocols: u32) -> String {
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let protocols = linux_protocol_strings(protocols)
        .into_iter()
        .map(esc)
        .collect();
    to_lf(&render(
        "linux_toml",
        LINUX_TOML_TEMPLATE,
        &LinuxTomlContext {
            name: esc(name),
            vendor: esc(vendor),
            library: esc(library),
            config_application: String::new(),
            protocols,
        },
    ))
}

fn linux_protocol_strings(protocols: u32) -> Vec<&'static str> {
    let mut strings = Vec::new();
    let mut saw_sci = false;

    for (flag_name, bit) in PROTOCOL_FLAGS {
        if protocols & *bit == 0 {
            continue;
        }

        match *flag_name {
            "SCI_A_ENGINE" | "SCI_A_TRANS" | "SCI_B_ENGINE" | "SCI_B_TRANS" => {
                if !saw_sci {
                    strings.push("SCI");
                    saw_sci = true;
                }
            }
            other => strings.push(other),
        }
    }

    strings
}

fn linux_install_script(lib_name: &str, toml_name: &str, api: &str) -> String {
    to_lf(&render(
        "linux_install",
        LINUX_INSTALL_SH_TEMPLATE,
        &LinuxInstallContext {
            lib_name: lib_name.to_owned(),
            toml_name: toml_name.to_owned(),
            api_dir: api.to_owned(),
        },
    ))
}

#[cfg(unix)]
fn set_executable(path: &Path) -> std::io::Result<()> {
    use std::os::unix::prelude::PermissionsExt;
    let mut perms = std::fs::metadata(path)?.permissions();
    perms.set_mode(0o755);
    std::fs::set_permissions(path, perms)
}

#[cfg(not(unix))]
fn set_executable(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

#[cfg(not(windows))]
fn install_platform(
    api: &str,
    _key: &str,
    vendor: &str,
    name: &str,
    dll: &str,
    protocols: u32,
) -> ExitCode {
    let lib_name = Path::new(dll)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(dll);
    let api_dir = format!("{}.{}", &api[..2], &api[2..]);
    let lib_dest = Path::new("/usr/lib/passthru").join(&api_dir);
    let toml_dest = Path::new("/usr/share/passthru")
        .join(&api_dir)
        .join("devices");

    if let Err(e) = std::fs::create_dir_all(&lib_dest) {
        eprintln!("error: failed to create library directory: {e}");
        return ExitCode::FAILURE;
    }
    if let Err(e) = std::fs::create_dir_all(&toml_dest) {
        eprintln!("error: failed to create TOML directory: {e}");
        return ExitCode::FAILURE;
    }

    let lib_path = lib_dest.join(lib_name);
    if let Err(e) = std::fs::copy(dll, &lib_path) {
        eprintln!("error: failed to copy library to {lib_path:?}: {e}");
        return ExitCode::FAILURE;
    }

    let toml_name = format!(
        "{}.toml",
        Path::new(lib_name).file_stem().unwrap().to_string_lossy()
    );
    let toml_path = toml_dest.join(&toml_name);
    let toml_contents = linux_toml_contents(name, vendor, lib_name, protocols);
    if let Err(e) = std::fs::write(&toml_path, toml_contents) {
        eprintln!("error: failed to write TOML to {toml_path:?}: {e}");
        return ExitCode::FAILURE;
    }

    eprintln!("installed: {}", lib_path.display());
    eprintln!("installed: {}", toml_path.display());
    ExitCode::SUCCESS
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
    let pkg_stem = format!("opta_j2534_{}", api.replace('-', "_"));
    // Unix cdylib outputs are prefixed `lib` by rustc — the destination drops
    // the prefix so the J2534-side filename is the same on every platform.
    let src_stem = if is_windows_target(target) {
        pkg_stem.clone()
    } else {
        format!("lib{pkg_stem}")
    };
    let src = dll_path_for_target(&profile_dir, &src_stem, target);
    let dst = dll_path_for_target(&profile_dir, &format!("{pkg_stem}_{device}"), target);
    (src, dst)
}

fn is_windows_target(target: &Option<String>) -> bool {
    match target {
        Some(t) => t.contains("windows"),
        None => cfg!(target_os = "windows"),
    }
}

fn dll_extension_for_target(target: &Option<String>) -> &'static str {
    match target.as_deref() {
        Some(t) if t.contains("windows") => "dll",
        Some(t) if t.contains("apple") || t.contains("darwin") => "dylib",
        Some(_) => "so",
        None => {
            if cfg!(target_os = "windows") {
                "dll"
            } else if cfg!(target_os = "macos") {
                "dylib"
            } else {
                "so"
            }
        }
    }
}

fn dll_path_for_target(dir: &Path, stem: &str, target: &Option<String>) -> PathBuf {
    dir.join(format!("{stem}.{}", dll_extension_for_target(target)))
}

struct BuildOpts {
    device: String,
    api: String,
    release: bool,
    target: Option<String>,
    output: Option<PathBuf>,
    msi_timestamp: bool,
}

impl BuildOpts {
    fn parse(args: &[String]) -> Result<Self, String> {
        let mut device = None::<String>;
        let mut api = String::from("0404");
        let mut release = false;
        let mut target = Some(String::from("i686-pc-windows-msvc"));
        let mut output = None::<PathBuf>;
        let mut msi_timestamp = false;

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
                "--output" => {
                    i += 1;
                    output = Some(PathBuf::from(next(args, i, "--output")?));
                }
                "--release" => {
                    release = true;
                }
                "--msi-timestamp" => {
                    msi_timestamp = true;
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
            output,
            msi_timestamp,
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

fn build_timestamp() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (year, month, day) = civil_from_days((secs / 86_400) as i64);
    format!("{year:04}{month:02}{day:02}")
}

fn driver_ver_date() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (year, month, day) = civil_from_days((secs / 86_400) as i64);
    format!("{month:02}/{day:02}/{year:04}")
}

/// Convert days since the Unix epoch into a (year, month, day) date in UTC.
/// Algorithm from Howard Hinnant's civil_from_days (public domain).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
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
    println!("    build          Compile the DLL and embed the device name in the filename");
    println!(
        "    sign           Sign the DLL (and driver .cat for tactrix) via the internal signing service"
    );
    println!(
        "    msi            Build and sign a Windows MSI installer (requires wix dotnet tool)"
    );
    println!(
        "    install        Register the DLL in the Windows registry or install Linux discovery assets"
    );
    println!("    regfile        Generate a .reg file for Windows registry installation");
    println!("    linux-package  Generate Linux J2534 package assets (.so, .toml, install script)");
    println!("    uninstall      Remove the registry entry (requires Admin)");
    println!("    help           Show this message");
    println!();
    println!("OPTIONS:");
    println!(
        "    --device <name>     Device to target (seeedstudio | nucleo-f446re | loopback | ftdi-kline | tactrix)"
    );
    println!("    --api <ver>         J2534 API version: 0404 (default) or 0500");
    println!("    --release           Build/install in release mode");
    println!("    --target <triple>   Rust target triple (default: i686-pc-windows-msvc)");
    println!("    --msi-timestamp     Append YYYYMMDD to MSI filenames (msi command)");
    println!();
    println!("    Display name and registry key are defined per-device in each device's META.");
    println!("    No extra flags are needed for install/uninstall.");
    println!();
    println!("EXAMPLES:");
    println!("    cargo xtask build     --device seeedstudio");
    println!("    cargo xtask build     --device nucleo-f446re --release");
    println!("    cargo xtask install   --device seeedstudio");
    println!("    cargo xtask install   --device seeedstudio --release");
    println!("    cargo xtask uninstall --device seeedstudio");
}
