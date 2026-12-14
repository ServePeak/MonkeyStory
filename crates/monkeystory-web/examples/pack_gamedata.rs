//! Pack the extracted `gamedata/` tree into `web/gamedata.pack`
//! (the `PKM1` format `mkboot::pack::parse_pack` reads).
//!
//! Usage: `cargo run -p monkeystory-web --example pack_gamedata [-- <gamedata-dir> <out>]`
//! Defaults: `./gamedata` → `web/gamedata.pack`. Deterministic: entries
//! are sorted by path.

use std::path::{Path, PathBuf};

fn walk(dir: &Path, prefix: &Path, out: &mut Vec<(String, PathBuf)>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()))
        .flatten()
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let path = e.path();
        let rel = prefix.join(e.file_name());
        if path.is_dir() {
            walk(&path, &rel, out);
        } else {
            out.push((rel.to_string_lossy().replace('\\', "/"), path));
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let src = PathBuf::from(args.get(1).map(String::as_str).unwrap_or("gamedata"));
    let dst = PathBuf::from(
        args.get(2)
            .map(String::as_str)
            .unwrap_or("web/gamedata.pack"),
    );
    let mut files = Vec::new();
    walk(&src, Path::new(""), &mut files);
    files.sort_by(|a, b| a.0.cmp(&b.0));
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).expect("create output dir");
    }
    let entries: Vec<(String, Vec<u8>)> = files
        .iter()
        .map(|(name, path)| {
            (
                name.clone(),
                std::fs::read(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display())),
            )
        })
        .collect();
    let bytes = mkboot::pack::write_pack(entries);
    std::fs::write(&dst, &bytes).unwrap_or_else(|e| panic!("create {}: {e}", dst.display()));
    eprintln!("packed {} files -> {}", files.len(), dst.display());
}
