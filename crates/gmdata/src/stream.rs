//! The decoded stream: filler, the loader's private header, the built-in
//! constants, and the sections of records.
//!
//! Layout from `decompile/notes/data-inventory.md` and the reader in
//! `tools/unshuffle_inventory.py`, which agrees with the loader's own
//! `"Loading ..."` messages.

use crate::container::{dword, Error};

/// The version dwords the loader accepts; a section's first dword is one.
pub const VERSION_CODES: [u32; 3] = [0x2BC, 0x2C6, 0x320];

/// The most records any section may claim, from the reader's sanity bound.
const MAX_RECORDS: usize = 200_000;

/// One stored record: its length prefix and its bytes as stored (still
/// possibly a zlib stream; `Record::payload` decides).
#[derive(Debug, Clone)]
pub struct Record {
    pub offset: usize,
    pub stored: Vec<u8>,
}

/// A record after decoding: the loader inflates first, then reads the name
/// from the inflated bytes.
#[derive(Debug, Clone)]
pub struct Decoded {
    /// The name, when this record is a resource rather than an index slot.
    pub name: Option<Vec<u8>>,
    /// The bytes after the name prefix, exactly as the loader then reads them.
    pub payload: Vec<u8>,
}

impl Record {
    /// The record's bytes as the loader sees them: a zlib stream is inflated,
    /// anything else is returned as stored.
    pub fn payload(&self) -> Result<Vec<u8>, Error> {
        if self.stored.len() > 2 && ZLIB_HEADERS.iter().any(|h| *h == &self.stored[..2]) {
            miniz_oxide::inflate::decompress_to_vec_zlib(&self.stored)
                .map_err(|e| Error::Inflate(format!("{e:?}")))
        } else {
            Ok(self.stored.clone())
        }
    }

    /// Decode once: the name (if any) and the rest.
    ///
    /// The record opens with a dword, then a length-prefixed byte string naming
    /// the resource; a record whose name length is zero is an empty index slot.
    pub fn decode(&self) -> Result<Decoded, Error> {
        let bytes = self.payload()?;
        let (name, rest) = if bytes.len() >= 8 {
            let n = u32_at(&bytes, 4) as usize;
            if n > 0 && 8 + n <= bytes.len() {
                (Some(bytes[8..8 + n].to_vec()), &bytes[8 + n..])
            } else {
                (None, &bytes[..])
            }
        } else {
            (None, &bytes[..])
        };
        Ok(Decoded {
            name,
            payload: rest.to_vec(),
        })
    }
}

/// The zlib stream headers zlib itself produces; the loader sniffs these.
const ZLIB_HEADERS: [&[u8]; 4] = [b"\x78\x01", b"\x78\x5e", b"\x78\x9c", b"\x78\xda"];

#[derive(Debug, Clone)]
pub struct Section {
    pub version: u32,
    /// Where the section starts in the decoded stream, as a check on the walk.
    pub offset: usize,
    pub records: Vec<Record>,
}

#[derive(Debug, Clone)]
pub struct Stream {
    pub filler: u32,
    pub zero: u32,
    pub word: u32,
    pub serial: [u8; 16],
    pub constants: Vec<(String, String)>,
    pub sections: Vec<Section>,
    /// The room-order section (magic 700): the sequence `room_first`,
    /// `room_goto_next` and friends walk. `FUN_004b0e04` reads it.
    pub room_order: Vec<u32>,
}

impl Stream {
    pub fn serial_hex(&self) -> String {
        self.serial.iter().map(|b| format!("{b:02x}")).collect()
    }
}

pub(crate) fn u32_at(b: &[u8], at: usize) -> u32 {
    dword(b, at)
}

pub(crate) fn need(bytes: &[u8], at: usize, n: usize) -> Result<(), Error> {
    if at + n > bytes.len() {
        Err(Error::Truncated(at + n))
    } else {
        Ok(())
    }
}

/// A length-prefixed byte string, returned with the offset just past it.
fn take_len_prefixed(bytes: &[u8], at: usize) -> Result<(&[u8], usize), Error> {
    need(bytes, at, 4)?;
    let len = u32_at(bytes, at) as usize;
    need(bytes, at + 4, len)?;
    Ok((&bytes[at + 4..at + 4 + len], at + 4 + len))
}

