//! The container: where the game data lives inside the executable and how it
//! is stored.
//!
//! Evidence: `decompile/notes/data-inventory.md` — the header at 0x1E8480, the
//! preamble at 0x22CE6F, the shuffle at `FUN_00481884`.

use thiserror::Error;

/// Where the header sits in this build, right after the `.rsrc` section.
pub const HEADER_OFFSET: usize = 0x1E_8480;
/// The value of the header's first dword.
pub const HEADER_MAGIC: u32 = 0x0012_D591;
/// The version dword the header carries.
pub const VERSION: u32 = 0x320;

#[derive(Debug, Error)]
pub enum Error {
    #[error("the file ends before offset {0:#x}")]
    Truncated(usize),
    #[error("no gamedata header: magic {0:#x} at {1:#x}")]
    NoHeader(u32, usize),
    #[error("the shuffle key is not a permutation")]
    BadKey,
    #[error("no preamble whose payload runs to the end of the file")]
    NoPreamble,
    #[error("a length of {0} exceeds the {1} bytes remaining")]
    Length(usize, usize),
    #[error("a {0} record has version {1:#x}, not the one the loader expects")]
    BadVersion(&'static str, u32),
    #[error("a record has no name where a {0} needs one")]
    MissingName(&'static str),
    #[error("zlib stream: {0}")]
    Inflate(String),
}

/// The four dwords the loader validates, and where they were found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub magic: u32,
    pub version: u32,
    pub reserved: u32,
    pub version2: u32,
    pub offset: u64,
}

pub(crate) fn dword(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

/// Read a header at `at` if its signature holds.
///
/// The loader checks the magic and the version dword; the other two are read
/// and reported but not required, so a build that fills them differently is
/// still found.
fn header_at(bytes: &[u8], at: usize) -> Option<Header> {
    let end = at.checked_add(16)?;
    if end > bytes.len() {
        return None;
    }
    let (magic, version) = (dword(bytes, at), dword(bytes, at + 4));
    if magic != HEADER_MAGIC || version != VERSION {
        return None;
    }
    Some(Header {
        magic,
        version,
        reserved: dword(bytes, at + 8),
        version2: dword(bytes, at + 12),
        offset: at as u64,
    })
}

/// A preamble long enough to belong to a real game, not a coincidence in data.
const SEARCH_LIMIT: u32 = 100_000;

/// The transform's preamble: two skip counts, the 256-byte key, and where the
/// shuffled payload starts and ends.
#[derive(Debug, Clone)]
pub struct Preamble {
    pub offset: usize,
    pub skip_a: u32,
    pub skip_b: u32,
    pub key: [u8; 256],
    pub payload_offset: usize,
    pub payload_len: usize,
}

/// Find the preamble the way the evidence does: its payload must run exactly to
/// the end of the file and its key must be a permutation of 0..=255.
///
/// The layout, as `FUN_00481884` reads it:
/// `skip_a u32, skip_b u32, skip_a dwords, key[256], skip_b dwords, len u32, payload`.
pub fn find_preamble(bytes: &[u8], header: Header) -> Result<Preamble, Error> {
    let total = bytes.len();
    let start = header.offset as usize;
    for offset in start..total.saturating_sub(8) {
        let skip_a = dword(bytes, offset);
        if skip_a > SEARCH_LIMIT {
            continue;
        }
        let skip_b = dword(bytes, offset + 4);
        if skip_b > SEARCH_LIMIT {
            continue;
        }
        let key_at = offset + 8 + skip_a as usize * 4;
        let len_at = key_at + 256 + skip_b as usize * 4;
        if len_at + 4 > total {
            continue;
        }
        let payload_len = dword(bytes, len_at) as usize;
        let payload_offset = len_at + 4;
        if payload_len > 16 && payload_len == total - payload_offset {
            let mut key = [0u8; 256];
            key.copy_from_slice(&bytes[key_at..key_at + 256]);
            return Ok(Preamble {
                offset,
                skip_a,
                skip_b,
                key,
                payload_offset,
                payload_len,
            });
        }
    }
    Err(Error::NoPreamble)
}

fn is_permutation(key: &[u8; 256]) -> bool {
    let mut seen = [false; 256];
    for &b in key.iter() {
        if seen[b as usize] {
            return false;
        }
        seen[b as usize] = true;
    }
    true
}

/// Undo the transform exactly as `FUN_00481884` does: build the inverse key,
/// run the arithmetic pass backwards, then the swap pass backwards.
pub fn unshuffle(preamble: &Preamble, mut payload: Vec<u8>) -> Result<Vec<u8>, Error> {
    if !is_permutation(&preamble.key) {
        return Err(Error::BadKey);
    }
    let key = &preamble.key;
    let mut inv = [0u8; 256];
    for (i, &b) in key.iter().enumerate() {
        inv[b as usize] = i as u8;
    }
    let n = payload.len();
    for i in (1..n).rev() {
        payload[i] = inv[payload[i] as usize]
            .wrapping_sub(payload[i - 1])
            .wrapping_sub(i as u8);
    }
    for i in (0..n).rev() {
        let j = i.saturating_sub(key[i & 0xFF] as usize);
        payload.swap(i, j);
    }
    Ok(payload)
}

/// Find the gamedata header: at its known offset, or, failing that, wherever
/// its signature validates in the overlay.
pub fn find_header(bytes: &[u8]) -> Result<Header, Error> {
    const NEEDED: usize = HEADER_OFFSET + 16;
    if bytes.len() < NEEDED {
        return Err(Error::Truncated(NEEDED));
    }
    if let Some(header) = header_at(bytes, HEADER_OFFSET) {
        return Ok(header);
    }
    // The header is dword-aligned; an earlier build places it after this
    // build's resource section.
    for at in (HEADER_OFFSET..=bytes.len() - 16).step_by(4) {
        if let Some(header) = header_at(bytes, at) {
            return Ok(header);
        }
    }
    Err(Error::NoHeader(dword(bytes, HEADER_OFFSET), HEADER_OFFSET))
}
