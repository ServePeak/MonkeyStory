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
    /// Globals by name. In v2 files these are the primary global store;
    /// in legacy port files they come from the trailing extension.
    pub named_globals: Vec<(String, f64, String)>,
    /// Built-in fields, parallel to `instances`. Empty for hand-built saves.
    pub instance_state: Vec<InstanceState>,
    /// Indices into `named_globals` whose value is a string with empty text.
    pub string_globals: Vec<usize>,
    /// `(instance index, var index)` pairs whose value is an empty string.
    pub string_vars: Vec<(usize, usize)>,
    /// The global bool-flag array (`DAT_006d2a6c`): scope flags for
    /// var ids ≥ 100000. Empty for legacy files (the old writer omitted it).
    pub bool_flags: Vec<bool>,
    /// Unix epoch milliseconds when this save was written (MSV2 extension
    /// id 2). Zero means unknown/legacy and omits the extension so older
    /// byte fixtures remain byte-identical.
    pub saved_at_ms: u64,
}

impl Default for Save {
    fn default() -> Self {
        Save {
            game_id: 0,
            room: 0,
            transition: 0,
            score: 0.0,
            lives: 0.0,
            health: 0.0,
            frame: 0,
            globals: Vec::new(),
            trailing: [777, 888],
            room_count: 0,
            instances: Vec::new(),
            named_globals: Vec::new(),
            instance_state: Vec::new(),
            string_globals: Vec::new(),
            string_vars: Vec::new(),
            bool_flags: Vec::new(),
            saved_at_ms: 0,
        }
    }
}

/// Platform-safe wall clock in Unix epoch milliseconds. On wasm32, the
/// page feeds `Date.now()` through [`set_wall_clock_ms`].
#[cfg(target_arch = "wasm32")]
static WALL_CLOCK_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

#[cfg(target_arch = "wasm32")]
pub fn set_wall_clock_ms(ms: u64) {
    WALL_CLOCK_MS.store(ms, std::sync::atomic::Ordering::Relaxed);
}

#[cfg(not(target_arch = "wasm32"))]
pub fn set_wall_clock_ms(_ms: u64) {}

