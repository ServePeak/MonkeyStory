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
//!
//! That byte identity is only the all-empty layout. `FUN_00525b44` follows the
//! globals list with the length of the global bool-flags array
//! (`DAT_006d2a6c`) and one flag byte per entry, and `FUN_004a8bc4` writes
//! each value as a tagged record (kind dword, double, string). The room
//! section (`FUN_004e5b10` row 12) is a room count followed by an occupied
//! bool and the full room dump (`FUN_004aea0c`: 0x21c, dimensions, 8
//! backgrounds, 8 tiles, instances) per loaded room. This writer instead uses
//! its own (id, double) globals, a name-keyed extension, and a flat instance
//! list in the flag-count/room-count slots. With no globals, no flags and no
//! rooms those slots are all zero, which is why the twin fixture matches;
//! `crates/gmrt/tests/msav_bytes.rs` therefore pins the empty state only.

use std::path::Path;

/// The save container magic (`0x21c`), written by the runner's saver.
pub const MAGIC: u32 = 0x21c;
/// The port's named-globals extension. The original MSAV globals block stores
/// compiler variable ids, which this runtime does not assign; the extension
/// after the original trailing dwords carries the names so a save made here
/// restores the game's globals too. A save with none stays byte-identical to
/// the twin fixture.
const NAMED_GLOBALS_MAGIC: u32 = 0x4D53_474C; // "MSGL"
/// Second port extension: the runner's built-in per-instance fields, which
/// `FUN_004ab990` writes before the user variables. An empty extension keeps
/// older files (and the twin's byte fixture) unchanged.
const INSTANCE_STATE_MAGIC: u32 = 0x4D53_494E; // "MSIN"
/// Third port extension: the runner's Value type tag. The runner writes a
/// dword tag (0 real, 1 string) before each value (FUN_004a8bc4); the port's
/// original layout infers the type from whether the string is empty, which
/// turns an empty string into a real on load. This extension records the
/// indices of empty strings so they come back as `Str("")`.
const VALUE_TYPES_MAGIC: u32 = 0x4D53_5654; // "MSVT"

/// The built-in instance state the runner persists in a save. The port used
/// to restore only x/y and user variables, then actively zeroed motion, the
/// sprite, the animation phase and every alarm — a timed buff or attack chain
/// armed before saving never fired after loading.
#[derive(Debug, Clone, PartialEq)]
pub struct InstanceState {
    pub sprite_index: i32,
    pub image_index: f64,
    pub image_speed: f64,
    pub image_xscale: f64,
    pub image_yscale: f64,
    pub angle: f64,
    pub depth: f64,
    pub xstart: f64,
    pub ystart: f64,
    pub xprevious: f64,
    pub yprevious: f64,
    pub hspeed: f64,
    pub vspeed: f64,
    pub last_direction: f64,
    pub gravity: f64,
    pub gravity_direction: f64,
    pub friction: f64,
    pub visible: bool,
    pub solid: bool,
    pub persistent: bool,
    pub alarms: [i32; crate::instance::ALARM_COUNT],
}

/// What a save holds.
/// One saved instance: `(object slot, x, y, [(name, value, text)])`.
pub type SavedInstance = (usize, f64, f64, Vec<(String, f64, String)>);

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
    pub instances: Vec<SavedInstance>,
    /// Globals by name, in the port's extension after the original trailing
    /// dwords. The numeric `globals` list above cannot name a variable that is
    /// not a resource slot; this one can. Empty saves omit the extension, so
    /// the twin's byte comparison still holds.
    pub named_globals: Vec<(String, f64, String)>,
    /// Built-in fields, parallel to `instances`. Empty for hand-built saves.
    pub instance_state: Vec<InstanceState>,
    /// Indices into `named_globals` whose value is a string with empty text.
    pub string_globals: Vec<usize>,
    /// `(instance index, var index)` pairs whose value is an empty string.
    pub string_vars: Vec<(usize, usize)>,
}

