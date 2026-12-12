//! Font records.
//!
//! File order, recovered from the record bytes (the section's own note called
//! this unresolved; the bytes settle it):
//!
//! ```text
//! version 800, face str, size u32, bold u32, italic u32,
//! first_char u32, last_char u32,
//! 6 × 256 × u32 glyph table (widths, offsets, advances),
//! atlas: width u32, height u32, length u32, then `length` bytes — one byte per
//! pixel, and no version dword: this is not the shared bitmap reader
//! (FUN_00488708), so the font's atlas is stored raw.
//! ```
//!
//! font0: 33 + 6144 + 12 + 19456 = 25645, the payload exactly, with no tail.

use crate::container::Error;
use crate::sprite::Bitmap;
use crate::stream::{latin1, need, u32_at, Decoded};

/// The font record version this reader implements.
pub const FONT_VERSION: u32 = 800;
/// Glyphs per font: one per byte value.
pub const GLYPH_CHARS: usize = 256;

#[derive(Debug, Clone)]
pub struct Font {
    pub name: String,
    /// The GDI face name ("Arial").
    pub face: String,
    pub size: u32,
    pub bold: u32,
    pub italic: u32,
    pub first_char: u32,
    pub last_char: u32,
    /// Six per-character tables, each 256 entries.
    pub tables: Vec<Vec<u32>>,
    /// The glyph atlas; one byte per pixel.
    pub atlas: Bitmap,
}

/// Read a named record as a font, requiring exact consumption.
pub fn read(decoded: &Decoded) -> Result<Font, Error> {
    let name = decoded.name.as_ref().ok_or(Error::MissingName("font"))?;
    let p = &decoded.payload;
    need(p, 0, 8)?;
    let version = u32_at(p, 0);
    if version != FONT_VERSION {
        return Err(Error::BadVersion("font", version));
    }
    let mut at = 4;
    // face string: u32 length then bytes, no padding
    need(p, at, 4)?;
    let n = u32_at(p, at) as usize;
    at += 4;
    need(p, at, n)?;
    let face = latin1(&p[at..at + n]);
    at += n;
    need(p, at, 20)?;
    let size = u32_at(p, at);
    let bold = u32_at(p, at + 4);
    let italic = u32_at(p, at + 8);
    let first_char = u32_at(p, at + 12);
    let last_char = u32_at(p, at + 16);
    at += 20;
    let bytes = GLYPH_CHARS * 4 * 6;
    need(p, at, bytes)?;
    // The record stores the six tables character-major: six u32 per character,
    // x, y, width, height, advance and bearing. Reading them with a 256-entry
    // stride yields a periodic sequence that looks like a cursor; transposing
    // puts every value where the builder (FUN_00518948) writes it.
    let flat: Vec<u32> = p[at..at + bytes]
        .chunks_exact(4)
        .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect();
    at += bytes;
    let mut tables = vec![vec![0u32; GLYPH_CHARS]; 6];
    for ch in 0..GLYPH_CHARS {
        for t in 0..6 {
            tables[t][ch] = flat[ch * 6 + t];
        }
    }
    // Atlas: width, height, length, bytes. No version dword.
    need(p, at, 12)?;
    let width = u32_at(p, at);
    let height = u32_at(p, at + 4);
    let len = u32_at(p, at + 8) as usize;
    at += 12;
    need(p, at, len)?;
    let pixels = p[at..at + len].to_vec();
    at += len;
    let atlas = Bitmap::raw(width, height, pixels.into());
    if at != p.len() {
        return Err(Error::Length(p.len(), at));
    }
    Ok(Font {
        name: latin1(name),
        face,
        size,
        bold,
        italic,
        first_char,
        last_char,
        tables,
        atlas,
    })
}