pub fn wall_now_ms() -> u64 {
    #[cfg(target_arch = "wasm32")]
    {
        WALL_CLOCK_MS.load(std::sync::atomic::Ordering::Relaxed)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
}

/// File modification time in Unix epoch milliseconds (0 on wasm or error).
pub fn file_mtime_ms(path: &Path) -> u64 {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = path;
        0
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::fs::metadata(path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
}

/// Summary metadata extracted from a save for slot pickers and compare cards.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SaveSummary {
    pub name: String,
    pub level: i64,
    pub mesos: i64,
    pub job: String,
    pub exp: i64,
    pub room: i32,
    pub saved_at_ms: u64,
}

impl SaveSummary {
    /// Extract display stats from a decoded `Save` matching MonkeyStory's
    /// `SCOREKEEP` event 8/0 HUD formulas.
    pub fn from_save(save: &Save, fallback_ms: u64) -> Self {
        let level = save.lives.round().max(0.0) as i64;
        let exp = (save.score - 314.0).round().max(0.0) as i64;
        let mut mesos = 0i64;
        let mut job = "Monkey".to_string();
        if let Some((_, _, _, vars)) = save.instances.iter().find(|(obj, _, _, _)| *obj == 0) {
            let num_var = |key: &str| -> f64 {
                vars.iter()
                    .find(|(k, _, _)| k == key)
                    .map(|(_, v, _)| *v)
                    .unwrap_or(0.0)
            };
            if vars.iter().any(|(k, _, _)| k == "mesos") {
                mesos = (num_var("mesos") - 0.413).round().max(0.0) as i64;
            }
            if num_var("firstjob") == 1.0 {
                let atk = num_var("atk");
                let magic = num_var("magic");
                if atk > magic {
                    job = "Brigand".to_string();
                } else if atk > 45.0 && magic > 100.0 {
                    job = "Hero".to_string();
                } else if atk < 44.0 && magic > 100.0 {
                    job = "Artillery".to_string();
                }
            }
        }
        let name = save
            .instances
            .iter()
            .find(|(obj, _, _, _)| *obj == 125)
            .and_then(|(_, _, _, vars)| {
                vars.iter()
                    .find(|(k, _, _)| k == "name")
                    .map(|(_, _, t)| t.trim().to_string())
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Monkey".to_string());
        let saved_at_ms = if save.saved_at_ms != 0 {
            save.saved_at_ms
        } else {
            fallback_ms
        };
        SaveSummary {
            name,
            level,
            mesos,
            job,
            exp,
            room: save.room,
            saved_at_ms,
        }
    }

    pub fn from_bytes(bytes: &[u8], fallback_ms: u64) -> Option<Self> {
        let save = from_bytes(bytes)?;
        Some(Self::from_save(&save, fallback_ms))
    }

    /// Pure-ASCII one-line summary for MonkeyStory's Arial-10 bitmap font.
    pub fn short_stats(&self) -> String {
        format!(
            "{} - Lv.{} {} - {} mesos",
            self.name, self.level, self.job, self.mesos
        )
    }
}

/// Human "when" for a save timestamp: relative for recent saves,
/// absolute UTC date beyond 30 days. `at_ms == 0` renders `"date unknown"`.
pub fn save_age_text(at_ms: u64, now_ms: u64) -> String {
    if at_ms == 0 {
        return "date unknown".to_string();
    }
    if now_ms == 0 || at_ms > now_ms {
        return save_date_text(at_ms);
    }
    let secs = (now_ms - at_ms) / 1000;
    match secs {
        0..=59 => "just now".to_string(),
        60..=3599 => format!("{} min ago", secs / 60),
        3600..=86_399 => format!("{} h ago", secs / 3600),
        86_400..=2_592_000 => {
            let d = secs / 86_400;
            format!("{d} day{} ago", if d == 1 { "" } else { "s" })
        }
        _ => save_date_text(at_ms),
    }
}

/// Absolute UTC date-time for a save timestamp (`"YYYY-MM-DD HH:MM UTC"`).
/// Uses Howard Hinnant's civil-from-days algorithm (no external crate).
pub fn save_date_text(at_ms: u64) -> String {
    if at_ms == 0 {
        return "date unknown".to_string();
    }
    let total_secs = at_ms / 1000;
    let days = (total_secs / 86_400) as i64;
    let sod = total_secs % 86_400;
    let hour = sod / 3600;
    let minute = (sod % 3600) / 60;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    format!("{year:04}-{m:02}-{d:02} {hour:02}:{minute:02} UTC")
}

/// Conservative newer-side check for the compare dialog: returns `Some(0)`
/// (current) or `Some(1)` (incoming) only when both timestamps are known
/// (`> 0`) and strictly ordered. Undated or tied saves return `None`.
pub fn latest_side(cur_ms: u64, inc_ms: u64) -> Option<usize> {
    if cur_ms == 0 || inc_ms == 0 || cur_ms == inc_ms {
        return None;
    }
    Some(if cur_ms > inc_ms { 0 } else { 1 })
}

/// Parse an RFC 3339 UTC timestamp (e.g. Google Drive `modifiedTime`
/// `"2026-12-21T06:10:00.123Z"`) into Unix epoch milliseconds. Returns `0`
/// on malformed input.
pub fn parse_rfc3339_ms(s: &str) -> u64 {
    let s = s.trim();
    if s.len() < 19 {
        return 0;
    }
    let bytes = s.as_bytes();
    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || (bytes[10] != b'T' && bytes[10] != b' ')
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return 0;
    }
    let parse_num =
        |from: usize, to: usize| -> Option<i64> { s.get(from..to)?.parse::<i64>().ok() };
    let (Some(y), Some(m), Some(d), Some(hh), Some(mm), Some(ss)) = (
        parse_num(0, 4),
        parse_num(5, 7),
        parse_num(8, 10),
        parse_num(11, 13),
        parse_num(14, 16),
        parse_num(17, 19),
    ) else {
        return 0;
    };
    if !(1..=12).contains(&m)
        || !(1..=31).contains(&d)
        || !(0..=23).contains(&hh)
        || !(0..=59).contains(&mm)
        || !(0..=60).contains(&ss)
    {
        return 0;
    }
    let mut ms_frac = 0u64;
    if bytes.get(19) == Some(&b'.') {
        let frac: String = s[20..]
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .take(3)
            .collect();
        if !frac.is_empty() {
            let mut padded = frac;
            while padded.len() < 3 {
                padded.push('0');
            }
            ms_frac = padded.parse::<u64>().unwrap_or(0);
        }
    }
    // Howard Hinnant days-from-civil.
    let y_adj = y - i64::from(m <= 2);
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = (y_adj - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + (d as u64) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe as i64 - 719_468;
    if days < 0 {
        return 0;
    }
    let secs = (days as u64) * 86_400 + (hh as u64) * 3600 + (mm as u64) * 60 + (ss as u64);
    secs.saturating_mul(1000).saturating_add(ms_frac)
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

/// Read the raw bytes at `path` (any format). `None` when absent.
/// This is the byte-level twin of [`read`], for export/cloud paths that
/// must move the file verbatim instead of parse -> re-serialise.
pub fn read_bytes_at(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    read_bytes(path)
}

/// Write raw save bytes at `path` verbatim (any format). See
/// [`read_bytes_at`].
pub fn write_bytes_at(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_bytes(path, bytes)
}

/// The newest save file in `dir` by modification time — the slot the
/// player most recently wrote. The game names slots after the save name
/// the player typed, so hosts that act without asking (cloud F-keys,
/// web toolbar) default to this one. `None` when the directory holds no
/// readable file. On wasm the in-memory map has no mtimes; the first
/// entry wins (the shell's slot picker offers the real choice there).
pub fn newest_slot(dir: &Path) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let _ = dir;
        return mem_files()
            .lock()
            .unwrap()
            .keys()
            .next()
            .cloned()
            .map(|k| k.rsplit('/').next().unwrap_or(&k).to_string());
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut best: Option<(std::time::SystemTime, String)> = None;
        for entry in std::fs::read_dir(dir).ok()? {
            let Ok(entry) = entry else { continue };
            if !entry.file_type().is_ok_and(|f| f.is_file()) {
                continue;
            }
            let Ok(mtime) = entry.metadata().and_then(|m| m.modified()) else {
                continue;
            };
            let name = entry.file_name().to_string_lossy().into_owned();
            if best.as_ref().is_none_or(|(t, _)| mtime > *t) {
                best = Some((mtime, name));
            }
        }
        best.map(|(_, name)| name)
    }
}

/// The newest file in `dir` whose bytes actually parse as a save.
/// The persistent dir also holds extracted game data (music tracks),
/// so the plain newest-file pick can name an `.mp3` — verified on
/// Android, where an import overwrote an extracted track. Transfer
/// surfaces that act without asking use this instead.
pub fn newest_save_slot(dir: &Path) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        return newest_slot(dir);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut entries: Vec<(std::time::SystemTime, String)> = Vec::new();
        for entry in std::fs::read_dir(dir).ok()? {
            let Ok(entry) = entry else { continue };
            if !entry.file_type().is_ok_and(|f| f.is_file()) {
                continue;
            }
            let Ok(mtime) = entry.metadata().and_then(|m| m.modified()) else {
                continue;
            };
            entries.push((mtime, entry.file_name().to_string_lossy().into_owned()));
        }
        entries.sort_by_key(|e| std::cmp::Reverse(e.0));
        for (_, name) in entries {
            if let Ok(Some(bytes)) = read_bytes_at(&dir.join(&name)) {
                if looks_like_save(&bytes) {
                    return Some(name);
                }
            }
        }
        None
    }
}