/// Serialise a save to bytes (the exact bytes `write` puts on disk).
/// The web shell holds these in IndexedDB; the format is unchanged.
pub fn to_bytes(save: &Save) -> Vec<u8> {
    let mut out = Vec::new();
    encode_into(&mut out, save);
    out
}

/// Parse bytes produced by `to_bytes`/`write`. `None` for anything that
/// is not a save, matching `read`'s contract.
pub fn from_bytes(bytes: &[u8]) -> Option<Save> {
    decode(bytes)
}

/// Write a save. The format is little-endian and length-prefixed, which is what
/// the runner's stream writer does.
pub fn write(path: &Path, save: &Save) -> std::io::Result<()> {
    let mut out = Vec::new();
    encode_into(&mut out, save);
    write_bytes(path, &out)
}

fn encode_into(out: &mut Vec<u8>, save: &Save) {
    out.extend_from_slice(&MAGIC.to_le_bytes());
    // Field 2: the game's registration id as a dword — the runner's
    // own header, not a serial string (subsystem-io.md row 2).
    out.extend_from_slice(&save.game_id.to_le_bytes());
    out.extend_from_slice(&save.room.to_le_bytes());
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
            put_str(out, name);
            out.extend_from_slice(&value.to_le_bytes());
            put_str(out, text);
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
            put_str(out, name);
            out.extend_from_slice(&value.to_le_bytes());
            put_str(out, text);
        }
    }
    if !save.instance_state.is_empty() {
        out.extend_from_slice(&INSTANCE_STATE_MAGIC.to_le_bytes());
        out.extend_from_slice(&(save.instance_state.len() as u32).to_le_bytes());
        for s in &save.instance_state {
            out.extend_from_slice(&s.sprite_index.to_le_bytes());
            for v in [
                s.image_index,
                s.image_speed,
                s.image_xscale,
                s.image_yscale,
                s.angle,
                s.depth,
                s.xstart,
                s.ystart,
                s.xprevious,
                s.yprevious,
                s.hspeed,
                s.vspeed,
                s.last_direction,
                s.gravity,
                s.gravity_direction,
                s.friction,
            ] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            for flag in [s.visible, s.solid, s.persistent] {
                out.extend_from_slice(&(flag as u32).to_le_bytes());
            }
            for alarm in s.alarms {
                out.extend_from_slice(&alarm.to_le_bytes());
            }
        }
    }
    // The runner's Value tag is absent from the original layout (an empty
    // string is indistinguishable from a real there). Record just the empty
    // strings in a trailing extension; older saves without it keep their old
    // behaviour, and a non-empty string is already typed by its text.
    if !save.string_globals.is_empty() || !save.string_vars.is_empty() {
        out.extend_from_slice(&VALUE_TYPES_MAGIC.to_le_bytes());
        out.extend_from_slice(&(save.string_globals.len() as u32).to_le_bytes());
        for &i in &save.string_globals {
            out.extend_from_slice(&(i as u32).to_le_bytes());
        }
        out.extend_from_slice(&(save.string_vars.len() as u32).to_le_bytes());
        for &(i, j) in &save.string_vars {
            out.extend_from_slice(&(i as u32).to_le_bytes());
            out.extend_from_slice(&(j as u32).to_le_bytes());
        }
    }
}

/// Persist `bytes` at `path`. Native: a real file. Wasm: an in-memory
/// map the web shell mirrors into IndexedDB (the browser has no fs).
fn write_bytes(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    #[cfg(target_arch = "wasm32")]
    {
        mem_files()
            .lock()
            .unwrap()
            .insert(path.to_string_lossy().into_owned(), bytes.to_vec());
        Ok(())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, bytes)
    }
}

