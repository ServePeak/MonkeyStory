//! Embed the original MonkeyStory icon in the Windows exe.
//!
//! The icon is a PE resource (RT_GROUP_ICON id 1) compiled from
//! `packaging/icons/monkeystory.ico` — the image extracted from the
//! original game's own RT_GROUP_ICON (see packaging/icons/README.md).
//! Explorer, the taskbar and Alt-Tab show it for the exe; the running
//! window gets it via WM_SETICON in main.rs (`apply_window_icon`).
//!
//! Std-only on purpose: windres (MinGW) or rc.exe (MSVC) is invoked when
//! it is on PATH (`WINDRES` env var wins). When no resource compiler is
//! found — or it fails — the build warns and continues without an icon:
//! an icon must never break a build. Non-Windows targets return at once.

use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let target = std::env::var("TARGET").unwrap_or_default();
    if !target.contains("windows") {
        return;
    }
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let ico = manifest.join("../../packaging/icons/monkeystory.ico");
    if !ico.is_file() {
        println!(
            "cargo:warning=monkeystory icon: {} not found, building without an exe icon",
            ico.display()
        );
        return;
    }
    println!("cargo:rerun-if-changed={}", ico.display());
    let candidates = windres_candidates();
    if candidates.is_empty() {
        println!("cargo:warning=monkeystory icon: no windres/rc found (set WINDRES), building without an exe icon");
        return;
    }
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let rc_path = out_dir.join("monkeystory.rc");
    let obj_path = out_dir.join("monkeystory_icon.res.o");
    // windres resolves the ICON path relative to its working directory;
    // an absolute path with forward slashes works for both windres and rc.
    let ico_abs = ico.to_string_lossy().replace('\\', "/");
    if let Err(e) = std::fs::write(&rc_path, format!("1 ICON \"{ico_abs}\"\n")) {
        println!(
            "cargo:warning=monkeystory icon: cannot write {}: {e}",
            rc_path.display()
        );
        return;
    }
    // Try each candidate in order: a stale or broken first hit must not
    // silently drop the icon, so failure moves on to the next tool.
    let mut last_err = String::new();
    for windres in &candidates {
        let mut cmd = Command::new(windres);
        // rc.exe (MSVC Resource Compiler) has a different CLI than windres.
        let is_rc = windres
            .file_name()
            .is_some_and(|n| n.to_string_lossy().contains("rc"))
            || windres.to_string_lossy().contains("rc.exe");
        if is_rc {
            cmd.arg("/fo").arg(&obj_path).arg(&rc_path);
        } else {
            cmd.arg("-O")
                .arg("coff")
                .arg("-i")
                .arg(&rc_path)
                .arg("-o")
                .arg(&obj_path);
        }
        match cmd.status() {
            Ok(status) if status.success() && obj_path.is_file() => {
                println!("cargo:rustc-link-arg={}", obj_path.display());
                return;
            }
            other => {
                last_err = format!("{} failed ({other:?})", windres.display());
            }
        }
    }
    println!("cargo:warning=monkeystory icon: {last_err}, building without an exe icon");
}

fn windres_candidates() -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(w) = std::env::var("WINDRES") {
        if !w.is_empty() {
            candidates.push(PathBuf::from(w));
        }
    }
    for name in [
        "x86_64-w64-mingw32-windres",
        "windres",
        "llvm-windres",
        "rc.exe",
        "rc",
    ] {
        candidates.push(PathBuf::from(name));
    }
    // Bare names are resolved through PATH by Command; existence here is
    // only a hint, so keep them all and let the spawn decide. A candidate
    // with a path separator is kept only if it exists.
    candidates
        .into_iter()
        .filter(|p| !p.to_string_lossy().contains('/') || p.is_file())
        .collect()
}

fn _unused(_p: &Path) {}