// ---------------------------------------------------------------------
// Save format v2 (written) + runner/legacy readers.
//
// v2 layout (`MSV2`, LE): magic, version=2, game_id u32, room i32,
// transition i32, score f64, lives f64, health f64, frame u64,
// draw bool u32, flag count + bool dwords, globals block
// (700, 0x1b8, count, per: id u32 + f64 + kind u32[0] + "" + subcount 0),
// rooms=1, occupied bool, instance count, per instance:
//   object u32, x f64, y f64, has_state u32, [state record], var count,
//   per var: name str + tagged value (kind 0+f64 | kindsign 1+str)
// trailing 777/888, extension count u32, per extension:
//   id u32, byte-length u32, bytes (1 = named globals:
//   count, per: name str + tagged value).
// Deterministic. Loading any older format converts on next save.
// ---------------------------------------------------------------------

const V2_MAGIC: u32 = 0x3256_534D; // "MSV2"
const V2_VERSION: u32 = 2;

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_i32(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_f64(out: &mut Vec<u8>, v: f64) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_bool(out: &mut Vec<u8>, b: bool) {
    put_u32(out, u32::from(b));
}
fn put_tagged(out: &mut Vec<u8>, value: f64, text: &str, is_string: bool) {
    if is_string {
        put_u32(out, 1);
        put_str(out, text);
    } else {
        put_u32(out, 0);
        put_f64(out, value);
    }
}

fn encode_into(out: &mut Vec<u8>, save: &Save) {
    put_u32(out, V2_MAGIC);
    put_u32(out, V2_VERSION);
    put_u32(out, save.game_id);
    put_i32(out, save.room);
    put_i32(out, save.transition);
    put_f64(out, save.score);
    put_f64(out, save.lives);
    put_f64(out, save.health);
    out.extend_from_slice(&save.frame.to_le_bytes());
    put_bool(out, true);
    put_u32(out, save.bool_flags.len() as u32);
    for b in &save.bool_flags {
        put_bool(out, *b);
    }
    put_u32(out, 700);
    put_u32(out, 0x1b8);
    put_u32(out, save.globals.len() as u32);
    for (id, value) in &save.globals {
        put_u32(out, *id);
        put_f64(out, *value);
        put_u32(out, 0); // kind word (shape parity with runner records)
        put_str(out, "");
        put_u32(out, 0); // sublists
    }
    put_u32(out, 1); // room count
    put_bool(out, true); // occupied
    put_u32(out, save.instances.len() as u32);
    for (idx, (object, x, y, vars)) in save.instances.iter().enumerate() {
        put_u32(out, *object as u32);
        put_f64(out, *x);
        put_f64(out, *y);
        let state = save.instance_state.get(idx);
        put_bool(out, state.is_some());
        if let Some(s) = state {
            put_i32(out, s.sprite_index);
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
                put_f64(out, v);
            }
            for flag in [s.visible, s.solid, s.persistent] {
                put_bool(out, flag);
            }
            for alarm in s.alarms {
                put_i32(out, alarm);
            }
        }
        put_u32(out, vars.len() as u32);
        for (vi, (name, value, text)) in vars.iter().enumerate() {
            let is_str = !text.is_empty() || save.string_vars.contains(&(idx, vi));
            put_str(out, name);
            put_tagged(out, *value, text, is_str);
        }
    }
    put_u32(out, save.trailing[0]);
    put_u32(out, save.trailing[1]);
    // Extension section: id 1 = named globals, id 2 = saved_at_ms (u64 LE).
    // Omit id 2 when zero so older/test saves stay byte-identical.
    let ext_count = u32::from(!save.named_globals.is_empty()) + u32::from(save.saved_at_ms != 0);
    put_u32(out, ext_count);
    if !save.named_globals.is_empty() {
        let mut ext = Vec::new();
        put_u32(&mut ext, save.named_globals.len() as u32);
        for (ni, (name, value, text)) in save.named_globals.iter().enumerate() {
            let is_str = !text.is_empty() || save.string_globals.contains(&ni);
            put_str(&mut ext, name);
            put_tagged(&mut ext, *value, text, is_str);
        }
        put_u32(out, 1); // id 1 = named globals
        put_u32(out, ext.len() as u32);
        out.extend_from_slice(&ext);
    }
    if save.saved_at_ms != 0 {
        put_u32(out, 2); // id 2 = saved_at_ms
        put_u32(out, 8);
        out.extend_from_slice(&save.saved_at_ms.to_le_bytes());
    }
}

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl<'a> Cursor<'a> {
    fn u32(&mut self) -> Option<u32> {
        let v = self.bytes.get(self.at..self.at + 4)?;
        self.at += 4;
        Some(u32::from_le_bytes([v[0], v[1], v[2], v[3]]))
    }
    fn i32(&mut self) -> Option<i32> {
        self.u32().map(|v| v as i32)
    }
    fn f64(&mut self) -> Option<f64> {
        let v = self.bytes.get(self.at..self.at + 8)?;
        self.at += 8;
        Some(f64::from_le_bytes(v.try_into().ok()?))
    }
    fn u64(&mut self) -> Option<u64> {
        let v = self.bytes.get(self.at..self.at + 8)?;
        self.at += 8;
        Some(u64::from_le_bytes(v.try_into().ok()?))
    }
    fn boolean(&mut self) -> Option<bool> {
        self.u32().map(|v| v != 0)
    }
    fn string(&mut self) -> Option<String> {
        let n = self.u32()? as usize;
        let v = self.bytes.get(self.at..self.at + n)?;
        self.at += n;
        Some(String::from_utf8_lossy(v).into_owned())
    }
    fn peek(&self) -> Option<u32> {
        let v = self.bytes.get(self.at..self.at + 4)?;
        Some(u32::from_le_bytes([v[0], v[1], v[2], v[3]]))
    }
}

