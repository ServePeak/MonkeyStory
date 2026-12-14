//! Bake the standalone game-data pack into dependent binaries.
//!
//! `MONKEYSTORY_PACK` names the `PKM1` file to embed (CI fetches it from
//! the `pages-data` prerelease; local builds use `./web/gamedata.pack`).
//! The bytes are copied to `$OUT_DIR/embedded.pack`, which
//! `mkboot::pack::load_embedded` includes. Without the variable (plain
//! `cargo test`/`cargo build` in a fresh checkout) an empty file is
//! written and `load_embedded` errors — the shells then fall back to a
//! path search, so dev builds keep working unchanged.

use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-env-changed=MONKEYSTORY_PACK");
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let dest = out.join("embedded.pack");
    match std::env::var("MONKEYSTORY_PACK") {
        Ok(path) if !path.is_empty() => {
            println!("cargo:rerun-if-changed={path}");
            let bytes = std::fs::read(&path)
                .unwrap_or_else(|e| panic!("MONKEYSTORY_PACK={path}: read failed: {e}"));
            if !bytes.starts_with(b"PKM1") {
                panic!("MONKEYSTORY_PACK={path}: not a PKM1 pack (bad magic)");
            }
            std::fs::write(&dest, &bytes).expect("write embedded.pack");
            println!(
                "cargo:warning=embedded game data pack: {path} ({} bytes)",
                bytes.len()
            );
        }
        _ => {
            std::fs::write(&dest, b"").expect("write empty embedded.pack");
        }
    }
}
