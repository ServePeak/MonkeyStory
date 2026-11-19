//! `game_save` / `game_load`: the runner's MSAV state file.
//!
//! The writer (`FUN_004e5b10`) puts, in order, with these types: a dword
//! `0x21c`, a dword (the game's registration id), the room index as a dword, the
//! transition kind, **score and lives as dwords**, **health as a double**, a
//! dword the port does not interpret, the **frame counter as a dword**, the draw
//! flag as a bool, the globals block (`FUN_00525b44`), then the room count and
//! each loaded room's instances (`FUN_004aea0c`). The reader `FUN_004e58c5`
//! takes them back in the same order.
//!
//! The port writes fields 1-10 in the runner's own order and types: the
//! version dword, the registration id dword, the room index, the
//! transition kind, score and lives as dwords, health as a double, the
//! uninterpreted dword, the frame counter as a dword, and the draw
//! flag as a dword bool, the globals block, then the room count and this
//! room's instances. The current room's instances are written rather than every
//! loaded room's (`FUN_004aea0c` per room, behind a slot-occupied bool), which
//! is the same scope this runtime keeps live.
//!
//! The original globals block stores compiler variable ids, which this runtime
//! does not assign. Saves made here therefore append a named-globals extension
//! after the original trailing dwords; `World::apply_pending_load` uses it
//! together with the instance dump after the target room's Create/Room Start
//! events, so loading resumes the player's position, variables and globals
//! rather than only its room and three counters. Empty extension → the file is
//! still byte-identical to the twin fixture.

use std::path::Path;

pub const MAGIC: u32 = 0x21c;
/// The port's named-globals extension. The original MSAV globals block stores
/// compiler variable ids, which this runtime does not assign; the extension
/// after the original trailing dwords carries the names so a save made here
/// restores the game's globals too. A save with none stays byte-identical to
/// the twin fixture.
pub const NAMED_GLOBALS_MAGIC: u32 = 0x4D53_474C; // "MSGL"

/// What a save holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Save {
    /// The game's registration id: the runner writes this dword in the
    /// MSAV header (field 2) and the reader rejects a mismatch
    /// ("This is a save file for a different game!").
    pub game_id: u32,
    pub room: i32,
    /// The transition kind (FUN_004e5bd7's dword): the room-transition
    /// state the save carries.
    pub transition: i32,
    pub score: f64,
    pub lives: f64,
    pub health: f64,
    pub frame: u64,
    /// The globals block the writer emits between the draw flag and
    /// the room dump: magic 0x1b8, the globals' (id, value) pairs.
    pub globals: Vec<(u32, f64)>,
    /// The trailing dwords (FUN_004e5c9a/0058f4b8): the runner writes
    /// 777/888 after the room dump.
    pub trailing: [u32; 2],
    /// The room list's count (FUN_004e5c53's dword) — the twin harness's
    /// file carries 0 with no per-room dumps.
    pub room_count: u32,
    /// The current room's instances: object slot, x, y, and user variables.
    pub instances: Vec<(usize, f64, f64, Vec<(String, f64, String)>)>,
    /// Globals by name, in the port's extension after the original trailing
    /// dwords. The numeric `globals` list above cannot name a variable that is
    /// not a resource slot; this one can. Empty saves omit the extension, so
    /// the twin's byte comparison still holds.
    pub named_globals: Vec<(String, f64, String)>,
}