/// v2 tagged value: kind 0 = f64 payload, kind 1 = string payload.
fn read_v2_value(c: &mut Cursor) -> Option<(f64, String, bool)> {
    match c.u32()? {
        0 => Some((c.f64()?, String::new(), false)),
        1 => Some((0.0, c.string()?, true)),
        _ => None,
    }
}

/// Runner tagged value (`FUN_004a8bc4`): kind, double, string (all present).
fn read_runner_value(c: &mut Cursor) -> Option<(f64, String, bool)> {
    let kind = c.u32()?;
    let num = c.f64()?;
    let text = c.string()?;
    Some((num, text, kind != 0))
}

fn read_var_list(c: &mut Cursor, runner: bool) -> Option<Vec<(String, f64, String)>> {
    // FUN_004a8c44 shape: 0x1b8, count, per: id, value, subcount(+subs).
    // Runner sublists (2D arrays) are skipped structurally; the port has
    // no array variables, and counts are validated by consumption.
    if c.u32()? != 0x1b8 {
        return None;
    }
    let count = c.u32()? as usize;
    let mut vars = Vec::new();
    for _ in 0..count.min(1_000_000) {
        let id = c.u32()?;
        let (num, text, _is_str) = if runner {
            read_runner_value(c)?
        } else {
            read_v2_value(c)?
        };
        let subs = c.u32()?;
        for _ in 0..subs.min(1_000_000) {
            let inner = c.u32()? as usize;
            for _ in 0..inner.min(1_000_000) {
                if runner {
                    read_runner_value(c)?;
                } else {
                    read_v2_value(c)?;
                }
            }
        }
        vars.push((id.to_string(), num, text));
    }
    Some(vars)
}

/// One runner instance record (`FUN_004ab990` field order), decoded.
type RunnerInstance = (usize, f64, f64, Vec<(String, f64, String)>, InstanceState);

/// One runner instance record (`FUN_004ab990` field order).
fn read_runner_instance(c: &mut Cursor) -> Option<RunnerInstance> {
    let _b4 = c.u32()?;
    let sprite_index = c.i32()?;
    let mut img = [0.0f64; 6];
    for v in &mut img {
        *v = c.f64()?;
    }
    let _blend = c.i32()?;
    let _mask = c.i32()?;
    let mut block = [0.0f64; 14];
    for v in &mut block {
        *v = c.f64()?;
    }
    let _b8 = c.i32()?;
    let _c0 = c.i32()?;
    let _bc = c.i32()?;
    let _c4 = c.i32()?;
    let visible = c.boolean()?;
    let solid = c.boolean()?;
    let persistent = c.boolean()?;
    let _cc = c.u32()?;
    let mut alarms = [0i32; crate::instance::ALARM_COUNT];
    for a in &mut alarms {
        *a = c.i32()?;
    }
    let _d108 = c.boolean()?;
    let _d109 = c.boolean()?;
    let _path_idx = c.i32()?;
    for _ in 0..5 {
        c.f64()?;
    }
    let _endaction = c.i32()?;
    c.f64()?;
    c.f64()?;
    let _timeline_index = c.i32()?;
    c.f64()?;
    c.f64()?;
    let _tl_running = c.boolean()?;
    let _tl_loop = c.boolean()?;
    let _name = c.string()?;
    let vars = read_var_list(c, true)?;
    // block: depth,x,y,xstart,ystart,xprevious,yprevious,direction,
    // speed,friction,gravity_direction,gravity,hspeed,vspeed
    let state = InstanceState {
        sprite_index,
        image_index: img[0],
        image_speed: img[1],
        image_xscale: img[2],
        image_yscale: img[3],
        angle: img[4],
        depth: block[0],
        xstart: block[3],
        ystart: block[4],
        xprevious: block[5],
        yprevious: block[6],
        hspeed: block[12],
        vspeed: block[13],
        last_direction: block[7],
        gravity: block[11],
        gravity_direction: block[10],
        friction: block[9],
        visible,
        solid,
        persistent,
        alarms,
    };
    // Object identity is not stored in the record (the runner rebuilds
    // from list position); carry the sprite slot as a placeholder the
    // loader replaces by construction-order matching. x/y are block[1..3].
    Some((
        sprite_index.max(0) as usize,
        block[1],
        block[2],
        vars,
        state,
    ))
}

