//! Room records, read order from `FUN_004adf44` (version 0x21d).
//!
//! ```text
//! version 0x21d
//! caption str, width u32, height u32, speed u32, bool, u32, bool, creation_code str
//! view_count u32, views: bool, bool, u32, u32, u32, bool, bool, u32, u32, bool (40 bytes)
//! bool
//! background_count u32, backgrounds: bool + 13 u32 (56 bytes)
//! instance_count u32, instances: 4 u32 + name str
//! tile_count u32, tiles: 9 u32 (36 bytes)
//! ```
//!
//! Several field meanings are not settled by the loader (it stores them in slots
//! it also computes), so views, background layers and tiles keep their raw
//! integers instead of inventing names.

use crate::container::Error;
use crate::stream::{latin1, need, u32_at, Decoded};

pub const ROOM_VERSION: u32 = 0x21d;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View(pub [u32; 10]);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackgroundLayer {
    pub enabled: bool,
    pub fields: [u32; 13],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instance {
    /// x, y, object index, and one field whose meaning is not settled.
    pub fields: [u32; 4],
    /// The instance's creation name, usually empty.
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile(pub [u32; 9]);

#[derive(Debug, Clone)]
pub struct Room {
    pub name: String,
    pub caption: String,
    pub width: u32,
    pub height: u32,
    pub speed: u32,
    pub flag14: bool,
    /// 0xC0C0C0 in Monkey Cage: the clear colour.
    pub colour: u32,
    pub flag1c: bool,
    pub creation_code: String,
    pub views: Vec<View>,
    pub draw_views: bool,
    pub background_layers: Vec<BackgroundLayer>,
    pub instances: Vec<Instance>,
    pub tiles: Vec<Tile>,
}

fn take_str(p: &[u8], at: &mut usize) -> Result<String, Error> {
    need(p, *at, 4)?;
    let n = u32_at(p, *at) as usize;
    *at += 4;
    need(p, *at, n)?;
    let s = latin1(&p[*at..*at + n]);
    *at += n;
    Ok(s)
}

fn take_u32(p: &[u8], at: &mut usize) -> Result<u32, Error> {
    need(p, *at, 4)?;
    let v = u32_at(p, *at);
    *at += 4;
    Ok(v)
}

fn take_bool(p: &[u8], at: &mut usize) -> Result<bool, Error> {
    Ok(take_u32(p, at)? != 0)
}

fn take_count(p: &[u8], at: &mut usize) -> Result<usize, Error> {
    let n = take_u32(p, at)? as usize;
    if n > 1_000_000 {
        return Err(Error::Length(n, p.len()));
    }
    Ok(n)
}

/// Read a named record as a room, requiring exact consumption.
pub fn read(decoded: &Decoded) -> Result<Room, Error> {
    let name = decoded.name.as_ref().ok_or(Error::MissingName("room"))?;
    let p = &decoded.payload;
    need(p, 0, 4)?;
    let version = u32_at(p, 0);
    if version != ROOM_VERSION {
        return Err(Error::BadVersion("room", version));
    }
    let mut at = 4;
    let caption = take_str(p, &mut at)?;
    let width = take_u32(p, &mut at)?;
    let height = take_u32(p, &mut at)?;
    let speed = take_u32(p, &mut at)?;
    let flag14 = take_bool(p, &mut at)?;
    let colour = take_u32(p, &mut at)?;
    let flag1c = take_bool(p, &mut at)?;
    let creation_code = take_str(p, &mut at)?;

    let view_count = take_count(p, &mut at)?;
    let mut views = Vec::with_capacity(view_count.min(64));
    for _ in 0..view_count {
        let mut slots = [0u32; 10];
        // Two bools, three u32, two bools, two u32 and one bool, in that order.
        for (i, slot) in slots.iter_mut().enumerate() {
            // The loader stores booleans as 0/1 in dwords, so the raw dword is
            // exactly what the class holds.
            *slot = take_u32(p, &mut at)?;
            let _ = i;
        }
        views.push(View(slots));
    }
    let draw_views = take_bool(p, &mut at)?;

    let bg_count = take_count(p, &mut at)?;
    let mut background_layers = Vec::with_capacity(bg_count.min(64));
    for _ in 0..bg_count {
        let enabled = take_bool(p, &mut at)?;
        let mut fields = [0u32; 13];
        for f in fields.iter_mut() {
            *f = take_u32(p, &mut at)?;
        }
        background_layers.push(BackgroundLayer { enabled, fields });
    }

    let instance_count = take_count(p, &mut at)?;
    let mut instances = Vec::with_capacity(instance_count.min(4096));
    for _ in 0..instance_count {
        let mut fields = [0u32; 4];
        for f in fields.iter_mut() {
            *f = take_u32(p, &mut at)?;
        }
        let name = take_str(p, &mut at)?;
        instances.push(Instance { fields, name });
    }

    let tile_count = take_count(p, &mut at)?;
    let mut tiles = Vec::with_capacity(tile_count.min(65536));
    for _ in 0..tile_count {
        let mut t = [0u32; 9];
        for f in t.iter_mut() {
            *f = take_u32(p, &mut at)?;
        }
        tiles.push(Tile(t));
    }

    if at != p.len() {
        return Err(Error::Length(p.len(), at));
    }
    Ok(Room {
        name: latin1(name),
        caption,
        width,
        height,
        speed,
        flag14,
        colour,
        flag1c,
        creation_code,
        views,
        draw_views,
        background_layers,
        instances,
        tiles,
    })
}
