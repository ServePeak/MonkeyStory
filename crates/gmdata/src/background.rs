//! Background records: one bitmap and nothing else.
//!
//! File order from `FUN_004a79c8` / `FUN_004a7ad0`: `record_version(0x2c6)` then
//! a bitmap (`FUN_00488708`). The name prefix is part of the record and has
//! already been consumed by `Decoded`.

use crate::container::Error;
use crate::sprite::{read_bitmap, Bitmap};
use crate::stream::{latin1, need, u32_at, Decoded};

/// The background record version this reader implements.
pub const BACKGROUND_VERSION: u32 = 0x2c6;

#[derive(Debug, Clone)]
pub struct Background {
    pub name: String,
    pub bitmap: Bitmap,
}

/// Read a named record as a background, requiring exact consumption.
pub fn read(decoded: &Decoded) -> Result<Background, Error> {
    let name = decoded
        .name
        .as_ref()
        .ok_or(Error::MissingName("background"))?;
    let p = &decoded.payload;
    need(p, 0, 4)?;
    let version = u32_at(p, 0);
    if version != BACKGROUND_VERSION {
        return Err(Error::BadVersion("background", version));
    }
    let mut at = 4;
    let bitmap = read_bitmap(p, &mut at)?;
    if at != p.len() {
        return Err(Error::Length(p.len(), at));
    }
    Ok(Background {
        name: latin1(name),
        bitmap,
    })
}
