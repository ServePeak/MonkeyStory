//! The `PKM1` pack: one archive of the extracted tree (`index.bin`,
//! `records.bin`, `blobs/<hh>/<hash>.z`) in memory.
//!
//! Format (little-endian): magic `PKM1`, u32 entry count, then per entry
//! u16 name length, name bytes (tree-relative, `/` separators), u32 data
//! length, data bytes. Entries are stored sorted by name; the writer is
//! deterministic for a given input set.
//!
//! This is the standalone delivery format: release binaries embed a pack
//! (`include_bytes!` of a build-time file, see `load_embedded`), and the
//! web shell fetches the same bytes. One parser for every platform.

use std::collections::HashMap;
use std::sync::Arc;

pub const MAGIC: &[u8; 4] = b"PKM1";

type BoxError = Box<dyn std::error::Error>;

fn take<'a>(bytes: &'a [u8], at: &mut usize, n: usize) -> Result<&'a [u8], BoxError> {
    let end = at.checked_add(n).ok_or("pack overflow")?;
    let s = bytes
        .get(*at..end)
        .ok_or_else(|| format!("pack truncated at {at}"))?;
    *at = end;
    Ok(s)
}

/// Parse pack bytes into the tree-relative file map `load_tree_from`
/// consumes. Data is borrowed-copied into `Arc`s (the archive is freed
/// by the caller right after).
pub fn parse_pack(bytes: &[u8]) -> Result<HashMap<String, Arc<[u8]>>, BoxError> {
    let mut at = 0usize;
    if take(bytes, &mut at, 4)? != MAGIC.as_slice() {
        return Err("gamedata.pack: bad magic".into());
    }
    let u32_at = |at: &mut usize| -> Result<u32, BoxError> {
        Ok(u32::from_le_bytes(take(bytes, at, 4)?.try_into().unwrap()))
    };
    let u16_at = |at: &mut usize| -> Result<u16, BoxError> {
        Ok(u16::from_le_bytes(take(bytes, at, 2)?.try_into().unwrap()))
    };
    let count = u32_at(&mut at)? as usize;
    let mut map = HashMap::with_capacity(count);
    for _ in 0..count {
        let name_len = u16_at(&mut at)? as usize;
        let name = String::from_utf8_lossy(take(bytes, &mut at, name_len)?).into_owned();
        let len = u32_at(&mut at)? as usize;
        let data: Arc<[u8]> = take(bytes, &mut at, len)?.to_vec().into();
        map.insert(name, data);
    }
    Ok(map)
}

/// Serialise `(name, data)` entries into pack bytes, sorted by name.
pub fn write_pack(mut entries: Vec<(String, Vec<u8>)>) -> Vec<u8> {
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
    for (name, data) in &entries {
        out.extend_from_slice(&(name.len() as u16).to_le_bytes());
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(data);
    }
    out
}

/// Load the `Game` encoded by pack `bytes` (any source: fetched,
/// embedded, or read from a local file).
pub fn load_pack_bytes(bytes: &[u8]) -> Result<crate::Game, BoxError> {
    let files = parse_pack(bytes)?;
    crate::tree::load_tree_from(&move |path| files.get(path).cloned())
}

/// Load the game data embedded in this binary.
///
/// The pack is baked in at build time from the file named by the
/// `MONKEYSTORY_PACK` environment variable (CI fetches it from the
/// `pages-data` prerelease into `target/gamedata.pack`; local builds
/// point it at `./web/gamedata.pack`). With no pack at build time the
/// binary carries no data and this returns an error naming the fix.
pub fn load_embedded() -> Result<crate::Game, BoxError> {
    let bytes: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/embedded.pack"));
    if bytes.is_empty() {
        return Err(
            "this build carries no game data (MONKEYSTORY_PACK was unset at build time); \
             rebuild with MONKEYSTORY_PACK=<gamedata.pack>, or pass a gamedata path"
                .into(),
        );
    }
    load_pack_bytes(bytes)
}

/// True when this binary was built with an embedded pack.
pub fn has_embedded() -> bool {
    !include_bytes!(concat!(env!("OUT_DIR"), "/embedded.pack")).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack(entries: &[(&str, &[u8])]) -> Vec<u8> {
        write_pack(
            entries
                .iter()
                .map(|(n, d)| (n.to_string(), d.to_vec()))
                .collect(),
        )
    }

    #[test]
    fn round_trip() {
        let bytes = pack(&[("b.bin", b"two"), ("a.bin", b"one")]);
        let map = parse_pack(&bytes).expect("valid pack");
        assert_eq!(map.len(), 2);
        assert_eq!(&*map["a.bin"], b"one");
        assert_eq!(&*map["b.bin"], b"two");
    }

    #[test]
    fn rejects_garbage() {
        assert!(parse_pack(b"").is_err());
        assert!(parse_pack(b"NOPE1234").is_err());
        let good = pack(&[("a", b"x")]);
        assert!(
            parse_pack(&good[..good.len() - 2]).is_err(),
            "truncated data"
        );
        assert!(parse_pack(&good[..3]).is_err(), "truncated header");
        assert!(parse_pack(b"PKM1").is_err(), "magic only");
    }

    #[test]
    fn empty_pack_is_valid() {
        let bytes = write_pack(Vec::new());
        assert!(parse_pack(&bytes).expect("empty pack").is_empty());
    }
}
