//! Locating the executable the tests run against.
//!
//! The game is not in the repository, so tests take its path from
//! `MONKEYSTORY_EXE` and skip with a printed reason when it is absent.

use std::ffi::OsString;
use std::path::PathBuf;

/// Resolve a configured path, keeping only the ones that name an existing file.
pub fn resolve(raw: Option<OsString>) -> Option<PathBuf> {
    let Some(raw) = raw else {
        eprintln!("skipped: MONKEYSTORY_EXE is not set, so this test proves nothing about the game");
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

/// The executable named by `MONKEYSTORY_EXE`, if it exists.
pub fn executable() -> Option<PathBuf> {
    resolve(std::env::var_os("MONKEYSTORY_EXE"))
}