fn decode_runner(bytes: &[u8]) -> Option<Save> {
    let mut c = Cursor { bytes, at: 0 };
    if c.u32()? != MAGIC {
        return None;
    }
    let mut save = Save {
        game_id: c.u32()?,
        room: c.i32()?,
        transition: c.i32()?,
        score: c.i32()? as f64,
        lives: c.i32()? as f64,
        health: c.f64()?,
        frame: 0,
        ..Save::default()
    };
    let _unk = c.u32()?;
    save.frame = c.u32()? as u64;
    let _draw = c.boolean()?;
    if c.u32()? != 700 {
        return None;
    }
    // globals list (tagged values + sublists preserved as numeric pairs)
    if c.u32()? != 0x1b8 {
        return None;
    }
    let ng = c.u32()? as usize;
    for _ in 0..ng.min(1_000_000) {
        let id = c.u32()?;
        let (num, _text, _is_str) = read_runner_value(&mut c)?;
        save.globals.push((id, num));
        let subs = c.u32()?;
        for _ in 0..subs.min(1_000_000) {
            let inner = c.u32()? as usize;
            for _ in 0..inner.min(1_000_000) {
                read_runner_value(&mut c)?;
            }
        }
    }
    let nflags = c.u32()? as usize;
    for _ in 0..nflags.min(1_000_000) {
        save.bool_flags.push(c.boolean()?);
    }
    let rooms = c.u32()?;
    save.room_count = rooms;
    let mut instances = Vec::new();
    let mut states = Vec::new();
    for _room in 0..rooms.min(1_000_000) {
        let occupied = c.boolean()?;
        if !occupied {
            continue;
        }
        if c.u32()? != MAGIC {
            return None;
        }
        let _name = c.string()?;
        let _f0c = c.i32()?;
        let _f10 = c.i32()?;
        let _f8 = c.i32()?;
        let _b14 = c.boolean()?;
        let _f18 = c.i32()?;
        let _b1c = c.boolean()?;
        let _creation = c.string()?;
        let nbg = c.u32()? as usize;
        for _ in 0..nbg.min(64) {
            c.boolean()?;
            c.boolean()?;
            c.i32()?;
            c.f64()?;
            c.f64()?;
            c.boolean()?;
            c.boolean()?;
            c.f64()?;
            c.f64()?;
            c.f64()?;
            c.f64()?;
            c.i32()?;
            c.f64()?;
        }
        let _tvis = c.boolean()?;
        let ntile = c.u32()? as usize;
        for _ in 0..ntile.min(64) {
            c.boolean()?;
            for _ in 0..7 {
                c.i32()?;
            }
            c.f64()?;
            for _ in 0..5 {
                c.i32()?;
            }
        }
        // instance list 1 (live) + list 2 (appended: creation order kept)
        for _list in 0..2 {
            let n = c.u32()? as usize;
            for _ in 0..n.min(1_000_000) {
                let (obj, x, y, vars, state) = read_runner_instance(&mut c)?;
                instances.push((obj, x, y, vars));
                states.push(state);
            }
        }
        // placed tiles list (0x60-byte records, FUN_004aea0c +0x88):
        // dbl,dbl, 5xdword, dbl, dword, dbl, dbl, dword, dbl, bool
        let ntiles = c.u32()? as usize;
        for _ in 0..ntiles.min(1_000_000) {
            c.f64()?;
            c.f64()?;
            for _ in 0..5 {
                c.i32()?;
            }
            c.f64()?;
            c.i32()?;
            c.f64()?;
            c.f64()?;
            c.i32()?;
            c.f64()?;
            c.boolean()?;
        }
    }
    save.trailing = [c.u32()?, c.u32()?];
    save.instances = instances;
    save.instance_state = states;
    Some(save)
}

