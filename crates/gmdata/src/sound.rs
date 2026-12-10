//! Sound records: the sample and the loader's CSound fields.
//!
//! File order verified against two records' bytes; see
//! `decompile/notes/subsystem-data-formats.md`. The two doubles are class
//! fields +0x20 and +0x28 whose meaning is not settled, so they stay raw.

use crate::container::Error;
use crate::stream::{latin1, need, u32_at, Decoded};

#[derive(Debug, Clone)]
pub struct Sound {
    pub name: String,
    /// Class field +0x4: zero in every record examined. The ctor at
    /// 0x00486cf4 initialises it to −1, so the runner treats it as a signed
    /// Integer (docs/decode-parity.md).
    pub field4: i32,
    /// `.wav`, `.mp3`: the sample's container, not necessarily the filename's.
    pub extension: String,
    /// The name the asset had in the author's project.
    pub original_file: String,
    /// Whether the sample is embedded (raw_flag). Every record examined has 1.
    pub embedded: bool,
    /// The sample bytes exactly as stored, when embedded. Shared rather than
    /// owned per consumer: the sound table holds the same bytes a sound
    /// record does, and duplicating them made the whole sound set exist
    /// twice (35.2 MB in MonkeyStory's data) — the same sharing the sprite
    /// bitmaps already use (C5/D12).
    pub audio: Option<std::sync::Arc<[u8]>>,
    /// Class field +0x18.
    pub field18: u32,
    /// Class field +0x20: 0.92 and 1.0 across the records examined, so a
    /// volume. Inferred from the values, not yet from the loader's use of it.
    pub volume: f64,
    /// Class field +0x28: 0.0 in every record examined, consistent with a pan
    /// (0 = centre). Same caveat as `volume`.
    pub pan: f64,
    /// Class field +0x14, read as a bool.
    pub field14: u32,
}

fn take_string<'a>(p: &'a [u8], at: &mut usize) -> Result<String, Error> {
    need(p, *at, 4)?;
    let len = u32_at(p, *at) as usize;
    *at += 4;
    need(p, *at, len)?;
    let s = latin1(&p[*at..*at + len]);
    *at += len;
    Ok(s)
}

/// Read a named record as a sound.
pub fn read(decoded: &Decoded) -> Result<Sound, Error> {
    let name = decoded.name.as_ref().ok_or(Error::MissingName("sound"))?;
    let p = &decoded.payload;
    need(p, 0, 8)?;
    let field4 = u32_at(p, 4) as i32;
    let mut at = 8;
    let extension = take_string(p, &mut at)?;
    let original_file = take_string(p, &mut at)?;
    need(p, at, 4)?;
    let raw_flag = u32_at(p, at);
    at += 4;
    let mut audio = None;
    if raw_flag != 0 {
        need(p, at, 4)?;
        let len = u32_at(p, at) as usize;
        at += 4;
        need(p, at, len)?;
        audio = Some(p[at..at + len].into());
        at += len;
    }
    need(p, at, 4 + 8 + 8 + 4)?;
    let field18 = u32_at(p, at);
    at += 4;
    let volume = f64::from_le_bytes(p[at..at + 8].try_into().unwrap());
    at += 8;
    let pan = f64::from_le_bytes(p[at..at + 8].try_into().unwrap());
    at += 8;
    let field14 = u32_at(p, at);
    at += 4;
    // The record must be consumed exactly; a tail would mean a layout gap.
    if at != p.len() {
        return Err(Error::Length(p.len(), at));
    }
    Ok(Sound {
        name: latin1(name),
        field4,
        extension,
        original_file,
        embedded: raw_flag != 0,
        audio,
        field18,
        volume,
        pan,
        field14,
    })
}
