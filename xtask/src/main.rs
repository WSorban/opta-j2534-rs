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
//! Options:
//!   --device   Device feature name (required). E.g. `seeedstudio`, `opta`, `loopback`.
//!   --api      J2534 API version to build. `0404` (default) or `0500`.
//!   --release  Build in release mode (default: debug).
//!   --target   Rust target triple (default: host). Use `i686-pc-windows-msvc`
//!              for a spec-compliant 32-bit DLL.
//!
//! Output: `target/<profile>/j2534_<api>_<device>.dll`  (+ `.pdb` on MSVC)
//!
//! # Examples
//!
//! ```text
//! cargo xtask build --device seeedstudio
//! cargo xtask build --device opta --release
//! cargo xtask build --device opta --api 0500 --release --target i686-pc-windows-msvc
//! cargo xtask build --device loopback
//! ```

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let task = args.first().map(String::as_str).unwrap_or("help");

    match task {
        "build" => build(&args[1..]),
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

    let pkg     = format!("j2534-{}", opts.api);
    let feature = format!("device-{}", opts.device);
    let profile = if opts.release { "release" } else { "debug" };

    // ── cargo build ───────────────────────────────────────────────────────────
    let mut cmd = cargo();
    cmd.args(["build", "-p", &pkg, "--features", &feature]);
    if opts.release { cmd.arg("--release"); }
    if let Some(ref t) = opts.target { cmd.args(["--target", t]); }

    eprintln!("+ {cmd:?}");
    let status = cmd.status().expect("failed to spawn cargo");
    if !status.success() {
        return ExitCode::from(status.code().unwrap_or(1) as u8);
    }

    // ── locate and rename the DLL ─────────────────────────────────────────────
    let target_dir = workspace_root().join("target");

    // With --target, artifacts land in target/<triple>/<profile>/
    // Without --target, they land in target/<profile>/
    let profile_dir = match &opts.target {
        Some(triple) => target_dir.join(triple).join(profile),
        None         => target_dir.join(profile),
    };

    // Cargo converts hyphens to underscores in the lib filename.
    let src_stem = pkg.replace('-', "_");
    let src = dll_path(&profile_dir, &src_stem);

    if !src.exists() {
        eprintln!("error: expected output not found: {}", src.display());
        return ExitCode::FAILURE;
    }

    let dst_stem = format!("{src_stem}_{}", opts.device);
    let dst = dll_path(&profile_dir, &dst_stem);

    std::fs::copy(&src, &dst).unwrap_or_else(|e| panic!("copy failed: {e}"));
    eprintln!("output: {}", dst.display());

    // Copy the .pdb alongside if present (MSVC debug builds).
    let src_pdb = profile_dir.join(format!("{src_stem}.pdb"));
    if src_pdb.exists() {
        let dst_pdb = profile_dir.join(format!("{dst_stem}.pdb"));
        std::fs::copy(&src_pdb, &dst_pdb).ok();
    }

    ExitCode::SUCCESS
}

// ── helpers ───────────────────────────────────────────────────────────────────

struct BuildOpts {
    device:  String,
    api:     String,
    release: bool,
    target:  Option<String>,
}

impl BuildOpts {
    fn parse(args: &[String]) -> Result<Self, String> {
        let mut device  = None::<String>;
        let mut api     = String::from("0404");
        let mut release = false;
        // Default to the spec-compliant 32-bit target; matches .cargo/config.toml.
        let mut target  = Some(String::from("i686-pc-windows-msvc"));

        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--device"  => { i += 1; device  = Some(next(args, i, "--device")?);  }
                "--api"     => { i += 1; api     = next(args, i, "--api")?;            }
                "--target"  => { i += 1; target  = Some(next(args, i, "--target")?);  }
                "--release" => { release = true; }
                other       => return Err(format!("unknown option `{other}`")),
            }
            i += 1;
        }

        let device = device.ok_or("--device is required")?;

        if api != "0404" && api != "0500" {
            return Err(format!("--api must be `0404` or `0500`, got `{api}`"));
        }

        Ok(Self { device, api, release, target })
    }
}

fn next(args: &[String], i: usize, flag: &str) -> Result<String, String> {
    args.get(i)
        .cloned()
        .ok_or_else(|| format!("{flag} requires a value"))
}

/// Returns the platform-appropriate DLL path for a given stem.
fn dll_path(dir: &Path, stem: &str) -> PathBuf {
    let ext = if cfg!(target_os = "windows") { "dll" }
              else if cfg!(target_os = "macos") { "dylib" }
              else { "so" };
    dir.join(format!("{stem}.{ext}"))
}

fn cargo() -> Command {
    let cargo = env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut cmd = Command::new(cargo);
    cmd.current_dir(workspace_root());
    cmd
}

fn workspace_root() -> PathBuf {
    // xtask lives at <workspace_root>/xtask/
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask must be inside the workspace")
        .to_path_buf()
}

fn print_help() {
    println!("opta-j2534-rs build tool");
    println!();
    println!("USAGE:");
    println!("    cargo xtask build --device <name> [OPTIONS]");
    println!();
    println!("OPTIONS:");
    println!("    --device <name>     Device to target (seeedstudio | opta | loopback)");
    println!("    --api <ver>         J2534 API version: 0404 (default) or 0500");
    println!("    --release           Build in release mode");
    println!("    --target <triple>   Rust target triple (e.g. i686-pc-windows-msvc)");
    println!();
    println!("EXAMPLES:");
    println!("    cargo xtask build --device seeedstudio");
    println!("    cargo xtask build --device opta --release");
    println!("    cargo xtask build --device opta --release --target i686-pc-windows-msvc");
}