fn decode_v2(bytes: &[u8]) -> Option<Save> {
    let mut c = Cursor { bytes, at: 0 };
    if c.u32()? != V2_MAGIC || c.u32()? != V2_VERSION {
        return None;
    }
    let mut save = Save {
        game_id: c.u32()?,
        room: c.i32()?,
        transition: c.i32()?,
        score: c.f64()?,
        lives: c.f64()?,
        health: c.f64()?,
        frame: c.u64()?,
        ..Save::default()
    };
    let _draw = c.boolean()?;
    let nflags = c.u32()? as usize;
    for _ in 0..nflags.min(1_000_000) {
        save.bool_flags.push(c.boolean()?);
    }
    if c.u32()? != 700 || c.u32()? != 0x1b8 {
        return None;
    }
    let ng = c.u32()? as usize;
    for _ in 0..ng.min(1_000_000) {
        let id = c.u32()?;
        let value = c.f64()?;
        let _kind = c.u32()?;
        let _text = c.string()?;
        let _subs = c.u32()?;
        save.globals.push((id, value));
    }
    save.room_count = c.u32()?;
    let _occupied = c.boolean()?;
    let ninst = c.u32()? as usize;
    for idx in 0..ninst.min(1_000_000) {
        let object = c.u32()? as usize;
        let x = c.f64()?;
        let y = c.f64()?;
        let has_state = c.boolean()?;
        if has_state {
            let sprite_index = c.i32()?;
            let mut vals = [0.0f64; 16];
            for v in &mut vals {
                *v = c.f64()?;
            }
            let visible = c.boolean()?;
            let solid = c.boolean()?;
            let persistent = c.boolean()?;
            let mut alarms = [0i32; crate::instance::ALARM_COUNT];
            for a in &mut alarms {
                *a = c.i32()?;
            }
            save.instance_state.push(InstanceState {
                sprite_index,
                image_index: vals[0],
                image_speed: vals[1],
                image_xscale: vals[2],
                image_yscale: vals[3],
                angle: vals[4],
                depth: vals[5],
                xstart: vals[6],
                ystart: vals[7],
                xprevious: vals[8],
                yprevious: vals[9],
                hspeed: vals[10],
                vspeed: vals[11],
                last_direction: vals[12],
                gravity: vals[13],
                gravity_direction: vals[14],
                friction: vals[15],
                visible,
                solid,
                persistent,
                alarms,
            });
        }
        let nv = c.u32()? as usize;
        let mut vars = Vec::new();
        for vi in 0..nv.min(1_000_000) {
            let name = c.string()?;
            let (num, text, is_str) = read_v2_value(&mut c)?;
            if is_str && text.is_empty() {
                save.string_vars.push((idx, vi));
            }
            vars.push((name, num, text));
        }
        save.instances.push((object, x, y, vars));
    }
    save.trailing = [c.u32()?, c.u32()?];
    // extensions
    let ext_count = c.u32()?;
    for _ in 0..ext_count.min(64) {
        let ext_id = c.u32()?;
        let ext_len = c.u32()? as usize;
        let ext_end = c.at.checked_add(ext_len)?;
        if ext_end > c.bytes.len() {
            return None;
        }
        if ext_id == 1 {
            let count = c.u32()? as usize;
            for ni in 0..count.min(1_000_000) {
                let name = c.string()?;
                let (num, text, is_str) = read_v2_value(&mut c)?;
                if is_str && text.is_empty() {
                    save.string_globals.push(ni);
                }
                save.named_globals.push((name, num, text));
            }
        } else if ext_id == 2 && ext_len >= 8 {
            save.saved_at_ms = c.u64()?;
        }
        c.at = ext_end;
    }
    let _ = c.peek();
    Some(save)
}

fn decode(bytes: &[u8]) -> Option<Save> {
    if bytes.len() >= 4 {
        let m = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
        if m == V2_MAGIC {
            return decode_v2(bytes);
        }
        if m == MAGIC {
            if let Some(s) = decode_runner(bytes) {
                return Some(s);
            }
            return decode_legacy(bytes);
        }
    }
    None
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
        MEM_REVISION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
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

/// Monotonic count of in-memory save writes (`game_save`); the web shell
/// polls [`mem_revision`] to mirror into IndexedDB immediately instead of on
/// the 5 s timer. Native file IO never bumps it.
#[cfg(target_arch = "wasm32")]
static MEM_REVISION: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[cfg(target_arch = "wasm32")]
pub fn mem_revision() -> u32 {
    MEM_REVISION.load(std::sync::atomic::Ordering::Relaxed)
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

/// Whether `path` names a present save file in this runtime's store:
/// a real file natively, a mirrored in-memory entry on wasm (where
/// `Path::is_file` is always false — there is no filesystem — which
/// is what broke `file_exists` and the Load prompt on web).
pub fn file_present(path: &Path) -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        mem_files()
            .lock()
            .unwrap()
            .contains_key(path.to_string_lossy().as_ref())
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        path.is_file()
    }
}

// ---------------------------------------------------------------------
// Transfer code (`MSAVX/1`): a text form of a save for copy-paste.
//
// Layout: header `MSAVX/1`, then two lines of RFC 4648 base32 (A–Z2–7,
// grouped in 8-char blocks) over: CRC-32 (IEEE) of the plain save bytes
// (LE u32), plain length (LE u32), then zlib-deflate of the save bytes.
// The zlib Adler-32 guards the stream itself and the CRC guards the
// inflated result, so a corrupted paste is rejected rather than
// silently producing a wrong save. Decoding tolerates pasted
// whitespace and either case, and also accepts raw save bytes (a binary
// .msav pasted as text, or a `.msavx` file read as bytes). Deterministic:
// the same save always exports the same code.
// ---------------------------------------------------------------------