/// Write a save. The format is little-endian and length-prefixed, which is what
/// the runner's stream writer does.
pub fn write(path: &Path, save: &Save) -> std::io::Result<()> {
    let mut out = Vec::new();
    out.extend_from_slice(&MAGIC.to_le_bytes());
    // Field 2: the game's registration id as a dword — the runner's
    // own header, not a serial string (subsystem-io.md row 2).
    out.extend_from_slice(&save.game_id.to_le_bytes());
    out.extend_from_slice(&(save.room as i32).to_le_bytes());
    out.extend_from_slice(&save.transition.to_le_bytes());
    // Score and lives are dwords in the runner's writer; health is a double.
    out.extend_from_slice(&(save.score as i32).to_le_bytes());
    out.extend_from_slice(&(save.lives as i32).to_le_bytes());
    out.extend_from_slice(&save.health.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // the dword the runner writes, uninterpreted
    out.extend_from_slice(&(save.frame as u32).to_le_bytes());
    // The draw flag as a dword (FUN_004814a8's bool primitive, 4 bytes).
    out.extend_from_slice(&1u32.to_le_bytes());
    // The globals block (FUN_00525b44's layout): the magic 0x1b8, then
    // the count and per-global (id dword, value double). The runner's
    // reader FUN_00525ba4 takes them back in the same order.
    out.extend_from_slice(&700u32.to_le_bytes()); // FUN_00525b44's magic
    out.extend_from_slice(&0x1b8u32.to_le_bytes());
    out.extend_from_slice(&(save.globals.len() as u32).to_le_bytes());
    for (id, value) in &save.globals {
        out.extend_from_slice(&id.to_le_bytes());
        out.extend_from_slice(&value.to_le_bytes());
    }
    out.extend_from_slice(&save.room_count.to_le_bytes());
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
    // The trailing dwords (FUN_004e5c9a/0058f4b8).
    out.extend_from_slice(&save.trailing[0].to_le_bytes());
    out.extend_from_slice(&save.trailing[1].to_le_bytes());
    // Port extension: named globals after the original file's end. The
    // original reader stops at the trailing dwords, so this is invisible to
    // it; this reader uses it to restore `global.hprand` and friends.
    if !save.named_globals.is_empty() {
        out.extend_from_slice(&NAMED_GLOBALS_MAGIC.to_le_bytes());
        out.extend_from_slice(&(save.named_globals.len() as u32).to_le_bytes());
        for (name, value, text) in &save.named_globals {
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
        // A missing file, a directory, a name that is not one: none of them is
        // a save, and none of them is an error the game should see.
        Err(e) if matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::IsADirectory) => {
            return Ok(None)
        }
        Err(e) => return Err(e),
    };
    let mut at = 0;
    let u32_at = |at: &mut usize| -> Option<u32> {
        let v = bytes.get(*at..*at + 4)?;
        *at += 4;
        Some(u32::from_le_bytes([v[0], v[1], v[2], v[3]]))
    };
    let f64_at = |at: &mut usize| -> Option<f64> {
        let v = bytes.get(*at..*at + 8)?;
        *at += 8;
        Some(f64::from_le_bytes(v.try_into().ok()?))
    };
    let str_at = |at: &mut usize| -> Option<String> {
        let n = u32_at(at)? as usize;
        let v = bytes.get(*at..*at + n)?;
        *at += n;
        Some(String::from_utf8_lossy(v).into_owned())
    };
    if u32_at(&mut at) != Some(MAGIC) {
        return Ok(None);
    }
    let game_id = u32_at(&mut at).unwrap_or(0);
    let room = u32_at(&mut at).unwrap_or(0) as i32;
    let transition = u32_at(&mut at).unwrap_or(0) as i32;
    let score = u32_at(&mut at).unwrap_or(0) as i32 as f64;
    let lives = u32_at(&mut at).unwrap_or(0) as i32 as f64;
    let health = f64_at(&mut at).unwrap_or(0.0);
    let _unknown = u32_at(&mut at);
    let frame = u32_at(&mut at).unwrap_or(0) as u64;
    let _draw = u32_at(&mut at) != Some(0);
    // The globals block (FUN_00525b44's layout): the 700 magic, the
    // list's 0x1b8 magic, then the (id dword, value double) pairs.
    if u32_at(&mut at) != Some(700) {
        return Ok(None); // not a globals block: not this format
    }
    if u32_at(&mut at) != Some(0x1b8) {
        return Ok(None);
    }
    let globals_count = u32_at(&mut at).unwrap_or(0) as usize;
    let mut globals = Vec::new();
    for _ in 0..globals_count.min(1_000_000) {
        let (Some(id), Some(value)) = (u32_at(&mut at), f64_at(&mut at)) else { break };
        globals.push((id, value));
    }
    // The room count (FUN_004e5c53's dword) rides before the instances.
    let room_count = u32_at(&mut at).unwrap_or(0);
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
    // The writer's trailing dwords (FUN_004e5c9a): keep them rather than
    // inventing constants, so a read/write round trip is byte stable.
    let trailing = [
        u32_at(&mut at).unwrap_or(777),
        u32_at(&mut at).unwrap_or(888),
    ];
    let mut named_globals = Vec::new();
    if bytes.get(at..at + 4).and_then(|b| b.try_into().ok()).map(u32::from_le_bytes)
        == Some(NAMED_GLOBALS_MAGIC)
    {
        at += 4;
        let count = u32_at(&mut at).unwrap_or(0) as usize;
        for _ in 0..count.min(1_000_000) {
            let (Some(name), Some(value), Some(text)) = (str_at(&mut at), f64_at(&mut at), str_at(&mut at)) else { break };
            named_globals.push((name, value, text));
        }
    }
    Ok(Some(Save {
        game_id,
        room,
        score,
        lives,
        health,
        frame,
        globals,
        trailing,
        room_count,
        transition,
        instances,
        named_globals,
    }))
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}
