//! Object records: class fields, events, and the actions each event runs.
//!
//! File order from `FUN_004ae4ec` (the note's byte-verified map). Every boolean
//! in this format is read through `FUN_004813b8`, which consumes four bytes and
//! returns `0 < value`, so each is a dword on disk.
//!
//! ```text
//! version 0x1ae
//! u32, bool, bool, u32, bool, u32, u32
//! event_group_count u32
//! repeat count+1: event_type s32; -1 ends the list
//!                 version 0x190, action_count u32, actions
//! action: version 0x1b8, u32, u32, u32, bool, bool, bool, u32,
//!         name str, code str (GML), u32, int_count, ints,
//!         u32, bool, str_count, strings, bool
//! ```

use crate::container::Error;
use crate::stream::{latin1, need, u32_at, Decoded};

/// The object record version this reader implements.
pub const OBJECT_VERSION: u32 = 0x1ae;
/// The event record version this reader implements.
pub const EVENT_VERSION: u32 = 0x190;
/// The action record version this reader implements.
pub const ACTION_VERSION: u32 = 0x1b8;

#[derive(Debug, Clone)]
pub struct Action {
    /// Class fields +0x04, +0x08, +0x0c: 1, 611 and 6 in SCOREKEEP's first
    /// action. Their meaning is not settled; they are kept verbatim.
    pub f04: u32,
    pub f08: u32,
    pub f0c: u32,
    /// CAction+0x10, +0x11, +0x12. They are three separate bool dwords in the
    /// stream, not bytes in one dword:
    ///   +0x10 relative-parameter gate,
    ///   +0x11 this action owns a body (FUN_004b18a4/FUN_004b1d8c),
    ///   +0x12 an applies-to target is present in `field72`.
    pub bool16: bool,
    pub bool20: bool,
    pub bool24: bool,
    /// Alias of `bool24`: FUN_004b1910/FUN_004b1a60 read CAction+0x12 before
    /// using CAction+0x48 as an instance/object target.
    pub invert: bool,
    /// `unused_0x1c`.
    pub field28: u32,
    /// The action's name, e.g. `action_create_object`.
    pub name: String,
    /// The action's GML, run verbatim.
    pub code: String,
    /// `unused_0x24`.
    pub field36: u32,
    pub int_params: Vec<u32>,
    /// `unused_0x48`.
    pub field72: u32,
    /// The "relative" flag at CAction+0x4c: the handler adds the instance's
    /// position to the parameters when it is set (`FUN_005295dc` copies it into
    /// the runner's relative global only when `bool16` is also set).
    pub relative: bool,
    /// CAction+0x150: the question's "Not" checkbox. `FUN_0052a240` reads
    /// this byte after the parameters; the game's inverted questions carry it
    /// (for example Monkey 3/0's `if !place_meeting(x,y+1,SolidJump)` and
    /// every enemy's `if Invincible = 1` damage guard). The parser previously
    /// called it `tail` and treated it as unused.
    pub negate: bool,
    pub str_params: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Event {
    /// The event group: the event *type* (0 Create, 3 Step, 8 Draw...). This is
    /// the runner's `def` in `b20b0(inst, inst, def, event)`.
    pub group: u32,
    /// The sub-event within the group; -1 would terminate a list, so it never
    /// appears here.
    pub kind: i32,
    pub actions: Vec<Action>,
}

#[derive(Debug, Clone)]
pub struct Object {
    pub name: String,
    /// Class fields in stream order: +0x04 u32, +0x08 bool, +0x09 bool,
    /// +0x0c i32 (depth), +0x10 bool, +0x14 u32, +0x18 u32.
    ///
    /// Provenance: the loader `FUN_004b012c` stores the 4th dword at
    /// CObject+0x0c as a raw dword; the runner's class field is the Delphi
    /// `Integer` depth (522 of 878 records are negative — SCOREKEEP is −10),
    /// so the port reads it signed (docs/decode-parity.md).
    pub f04: u32,
    pub f08: bool,
    pub f09: bool,
    pub f0c: i32,
    pub f10: bool,
    pub f14: u32,
    pub f18: u32,
    pub events: Vec<Event>,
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

fn take_bool(p: &[u8], at: &mut usize) -> Result<bool, Error> {
    need(p, *at, 4)?;
    let v = u32_at(p, *at) != 0;
    *at += 4;
    Ok(v)
}

fn take_u32(p: &[u8], at: &mut usize) -> Result<u32, Error> {
    need(p, *at, 4)?;
    let v = u32_at(p, *at);
    *at += 4;
    Ok(v)
}

fn take_version(p: &[u8], at: &mut usize, want: u32, what: &'static str) -> Result<(), Error> {
    let v = take_u32(p, at)?;
    if v != want {
        return Err(Error::BadVersion(what, v));
    }
    Ok(())
}

fn read_action(p: &[u8], at: &mut usize) -> Result<Action, Error> {
    take_version(p, at, ACTION_VERSION, "action")?;
    let f04 = take_u32(p, at)?;
    let f08 = take_u32(p, at)?;
    let f0c = take_u32(p, at)?;
    // FUN_0052a240 reads three separate bool dwords into CAction+0x10,
    // +0x11 and +0x12 (each FUN_004813b8 consumes four bytes but stores one
    // byte), then the u32 at +0x14. Their meanings, from the runner:
    //   +0x10 bool16: relative-parameter gate (FUN_005295dc)
    //   +0x11 bool20: action owns a body (FUN_004b18a4 / FUN_004b1d8c)
    //   +0x12 bool24: action has an "applies to" target in +0x48
    //                (FUN_004b1910 reads this before field72)
    // Reading the first dword as a bitfield put the body/target flags in the
    // wrong bytes; that made every conditional skip a nested if/else as if
    // its else belonged to the outer condition.
    let bool16 = take_bool(p, at)?;
    let bool20 = take_bool(p, at)?;
    let bool24 = take_bool(p, at)?;
    let invert = bool24;
    let field28 = take_u32(p, at)?;
    let name = take_str(p, at)?;
    let code = take_str(p, at)?;
    let field36 = take_u32(p, at)?;
    let int_count = take_u32(p, at)? as usize;
    if int_count > 1_000_000 {
        return Err(Error::Length(int_count, p.len()));
    }
    let mut int_params = Vec::with_capacity(int_count.min(64));
    for _ in 0..int_count {
        int_params.push(take_u32(p, at)?);
    }
    let field72 = take_u32(p, at)?;
    let relative = take_bool(p, at)?;
    let str_count = take_u32(p, at)? as usize;
    if str_count > 1_000_000 {
        return Err(Error::Length(str_count, p.len()));
    }
    let mut str_params = Vec::with_capacity(str_count.min(64));
    for _ in 0..str_count {
        str_params.push(take_str(p, at)?);
    }
    let negate = take_bool(p, at)?;
    Ok(Action {
        f04,
        f08,
        f0c,
        bool16,
        bool20,
        bool24,
        invert,
        field28,
        name,
        code,
        field36,
        int_params,
        field72,
        relative,
        negate,
        str_params,
    })
}

// Read a named record as an object, requiring exact consumption.
thread_local! { pub static DUMP_IDX: std::cell::Cell<u32> = const { std::cell::Cell::new(u32::MAX) }; }

pub fn read(decoded: &Decoded) -> Result<Object, Error> {
    let name = decoded.name.as_ref().ok_or(Error::MissingName("object"))?;
    let _dump_obj = name == b"Button";
    let p = &decoded.payload;
    need(p, 0, 4)?;
    let version = u32_at(p, 0);
    if version != OBJECT_VERSION {
        return Err(Error::BadVersion("object", version));
    }
    let mut at = 4;
    let f04 = take_u32(p, &mut at)?;
    let f08 = take_bool(p, &mut at)?;
    let f09 = take_bool(p, &mut at)?;
    // Depth (CObject+0x0c): a Delphi Integer — 522 of 878 records are
    // negative (docs/decode-parity.md). The loader FUN_004b012c stores the
    // raw dword; the class field's type is what the runner sorts by.
    let f0c = take_u32(p, &mut at)? as i32;
    let f10 = take_bool(p, &mut at)?;
    let f14 = take_u32(p, &mut at)?;
    let f18 = take_u32(p, &mut at)?;
    let groups = take_u32(p, &mut at)? as usize;
    if groups > 100_000 {
        return Err(Error::Length(groups, p.len()));
    }
    // FUN_004b012c: for each of groups+1 group slots, read event types until a
    // negative one — the terminator is per group, not for the whole list.
    let mut events = Vec::new();
    for group in 0..=groups {
        loop {
            need(p, at, 4)?;
            let kind = u32_at(p, at) as i32;
            at += 4;
            if kind < 0 {
                break;
            }
            take_version(p, &mut at, EVENT_VERSION, "event")?;
            let count = take_u32(p, &mut at)? as usize;
            if count > 1_000_000 {
                return Err(Error::Length(count, p.len()));
            }
            let mut actions = Vec::with_capacity(count.min(64));
            for _ in 0..count {
                actions.push(read_action(p, &mut at)?);
            }
            events.push(Event {
                group: group as u32,
                kind,
                actions,
            });
        }
    }
    if at != p.len() {
        return Err(Error::Length(p.len(), at));
    }
    Ok(Object {
        name: latin1(name),
        f04,
        f08,
        f09,
        f0c,
        f10,
        f14,
        f18,
        events,
    })
}