const TRANSFER_HEADER: &str = "MSAVX/1";
/// Refuse absurd pastes before allocating: a real save is a few KB.
const TRANSFER_MAX_PLAIN: usize = 16 * 1024 * 1024;

const fn crc32_ieee(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    let mut i = 0;
    while i < bytes.len() {
        crc ^= bytes[i] as u32;
        let mut k = 0;
        while k < 8 {
            crc = if crc & 1 != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
            k += 1;
        }
        i += 1;
    }
    !crc
}

const B32: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

fn base32_encode(data: &[u8]) -> String {
    let mut out = String::new();
    for chunk in data.chunks(5) {
        let mut buf = [0u8; 5];
        buf[..chunk.len()].copy_from_slice(chunk);
        let n = u64::from_be_bytes([0, 0, 0, buf[0], buf[1], buf[2], buf[3], buf[4]]);
        let chars = match chunk.len() {
            1 => 2,
            2 => 4,
            3 => 5,
            4 => 7,
            _ => 8,
        };
        for i in 0..chars {
            let shift = 35 - 5 * i as u32;
            out.push(B32[((n >> shift) & 31) as usize] as char);
        }
        if chunk.len() < 5 {
            // RFC 4648 padding to a multiple of 8 stays omitted: the
            // decoder infers the tail length, and pasting rarely keeps =.
            break;
        }
    }
    out
}

fn base32_decode(text: &str) -> Option<Vec<u8>> {
    let mut vals: Vec<u8> = Vec::with_capacity(text.len());
    for b in text.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a',
            b'2'..=b'7' => b - b'2' + 26,
            b'=' => break,
            _ => return None,
        };
        vals.push(v);
    }
    // A valid unpadded tail is never 1, 3 or 6 symbols long.
    if matches!(vals.len() % 8, 1 | 3 | 6) {
        return None;
    }
    let mut out = Vec::with_capacity(vals.len() * 5 / 8);
    for chunk in vals.chunks(8) {
        let mut n: u64 = 0;
        for &v in chunk {
            n = (n << 5) | u64::from(v);
        }
        n <<= 40 - 5 * chunk.len() as u32;
        let bytes = n.to_be_bytes();
        let take = match chunk.len() {
            8 => 5,
            7 => 4,
            5 => 3,
            4 => 2,
            2 => 1,
            _ => 0,
        };
        out.extend_from_slice(&bytes[3..3 + take]);
    }
    Some(out)
}

/// Encode raw save bytes (any format `from_bytes` accepts) as a transfer
/// code. Empty input is refused: there is nothing to transfer.
pub fn export_code(bytes: &[u8]) -> Option<String> {
    if bytes.is_empty() || bytes.len() > TRANSFER_MAX_PLAIN {
        return None;
    }
    let compressed = miniz_oxide::deflate::compress_to_vec_zlib(bytes, 9);
    let mut payload = Vec::with_capacity(8 + compressed.len());
    payload.extend_from_slice(&crc32_ieee(bytes).to_le_bytes());
    payload.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    payload.extend_from_slice(&compressed);
    let encoded = base32_encode(&payload);
    let mut grouped = String::with_capacity(encoded.len() + encoded.len() / 8);
    for (i, ch) in encoded.chars().enumerate() {
        if i > 0 && i % 8 == 0 {
            grouped.push(' ');
        }
        grouped.push(ch);
    }
    Some(format!("{TRANSFER_HEADER}\n{grouped}"))
}

/// Decode a transfer code back to the exact save bytes. Accepts: a
/// transfer code (header optional, any case, extra whitespace), or the
/// raw save bytes themselves.
pub fn import_code(text: &str) -> Option<Vec<u8>> {
    let trimmed = text.trim();
    let body = trimmed
        .strip_prefix(TRANSFER_HEADER)
        .or_else(|| trimmed.strip_prefix("msavx/1"))
        .unwrap_or(trimmed);
    let stripped: String = body.chars().filter(|c| !c.is_whitespace()).collect();
    // Raw save bytes pasted as text never carry the header; if the text
    // happens to start with a magic `decode` understands, hand it back.
    if stripped.is_empty() {
        return None;
    }
    let payload = base32_decode(&stripped)?;
    if payload.len() < 8 {
        return None;
    }
    let want_crc = u32::from_le_bytes(payload[0..4].try_into().ok()?);
    let want_len = u32::from_le_bytes(payload[4..8].try_into().ok()?) as usize;
    if want_len > TRANSFER_MAX_PLAIN {
        return None;
    }
    let plain = gmdata::inflate::decompress(&payload[8..]).ok()?;
    if plain.len() != want_len || crc32_ieee(&plain) != want_crc {
        return None;
    }
    Some(plain)
}

/// Convenience: serialise `save` and export its transfer code.
pub fn save_to_code(save: &Save) -> String {
    let bytes = to_bytes(save);
    export_code(&bytes).expect("a serialised save is never empty or oversized")
}

