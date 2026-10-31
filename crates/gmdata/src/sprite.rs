//! Sprite records: frames, their 32-bit bitmaps, and the collision masks.
//!
//! Read order from the decompiled loaders: `FUN_004a6000` (sprite),
//! `FUN_00488708` (bitmap), `FUN_0048a38c` (mask). File order:
//!
//! ```text
//! version 800, origin_x, origin_y, subimage_count
//! subimage_count × bitmap: version 800, width, height, blob(len+bytes) if area > 0
//! transparent_flag (one byte)
//! if subimage_count > 0: (1 if transparent_flag == 0 else subimage_count) × mask
//! mask: version 800, width, height, left, right, bottom, top, width*height bytes
//! ```
//!
//! The bitmap holds `width * height * 4` bytes; the mask one byte per pixel.
//! Neither format's colour order is settled here, so both stay raw.

use crate::container::Error;
use crate::stream::{latin1, need, u32_at, Decoded};

pub const SPRITE_VERSION: u32 = 800;

#[derive(Debug, Clone)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    /// `width * height * 4` bytes of pixels as stored.
    pub pixels: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Mask {
    pub width: u32,
    pub height: u32,
    /// The class fields +0x10, +0x18, +0x1c and +0x14: left, right, bottom,
    /// top. The collision note has the bounding box as left/top/right/bottom
    /// at those four offsets.
    /// The four edges are the runner's Integers (a mask bbox may extend
    /// past the sprite, so negative is legal); the 907 records carry none
    /// negative today, but the port reads them signed for parity
    /// (docs/decode-parity.md).
    pub left: i32,
    pub right: i32,
    pub bottom: i32,
    pub top: i32,
    /// `width * height` bytes, one per pixel: the loader reads each pixel as a
    /// four-byte dword through `FUN_004813b8` (which returns `0 < value`) and
    /// keeps only that boolean, so the file stores four bytes per pixel.
    pub pixels: Vec<u8>,
}

#[derive(Debug, Clone)]
pub struct Sprite {
    pub name: String,
    /// The runner's Integers: one of the 907 sprites (Monkeyattack's
    /// family) carries a negative origin.
    pub origin: (i32, i32),
    pub frames: Vec<Bitmap>,
    /// `false` means one mask for all frames; `true` means one per frame.
    pub transparent: bool,
    pub masks: Vec<Mask>,
}

pub(crate) fn read_bitmap(p: &[u8], at: &mut usize) -> Result<Bitmap, Error> {
    need(p, *at, 4)?;
    let version = u32_at(p, *at);
    *at += 4;
    if version != SPRITE_VERSION {
        return Err(Error::BadVersion("bitmap", version));
    }
    need(p, *at, 8)?;
    let width = u32_at(p, *at);
    let height = u32_at(p, *at + 4);
    *at += 8;
    let mut pixels = Vec::new();
    let area = width as u64 * height as u64;
    if area > 0 {
        need(p, *at, 4)?;
        let len = u32_at(p, *at) as usize;
        *at += 4;
        need(p, *at, len)?;
        pixels.extend_from_slice(&p[*at..*at + len]);
        *at += len;
    }
    Ok(Bitmap {
        width,
        height,
        pixels,
    })
}

pub(crate) fn read_mask(p: &[u8], at: &mut usize) -> Result<Mask, Error> {
    need(p, *at, 4)?;
    let version = u32_at(p, *at);
    *at += 4;
    if version != SPRITE_VERSION {
        return Err(Error::BadVersion("mask", version));
    }
    need(p, *at, 24)?;
    let width = u32_at(p, *at);
    let height = u32_at(p, *at + 4);
    // The four bbox edges are the runner's Integers (docs/decode-parity.md).
    let left = u32_at(p, *at + 8) as i32;
    let right = u32_at(p, *at + 12) as i32;
    let bottom = u32_at(p, *at + 16) as i32;
    let top = u32_at(p, *at + 20) as i32;
    *at += 24;
    let n = width as u64 * height as u64;
    let bytes = n.saturating_mul(4);
    if bytes > usize::MAX as u64 {
        return Err(Error::Length(bytes as usize, p.len()));
    }
    need(p, *at, bytes as usize)?;
    let pixels: Vec<u8> = p[*at..*at + bytes as usize]
        .chunks_exact(4)
        .map(|c| (u32::from_le_bytes([c[0], c[1], c[2], c[3]]) != 0) as u8)
        .collect();
    *at += bytes as usize;
    Ok(Mask {
        width,
        height,
        left,
        right,
        bottom,
        top,
        pixels,
    })
}

/// Read a named record as a sprite, requiring the whole payload to be consumed.
pub fn read(decoded: &Decoded) -> Result<Sprite, Error> {
    let name = decoded.name.as_ref().ok_or(Error::MissingName("sprite"))?;
    let p = &decoded.payload;
    need(p, 0, 16)?;
    let version = u32_at(p, 0);
    if version != SPRITE_VERSION {
        return Err(Error::BadVersion("sprite", version));
    }
    // The origins are the runner's Integers (one of the 907 records is
    // negative); sign-extend rather than reinterpreting.
    let origin = (u32_at(p, 4) as i32, u32_at(p, 8) as i32);
    let count = u32_at(p, 12) as usize;
    let mut at = 16;
    if count > 1_000_000 {
        return Err(Error::Length(count, p.len()));
    }
    let mut frames = Vec::with_capacity(count.min(256));
    for _ in 0..count {
        frames.push(read_bitmap(p, &mut at)?);
    }
    // FUN_004813b8 reads four bytes and returns `0 < value`; the class keeps
    // the result in a one-byte field, but the stream is four bytes wide.
    need(p, at, 4)?;
    let transparent = u32_at(p, at) != 0;
    at += 4;
    let mut masks = Vec::new();
    if count > 0 {
        let masks_wanted = if transparent { count } else { 1 };
        for _ in 0..masks_wanted {
            masks.push(read_mask(p, &mut at)?);
        }
    }
    if at != p.len() {
        return Err(Error::Length(p.len(), at));
    }
    Ok(Sprite {
        name: latin1(name),
        origin,
        frames,
        transparent,
        masks,
    })
}
