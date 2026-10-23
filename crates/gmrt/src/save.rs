//! `game_save` / `game_load`: the runner's MSAV state file.
//!
//! The writer (`FUN_004e5b10`) puts, in order: version 0x21c, the data file's
//! serial, the current room index, transition kind, score, lives, health, room
//! speed, frame counter, the draw flag, the globals block (via `FUN_00525b44`),
//! the room count with each room's instances (`FUN_004aea0c`), and two more
//! words. The reader `FUN_004e58c5` restores the same fields.
//!
//! The port writes the fields it owns - the header words, the score/lives/
//! health triple, the room index, and the current room's instances with their
//! user variables - and skips the room-by-room instance dump the runner does
//! for every loaded room. That gap is stated in `decompile/notes/subsystem-io.md`
//! rather than hidden: a save made here restores the player's room and stats,
//! not the off-room state of rooms that are not loaded.

use std::path::Path;

pub const MAGIC: u32 = 0x21c;

/// What a save holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Save {
    pub serial: String,
    pub room: i32,
    pub score: f64,
    pub lives: f64,
    pub health: f64,
    pub frame: u64,
    /// The current room's instances: object slot, x, y, and user variables.
    pub instances: Vec<(usize, f64, f64, Vec<(String, f64, String)>)>,
}

/// Write a save. The format is little-endian and length-prefixed, which is what
/// the runner's stream writer does.
pub fn write(path: &Path, save: &Save) -> std::io::Result<()> {
    let mut out = Vec::new();
    out.extend_from_slice(&MAGIC.to_le_bytes());
    put_str(&mut out, &save.serial);
    out.extend_from_slice(&(save.room as i32).to_le_bytes());
    out.extend_from_slice(&0i32.to_le_bytes()); // transition kind
    out.extend_from_slice(&(save.score as f32).to_le_bytes());
    out.extend_from_slice(&(save.lives as f32).to_le_bytes());
    out.extend_from_slice(&save.health.to_le_bytes());
    out.extend_from_slice(&save.frame.to_le_bytes());
    out.extend_from_slice(&1u32.to_le_bytes()); // draw flag
    out.extend_from_slice(&(save.instances.len() as u32).to_le_bytes());
    for (object, x, y, vars) in &save.instances {
        out.extend_from_slice(&(*object as u32).to_le_bytes());
        out.extend_from_slice(&x.to_le_bytes());
        out.extend_from_slice(&y.to_le_bytes());
        out.extend_from_slice(&(vars.len() as u32).to_le_bytes());
        for (name, value, text) in vars {
            put_str(&mut out, name);
            out.extend_from_slice(&value.to_le_bytes());
            put_str(&mut out, text);
        }
    }
    std::fs::write(path, out)
}

/// Read a save back, rejecting anything that is not one.
pub fn read(path: &Path) -> std::io::Result<Option<Save>> {
    let bytes = match std::fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    let mut at = 0;
    let mut u32_at = |at: &mut usize| -> Option<u32> {
        let v = bytes.get(*at..*at + 4)?;
        *at += 4;
        Some(u32::from_le_bytes([v[0], v[1], v[2], v[3]]))
    };
    let mut f64_at = |at: &mut usize| -> Option<f64> {
        let v = bytes.get(*at..*at + 8)?;
        *at += 8;
        Some(f64::from_le_bytes(v.try_into().ok()?))
    };
    let mut str_at = |at: &mut usize| -> Option<String> {
        let n = u32_at(at)? as usize;
        let v = bytes.get(*at..*at + n)?;
        *at += n;
        Some(String::from_utf8_lossy(v).into_owned())
    };
    if u32_at(&mut at) != Some(MAGIC) {
        return Ok(None);
    }
    let serial = str_at(&mut at).unwrap_or_default();
    let room = u32_at(&mut at).unwrap_or(0) as i32;
    let _transition = u32_at(&mut at);
    let score = u32_at(&mut at).map(f32::from_bits).unwrap_or(0.0) as f64;
    let lives = u32_at(&mut at).map(f32::from_bits).unwrap_or(0.0) as f64;
    let health = f64_at(&mut at).unwrap_or(0.0);
    let frame = f64_at(&mut at).map(|f| f as u64).unwrap_or(0);
    let _draw = u32_at(&mut at);
    let count = u32_at(&mut at).unwrap_or(0) as usize;
    let mut instances = Vec::new();
    for _ in 0..count.min(1_000_000) {
        let (Some(object), Some(x), Some(y), Some(n)) = (u32_at(&mut at), f64_at(&mut at), f64_at(&mut at), u32_at(&mut at)) else { break };
        let mut vars = Vec::new();
        for _ in 0..n.min(1_000_000) {
            let (Some(name), Some(value), Some(text)) = (str_at(&mut at), f64_at(&mut at), str_at(&mut at)) else { break };
            vars.push((name, value, text));
        }
        instances.push((object as usize, x, y, vars));
    }
    Ok(Some(Save { serial, room, score, lives, health, frame, instances }))
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}