/// Read save bytes at `path`, if any. Native: `read`'s file semantics
/// (missing file/dir → `Ok(None)`). Wasm: the in-memory map.
fn read_bytes(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    #[cfg(target_arch = "wasm32")]
    {
        Ok(mem_files()
            .lock()
            .unwrap()
            .get(path.to_string_lossy().as_ref())
            .cloned())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::io::Read as _;
        let mut f = match std::fs::File::open(path) {
            Ok(f) => f,
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::IsADirectory
                ) =>
            {
                return Ok(None);
            }
            Err(e) => return Err(e),
        };
        let mut bytes = Vec::new();
        f.read_to_end(&mut bytes)?;
        Ok(Some(bytes))
    }
}

#[cfg(target_arch = "wasm32")]
fn mem_files() -> &'static std::sync::Mutex<std::collections::HashMap<String, Vec<u8>>> {
    static FILES: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashMap<String, Vec<u8>>>,
    > = std::sync::OnceLock::new();
    FILES.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

/// Web shell hooks: mirror the in-memory save files in/out of IndexedDB.
#[cfg(target_arch = "wasm32")]
pub fn mem_snapshot() -> Vec<(String, Vec<u8>)> {
    mem_files()
        .lock()
        .unwrap()
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}
#[cfg(target_arch = "wasm32")]
pub fn mem_restore(files: Vec<(String, Vec<u8>)>) {
    *mem_files().lock().unwrap() = files.into_iter().collect();
}

/// Read a save back, rejecting anything that is not one.
pub fn read(path: &Path) -> std::io::Result<Option<Save>> {
    let Some(bytes) = read_bytes(path)? else {
        return Ok(None);
    };
    Ok(decode(&bytes))
}

/// Read up to `count` `(name, value, text)` variable triples, stopping at
/// the first short read. Shared by the instance-variable and named-global
/// blocks, which have identical layouts.
fn read_var_triples(
    count: usize,
    f64_at: &mut dyn FnMut(&mut usize) -> Option<f64>,
    str_at: &mut dyn FnMut(&mut usize) -> Option<String>,
    at: &mut usize,
) -> Vec<(String, f64, String)> {
    let mut triples = Vec::new();
    for _ in 0..count.min(1_000_000) {
        let (Some(name), Some(value), Some(text)) = (str_at(at), f64_at(at), str_at(at)) else {
            break;
        };
        triples.push((name, value, text));
    }
    triples
}