pub(crate) fn latin1(bytes: &[u8]) -> String {
    bytes.iter().map(|&b| b as char).collect()
}

fn is_version(v: u32) -> bool {
    VERSION_CODES.contains(&v)
}

/// Walk the decoded stream exactly as the loader does.
pub fn parse(bytes: &[u8]) -> Result<Stream, Error> {
    need(bytes, 0, 4)?;
    let filler = u32_at(bytes, 0);
    let mut at = 4 + filler as usize * 4;

    need(bytes, at, 24)?;
    let zero = u32_at(bytes, at);
    let word = u32_at(bytes, at + 4);
    let mut serial = [0u8; 16];
    serial.copy_from_slice(&bytes[at + 8..at + 24]);
    at += 24;

    // Zero-count sections are skipped rather than walked: they exist, the
    // loader simply steps over them.
    //
    // Consequence worth knowing: [version][0] is ambiguous - it is also exactly
    // what an empty constants header looks like - so a stream whose constants
    // section is empty cannot be told apart from one more empty section. This
    // game's constants section holds six entries, so the ambiguity never bites
    // here, and the robustness tests use a non-empty constants header for the
    // same reason.
    while at + 8 <= bytes.len() && is_version(u32_at(bytes, at)) && u32_at(bytes, at + 4) == 0 {
        at += 8;
    }

    let mut constants = Vec::new();
    if at + 8 <= bytes.len() && is_version(u32_at(bytes, at)) {
        let count = u32_at(bytes, at + 4) as usize;
        at += 8;
        if count > MAX_RECORDS {
            return Err(Error::Length(count, bytes.len() - at.min(bytes.len())));
        }
        for _ in 0..count {
            let (k, next) = take_len_prefixed(bytes, at)?;
            let (v, next2) = take_len_prefixed(bytes, next)?;
            constants.push((latin1(k), latin1(v)));
            at = next2;
        }
    }

    let mut sections = Vec::new();
    while at + 8 <= bytes.len() {
        let version = u32_at(bytes, at);
        let count = u32_at(bytes, at + 4) as usize;
        if !is_version(version) || count > MAX_RECORDS {
            break;
        }
        let start = at;
        let mut cursor = at + 8;
        let mut records = Vec::with_capacity(count.min(1024));
        for _ in 0..count {
            if cursor + 4 > bytes.len() {
                return Err(Error::Truncated(cursor + 4));
            }
            let len = u32_at(bytes, cursor) as usize;
            if len == 0 {
                return Err(Error::Length(0, bytes.len() - cursor));
            }
            if cursor + 4 + len > bytes.len() {
                return Err(Error::Length(len, bytes.len() - cursor - 4));
            }
            records.push(Record {
                offset: cursor + 4,
                stored: bytes[cursor + 4..cursor + 4 + len].to_vec(),
            });
            cursor += 4 + len;
        }
        sections.push(Section {
            version,
            offset: start,
            records,
        });
        at = cursor;
    }

    // The room-order section: u32 magic 700, u32 count, count u32 room indices.
    // It follows the room table, but the help and library-init sections sit
    // between them, so the section is found by its shape: magic 700, a count
    // equal to the room slot count, and only indices below that count.
    let room_slots = sections.get(8).map(|s| s.records.len()).unwrap_or(0);
    let mut room_order = Vec::new();
    if room_slots > 0 {
        let mut scan = at;
        while scan + 8 <= bytes.len() {
            let count = u32_at(bytes, scan + 4) as usize;
            if u32_at(bytes, scan) == 700 && count > 0 && count <= room_slots {
                let fits = (0..count)
                    .all(|k| scan + 8 + k * 4 + 4 <= bytes.len()
                        && (u32_at(bytes, scan + 8 + k * 4) as usize) < room_slots);
                if fits {
                    for k in 0..count {
                        room_order.push(u32_at(bytes, scan + 8 + k * 4));
                    }
                    break;
                }
            }
            scan += 4;
        }
    }

    Ok(Stream {
        filler,
        zero,
        word,
        serial,
        constants,
        sections,
        room_order,
    })
}
