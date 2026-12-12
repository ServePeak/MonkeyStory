//! Room records, read order from `FUN_004adf44` (version 0x21d).
//!
//! ```text
//! version 0x21d
//! caption str, width u32, height u32, speed u32, bool, u32, bool, creation_code str
//! background_count u32, layers: enabled, foreground, index, x, y, tile_h,
//!                               tile_v, hspeed, vspeed, stretch (10 x u32)
//! views_enabled u32
//! view_count u32, views: visible + xview, yview, wview, hview, xport, yport,
//!                         wport, hport, hborder, vborder, hspeed, vspeed,
//!                         object (13 x u32)
//! instance_count u32, instances: 4 u32 + name str
//! tile_count u32, tiles: 9 u32 (36 bytes)
//! ```
//!
//! The loader is `FUN_004adf44`; `room_set_view` at `0x0057045c` writes the
//! same field order into the same slots, which is what names the view block.

use crate::container::Error;
use crate::stream::{latin1, need, u32_at, Decoded};

/// The room record version this reader implements.
pub const ROOM_VERSION: u32 = 0x21d;

/// One of a room's eight background layers, in the order `CRoom` stores them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackgroundLayer {
    pub enabled: bool,
    pub foreground: bool,
    pub background: u32,
    pub x: i32,
    pub y: i32,
    pub tile_h: bool,
    pub tile_v: bool,
    pub hspeed: i32,
    pub vspeed: i32,
    /// The tenth field. It is 0 in every room of this game; the loader scales
    /// the layer by the room/resource aspect when it is set.
    pub stretch: bool,
}

/// One of a room's eight views, field for field with `room_set_view`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View {
    pub visible: bool,
    pub xview: i32,
    pub yview: i32,
    pub wview: i32,
    pub hview: i32,
    pub xport: i32,
    pub yport: i32,
    pub wport: i32,
    pub hport: i32,
    pub hborder: i32,
    pub vborder: i32,
    pub hspeed: i32,
    pub vspeed: i32,
    pub object: i32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instance {
    /// x, y (both signed: the runner's FUN_004ab45c widens them with the
    /// x86 `fild` sign-extended int→double conversion into the CInstance
    /// +0x50/+0x58 doubles — 15,687 of 42,947 records are negative),
    /// the object index, and one field whose meaning is not settled.
    pub fields: [i32; 4],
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
    pub backgrounds: Vec<BackgroundLayer>,
    pub views_enabled: bool,
    pub views: Vec<View>,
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

    let bg_count = take_count(p, &mut at)?;
    let mut backgrounds = Vec::with_capacity(bg_count.min(64));
    for _ in 0..bg_count {
        let enabled = take_bool(p, &mut at)?;
        let foreground = take_bool(p, &mut at)?;
        let background = take_u32(p, &mut at)?;
        let x = take_u32(p, &mut at)? as i32;
        let y = take_u32(p, &mut at)? as i32;
        let tile_h = take_bool(p, &mut at)?;
        let tile_v = take_bool(p, &mut at)?;
        let hspeed = take_u32(p, &mut at)? as i32;
        let vspeed = take_u32(p, &mut at)? as i32;
        let stretch = take_bool(p, &mut at)?;
        backgrounds.push(BackgroundLayer {
            enabled,
            foreground,
            background,
            x,
            y,
            tile_h,
            tile_v,
            hspeed,
            vspeed,
            stretch,
        });
    }
    let views_enabled = take_bool(p, &mut at)?;

    let view_count = take_count(p, &mut at)?;
    let mut views = Vec::with_capacity(view_count.min(64));
    for _ in 0..view_count {
        views.push(View {
            visible: take_bool(p, &mut at)?,
            xview: take_u32(p, &mut at)? as i32,
            yview: take_u32(p, &mut at)? as i32,
            wview: take_u32(p, &mut at)? as i32,
            hview: take_u32(p, &mut at)? as i32,
            xport: take_u32(p, &mut at)? as i32,
            yport: take_u32(p, &mut at)? as i32,
            wport: take_u32(p, &mut at)? as i32,
            hport: take_u32(p, &mut at)? as i32,
            hborder: take_u32(p, &mut at)? as i32,
            vborder: take_u32(p, &mut at)? as i32,
            hspeed: take_u32(p, &mut at)? as i32,
            vspeed: take_u32(p, &mut at)? as i32,
            object: take_u32(p, &mut at)? as i32,
        });
    }

    let instance_count = take_count(p, &mut at)?;
    let mut instances = Vec::with_capacity(instance_count.min(4096));
    for _ in 0..instance_count {
        let mut raw = [0u32; 4];
        for f in raw.iter_mut() {
            *f = take_u32(p, &mut at)?;
        }
        // x and y are the runner's signed Integers (FUN_004ab45c widens them
        // with the x86 fild sign-extended int->double conversion into the
        // CInstance +0x50/+0x58 doubles). The object index and the unsettled
        // fourth dword stay bit-identical under `as i32` for every value the
        // data carries (all indices < 2^31).
        let fields = [raw[0] as i32, raw[1] as i32, raw[2] as i32, raw[3] as i32];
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
        backgrounds,
        views_enabled,
        views,
        instances,
        tiles,
    })
}