fn decode(bytes: &[u8]) -> Option<Save> {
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
        return None;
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
        return None; // not a globals block: not this format
    }
    if u32_at(&mut at) != Some(0x1b8) {
        return None;
    }
    let globals_count = u32_at(&mut at).unwrap_or(0) as usize;
    let mut globals = Vec::new();
    for _ in 0..globals_count.min(1_000_000) {
        let (Some(id), Some(value)) = (u32_at(&mut at), f64_at(&mut at)) else {
            break;
        };
        globals.push((id, value));
    }
    // The room count (FUN_004e5c53's dword) rides before the instances.
    let room_count = u32_at(&mut at).unwrap_or(0);
    let count = u32_at(&mut at).unwrap_or(0) as usize;
    let mut instances = Vec::new();
    for _ in 0..count.min(1_000_000) {
        let (Some(object), Some(x), Some(y), Some(n)) = (
            u32_at(&mut at),
            f64_at(&mut at),
            f64_at(&mut at),
            u32_at(&mut at),
        ) else {
            break;
        };
        let vars = read_var_triples(n as usize, &mut |a| f64_at(a), &mut |a| str_at(a), &mut at);
        instances.push((object as usize, x, y, vars));
    }
    // The writer's trailing dwords (FUN_004e5c9a): keep them rather than
    // inventing constants, so a read/write round trip is byte stable.
    let trailing = [
        u32_at(&mut at).unwrap_or(777),
        u32_at(&mut at).unwrap_or(888),
    ];
    let mut named_globals = Vec::new();
    if bytes
        .get(at..at + 4)
        .and_then(|b| b.try_into().ok())
        .map(u32::from_le_bytes)
        == Some(NAMED_GLOBALS_MAGIC)
    {
        at += 4;
        let count = u32_at(&mut at).unwrap_or(0) as usize;
        named_globals = read_var_triples(count, &mut |a| f64_at(a), &mut |a| str_at(a), &mut at);
    }
    let mut instance_state = Vec::new();
    if bytes
        .get(at..at + 4)
        .and_then(|b| b.try_into().ok())
        .map(u32::from_le_bytes)
        == Some(INSTANCE_STATE_MAGIC)
    {
        at += 4;
        let count = u32_at(&mut at).unwrap_or(0) as usize;
        for _ in 0..count.min(1_000_000) {
            let Some(sprite_index) = u32_at(&mut at).map(|v| v as i32) else {
                break;
            };
            let mut values = [0.0f64; 16];
            let mut complete = true;
            for v in &mut values {
                match f64_at(&mut at) {
                    Some(n) => *v = n,
                    None => {
                        complete = false;
                        break;
                    }
                }
            }
            if !complete {
                break;
            }
            let Some(flags) = (0..3).map(|_| u32_at(&mut at)).collect::<Option<Vec<_>>>() else {
                break;
            };
            let mut alarms = [0i32; crate::instance::ALARM_COUNT];
            let mut complete = true;
            for alarm in &mut alarms {
                match u32_at(&mut at) {
                    Some(n) => *alarm = n as i32,
                    None => {
                        complete = false;
                        break;
                    }
                }
            }
            if !complete {
                break;
            }
            instance_state.push(InstanceState {
                sprite_index,
                image_index: values[0],
                image_speed: values[1],
                image_xscale: values[2],
                image_yscale: values[3],
                angle: values[4],
                depth: values[5],
                xstart: values[6],
                ystart: values[7],
                xprevious: values[8],
                yprevious: values[9],
                hspeed: values[10],
                vspeed: values[11],
                last_direction: values[12],
                gravity: values[13],
                gravity_direction: values[14],
                friction: values[15],
                visible: flags[0] != 0,
                solid: flags[1] != 0,
                persistent: flags[2] != 0,
                alarms,
            });
        }
    }
    let mut string_globals = Vec::new();
    let mut string_vars = Vec::new();
    if bytes
        .get(at..at + 4)
        .and_then(|b| b.try_into().ok())
        .map(u32::from_le_bytes)
        == Some(VALUE_TYPES_MAGIC)
    {
        at += 4;
        let n = u32_at(&mut at).unwrap_or(0) as usize;
        for _ in 0..n.min(1_000_000) {
            if let Some(i) = u32_at(&mut at) {
                string_globals.push(i as usize);
            }
        }
        let n = u32_at(&mut at).unwrap_or(0) as usize;
        for _ in 0..n.min(1_000_000) {
            let (Some(i), Some(j)) = (u32_at(&mut at), u32_at(&mut at)) else {
                break;
            };
            string_vars.push((i as usize, j as usize));
        }
    }
    Some(Save {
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
        instance_state,
        string_globals,
        string_vars,
    })
}

fn put_str(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u32).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

#[cfg(test)]
mod bytes_tests {
    use super::*;

    fn sample() -> Save {
        Save {
            game_id: 7,
            room: 0,
            transition: 0,
            score: 12.0,
            lives: 3.0,
            health: 100.0,
            frame: 42,
            globals: vec![(1, 2.5)],
            trailing: [777, 888],
            room_count: 1,
            instances: vec![(5, 10.0, 20.0, vec![("hp".into(), 9.0, String::new())])],
            named_globals: vec![("hero".into(), 0.0, "sam".into())],
            instance_state: Vec::new(),
            string_globals: Vec::new(),
            string_vars: Vec::new(),
        }
    }

    #[test]
    fn to_bytes_from_bytes_round_trip() {
        let save = sample();
        let bytes = to_bytes(&save);
        let back = from_bytes(&bytes).expect("decodes");
        assert_eq!(back.room, save.room);
        assert_eq!(back.score, save.score);
        assert_eq!(back.instances, save.instances);
        assert_eq!(back.named_globals, save.named_globals);
    }
}