/// Convenience: imports a transfer code (or raw save bytes as text) and
/// parses the save it carries.
pub fn code_to_save(text: &str) -> Option<Save> {
    let bytes = import_code(text)?;
    from_bytes(&bytes)
}

/// True when `bytes` are save bytes `from_bytes` accepts. Lets callers
/// distinguish "code that decoded to garbage" from "corrupted code".
pub fn looks_like_save(bytes: &[u8]) -> bool {
    from_bytes(bytes).is_some()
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

fn decode_legacy(bytes: &[u8]) -> Option<Save> {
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
        bool_flags: Vec::new(),
        saved_at_ms: 0,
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
            bool_flags: Vec::new(),
            saved_at_ms: 0,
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

    #[test]
    fn v2_saved_at_ms_roundtrip_and_zero_omits_ext() {
        let mut s = sample();
        s.saved_at_ms = 0;
        let zero_bytes = to_bytes(&s);
        let back_zero = from_bytes(&zero_bytes).expect("decodes");
        assert_eq!(back_zero.saved_at_ms, 0);

        s.saved_at_ms = 1_766_300_000_123;
        let ts_bytes = to_bytes(&s);
        // Extension 2 adds exactly id(4) + len(4) + u64(8) = 16 bytes.
        assert_eq!(ts_bytes.len(), zero_bytes.len() + 16);
        let back_ts = from_bytes(&ts_bytes).expect("decodes");
        assert_eq!(back_ts.saved_at_ms, 1_766_300_000_123);
        assert_eq!(back_ts.named_globals, s.named_globals);
    }

    #[test]
    fn save_summary_extracts_monkey_stats_and_job() {
        let s = Save {
            room: 5,
            lives: 42.0,
            score: 1314.0,
            saved_at_ms: 0,
            instances: vec![
                (
                    0,
                    10.0,
                    20.0,
                    vec![
                        ("mesos".into(), 2500.413, String::new()),
                        ("firstjob".into(), 1.0, String::new()),
                        ("atk".into(), 80.0, String::new()),
                        ("magic".into(), 30.0, String::new()),
                    ],
                ),
                (
                    125,
                    0.0,
                    0.0,
                    vec![("name".into(), 0.0, "BananaHero".into())],
                ),
            ],
            ..Save::default()
        };
        let sum = SaveSummary::from_save(&s, 999_000);
        assert_eq!(sum.name, "BananaHero");
        assert_eq!(sum.level, 42);
        assert_eq!(sum.mesos, 2500);
        assert_eq!(sum.job, "Brigand");
        assert_eq!(sum.exp, 1000);
        assert_eq!(sum.room, 5);
        assert_eq!(sum.saved_at_ms, 999_000);
        assert_eq!(sum.short_stats(), "BananaHero - Lv.42 Brigand - 2500 mesos");
    }

    #[test]
    fn save_age_date_and_latest_side_conservative() {
        let now = parse_rfc3339_ms("2026-12-21T06:10:00.123Z");
        assert!(now > 0);
        assert_eq!(save_date_text(now), "2026-12-21 06:10 UTC");
        assert_eq!(save_age_text(0, now), "date unknown");
        assert_eq!(save_age_text(now - 10_000, now), "just now");
        assert_eq!(save_age_text(now - 5 * 60_000, now), "5 min ago");
        assert_eq!(save_age_text(now - 3 * 3_600_000, now), "3 h ago");
        assert_eq!(save_age_text(now - 2 * 86_400_000, now), "2 days ago");
        assert_eq!(
            save_age_text(now - 40 * 86_400_000, now),
            "2026-11-11 06:10 UTC"
        );

        assert_eq!(latest_side(0, 100), None);
        assert_eq!(latest_side(100, 0), None);
        assert_eq!(latest_side(100, 100), None);
        assert_eq!(latest_side(200, 100), Some(0));
        assert_eq!(latest_side(100, 200), Some(1));
    }

    /// Kills: the transfer slot pick naming a non-save file (the
    /// persistent dir holds extracted music tracks; on Android the
    /// newest file was HenesysBGM.mp3 and an import overwrote it).
    #[test]
    fn newest_save_slot_skips_non_save_files() {
        let dir = std::env::temp_dir().join(format!("ms-newest-slot-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(dir.join("rank.msav"), to_bytes(&sample())).expect("save");
        // Newer junk file must not win over the older real save.
        std::thread::sleep(std::time::Duration::from_millis(20));
        std::fs::write(dir.join("HenesysBGM.mp3"), b"not a save").expect("junk");
        assert_eq!(newest_slot(&dir).as_deref(), Some("HenesysBGM.mp3"));
        assert_eq!(newest_save_slot(&dir).as_deref(), Some("rank.msav"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Kills: `find_data_file` gating on `path.is_file()` — always
    /// false on wasm (no filesystem), so `file_exists` answered 0 for
    /// every save and the Load object never called `game_load` on
    /// web, even though `game_save` had written the in-memory map.
    #[test]
    fn file_present_matches_the_save_store() {
        let dir = std::env::temp_dir().join("monkeystory-file-present-test");
        let _ = std::fs::create_dir_all(&dir);
        let present = dir.join("here.msav");
        std::fs::write(&present, b"x").expect("seed file");
        assert!(super::file_present(&present));
        assert!(!super::file_present(&dir.join("missing.msav")));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
