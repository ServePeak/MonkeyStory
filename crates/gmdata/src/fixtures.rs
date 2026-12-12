//! Locating the executable the tests run against.
//!
//! The game is not in the repository, so tests take its path from
//! `MONKEYSTORY_EXE` and skip with a printed reason when it is absent.

use std::ffi::OsString;
use std::path::PathBuf;

/// Resolve a configured path, keeping only the ones that name an existing file.
pub fn resolve(raw: Option<OsString>) -> Option<PathBuf> {
    let Some(raw) = raw else {
        eprintln!(
            "skipped: MONKEYSTORY_EXE is not set, so this test proves nothing about the game"
        );
        return None;
    };
    let path = PathBuf::from(raw);
    if path.is_file() {
        Some(path)
    } else {
        eprintln!("MONKEYSTORY_EXE={} is not a file", path.display());
        None
    }
}

/// The executable named by `MONKEYSTORY_EXE`, if it exists. When the variable
/// is unset, the repo-local copies are tried (`fixtures/MonkeyStoryv400.exe`,
/// then the file next to the repository) so a checkout that carries the binary
/// works without exporting anything.
pub fn executable() -> Option<PathBuf> {
    if let Some(path) = resolve(std::env::var_os("MONKEYSTORY_EXE")) {
        return Some(path);
    }
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Ok(dir) = std::env::var("CARGO_MANIFEST_DIR") {
        let mut p = PathBuf::from(dir);
        for _ in 0..3 {
            p.push("..");
            roots.push(p.clone());
        }
    }
    for root in roots {
        for candidate in ["fixtures/MonkeyStoryv400.exe", "MonkeyStoryv400.exe"] {
            let path = root.join(candidate);
            if path.is_file() {
                return Some(path);
            }
        }
    }
    None
}
