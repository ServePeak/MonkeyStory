//! Boot: read the executable once and index every section the way the runner
//! does.
//!
//! The game data's sections are **sparse**: a section is a count of *slots*, and
//! an empty slot is a four-byte record with no name. Sprites have 984 slots and
//! 907 real records, objects 957 and 878, backgrounds 173 and 154, rooms 86 and
//! 78. Every index in the game's own data - an object's sprite, a room's tile
//! graphic, a `sound_play` argument - names a **slot**, so the tables here keep
//! their slot positions and leave `None` where the section has a gap. Reading
//! them densely shifts every index after the first gap.

use gmdata::background::{read as read_background, Background};
use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::object::{read as read_object, Object};
use gmdata::room::{read as read_room, Room};
use gmdata::script::{read as read_script, Script};
use gmdata::sound::{read as read_sound, Sound};
use gmdata::sprite::{read as read_sprite, Sprite};
use gmdata::stream::{parse as parse_stream, Stream};
use gmgfx::texture::{texture_from_sprite, Texture};
use gmrt::world::{MaskData, ObjectDef, SpriteInfo, World};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, OnceLock};

/// Which section each resource type lives in, in the loader's order.
pub const SOUNDS: usize = 0;
pub const SPRITES: usize = 1;
pub const BACKGROUNDS: usize = 2;
pub const SCRIPTS: usize = 4;
pub const FONTS: usize = 5;
pub const OBJECTS: usize = 7;
pub const ROOMS: usize = 8;

/// Every section the port needs, indexed by slot.
pub struct Game {
    pub sounds: Vec<Option<Sound>>,
    pub sprites: Vec<Option<Sprite>>,
    pub backgrounds: Vec<Option<Background>>,
    pub scripts: Vec<Option<Script>>,
    pub fonts: Vec<Option<gmdata::font::Font>>,
    pub objects: Vec<Option<Object>>,
    pub rooms: Vec<Option<Room>>,
    /// The game's registration id from the data file's header: the dword
    /// the runner's loader (FUN_00544fa0) stores at boot and the MSAV
    /// writer (FUN_004e5b10, field 2) carries into saves.
    pub game_id: u32,
    /// The room order (magic 700): the sequence `room_first`/`room_goto_next`
    /// walk. The first entry is the game's starting room.
    pub room_order: Vec<u32>,
    /// Resource name to slot, which is what the runner's compiler resolves a
    /// bare identifier like `HenesysBGM` or `objMonkey` to.
    pub resources: HashMap<String, f64>,
    /// The game's own constants section (`map_view`, `horizontal_indent`,
    /// `vertical_indent`, `map_size`, ...). The runner resolves these as
    /// constants, not as variables, so a port that drops the section reads 0
    /// for all of them — which puts the minimap at the wrong place and divides
    /// its scale by zero.
    pub constants: Vec<(String, String)>,
    /// The one object-pair collision reference table for this game. Worlds
    /// share it; the object records do not change at runtime.
    pub collision_table: OnceLock<Arc<gmrt::collision_table::CollisionTable>>,
}

/// Read one section, keeping its slots: a record with no name is a gap.
fn read_section<T>(
    stream: &Stream,
    section: usize,
    read: impl Fn(&gmdata::stream::Decoded) -> Result<T, gmdata::container::Error>,
) -> Vec<Option<T>> {
    let mut out = Vec::with_capacity(stream.sections[section].records.len());
    for record in &stream.sections[section].records {
        match record.decode() {
            Ok(decoded) => {
                if decoded.name.is_none() {
                    out.push(None);
                } else {
                    // A named record that fails to decode is not an empty
                    // slot: losing it quietly breaks rooms/objects with no
                    // diagnostic, against the repo's ground rule (G1).
                    match read(&decoded) {
                        Ok(value) => out.push(Some(value)),
                        Err(e) => {
                            eprintln!("mkboot: section {section} record {:?} failed to decode: {e}", decoded.name);
                            out.push(None);
                        }
                    }
                }
            }
            Err(e) => {
                eprintln!("mkboot: section {section} record failed to decode: {e}");
                out.push(None);
            }
        }
    }
    out
}

fn names<T>(slots: &[Option<T>], name: impl Fn(&T) -> &str, into: &mut HashMap<String, f64>) {
    for (i, slot) in slots.iter().enumerate() {
        if let Some(v) = slot {
            into.insert(name(v).to_string(), i as f64);
        }
    }
}

/// Read every section from the executable at `path`.
pub fn load(path: &std::path::Path) -> Result<(Game, Stream), Box<dyn std::error::Error>> {
    let bytes = std::fs::read(path)?;
    let header = find_header(&bytes)?;
    let preamble = find_preamble(&bytes, header)?;
    let payload = bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let stream = parse_stream(&unshuffle(&preamble, payload)?)?;

    let sounds = read_section(&stream, SOUNDS, read_sound);
    let sprites = read_section(&stream, SPRITES, read_sprite);
    let backgrounds = read_section(&stream, BACKGROUNDS, read_background);
    let scripts = read_section(&stream, SCRIPTS, read_script);
    let fonts = read_section(&stream, FONTS, gmdata::font::read);
    let objects = read_section(&stream, OBJECTS, read_object);
    let rooms = read_section(&stream, ROOMS, read_room);

    let mut resources = HashMap::new();
    names(&sounds, |s| &s.name, &mut resources);
    names(&sprites, |s| &s.name, &mut resources);
    names(&backgrounds, |b| &b.name, &mut resources);
    names(&scripts, |s| &s.name, &mut resources);
    names(&fonts, |f| &f.name, &mut resources);
    names(&objects, |o| &o.name, &mut resources);
    names(&rooms, |r| &r.name, &mut resources);

    Ok((
        Game {
            sounds,
            sprites,
            backgrounds,
            scripts,
            fonts,
            objects,
            rooms,
            room_order: stream.room_order.clone(),
            game_id: stream.word,
            resources,
            constants: stream.constants.clone(),
            collision_table: OnceLock::new(),
        },
        stream,
    ))
}

/// The slot a room's name names.
pub fn room_slot(game: &Game, name: &str) -> Option<usize> {
    game.rooms.iter().position(|r| r.as_ref().map(|r| r.name == name).unwrap_or(false))
}

/// Build a world: objects by slot, sprites by slot, the room's instances, and
/// the game's scripts compiled. A script that does not parse fails the load:
/// the runner would have failed the same way when it compiled at startup.
pub fn world(game: &Game, room: &Room) -> Result<World, Box<dyn std::error::Error>> {
    world_with(game, room, Vec::new())
}

/// A world for `room`, with the persistent instances the previous room carried.
pub fn world_with(
    game: &Game,
    room: &Room,
    carried: Vec<gmrt::instance::Instance>,
) -> Result<World, Box<dyn std::error::Error>> {
    let mut w = World::default();
    // The game-wide `room` variable is the slot this room occupies. Every
    // caller that builds a world from a room (the desktop shell, mobile, and
    // the tests) needs it for room_restart / room_goto_next / room's own
    // reads; deriving it here keeps the hand-built worlds from reading 0.
    w.current_room = room_slot(game, &room.name).map(|slot| slot as i32);
    w.room_width = room.width;
    w.room_height = room.height;
    // The room's own tiles, depths included: the draw pass sorts them with
    // the instances (CTile+0x28 is the runner's per-tile depth).
    w.tiles = tiles(room);
    // The room order is a permutation of the room table, so the port cannot
    // infer "next room" from an index.
    w.room_order = game.room_order.iter().map(|r| *r as i32).collect();
    w.views = gmrt::view::Views::from_room(room);
    // An object's identity is its slot, so gaps keep their position: a gap gets
    // a definition no instance can use (no sprite, no events, no parent).
    for (slot, o) in game.objects.iter().enumerate() {
        let d = match o {
            Some(o) => {
                let mut d = ObjectDef::from_record(o.name.clone(), o, 0.0);
                d.sprite = o.f04 as i32;
                d
            }
            None => ObjectDef::from_record(format!("obj{slot}"), &empty_object(), 0.0),
        };
        w.objects.push(d);
    }
    // The object table is identical in every room. Build the pair reference
    // table once for the game and share it with each room's world, so the
    // collision phase is a bitset lookup rather than an event scan per live
    // pair (and so a later room cannot drift to a different rule).
    let table = game
        .collision_table
        .get_or_init(|| {
            Arc::new(gmrt::collision_table::CollisionTable::from_defs(&w.objects))
        })
        .clone();
    w.collision_table = Some(table);
    for (slot, s) in game.sprites.iter().enumerate() {
        let Some(s) = s else { continue };
        w.sprite_names.insert(slot as i32, s.name.clone());
        let first = s.frames.first();
        w.sprites.insert(
            slot as i32,
            SpriteInfo {
                width: first.map(|f| f.width as f64).unwrap_or(0.0),
                height: first.map(|f| f.height as f64).unwrap_or(0.0),
                xorigin: s.origin.0 as f64,
                yorigin: s.origin.1 as f64,
                masks: s
                    .masks
                    .iter()
                    .map(|m| MaskData {
                        width: m.width as usize,
                        height: m.height as usize,
                        left: m.left as f64,
                        top: m.top as f64,
                        right: m.right as f64,
                        bottom: m.bottom as f64,
                        pixels: m.pixels.clone(),
                    })
                    .collect(),
                frames: s.frames.len().max(1),
            },
        );
    }
    // The id counter is game-wide: carried persistent instances already hold
    // ids above the fresh World's 100001 base. Bump it before the room's own
    // instances are created, or a persistent keeper and a new room instance can
    // receive the same id (the carried one wins every get_ref and the newborn
    // becomes unreachable).
    if let Some(next) = carried.iter().map(|i| i.id.saturating_add(1)).max() {
        w.next_id = w.next_id.max(next);
    }
    // A persistent instance replaces the destination room's own record of the
    // same object. The runner marks those room instances (+0x108) and skips
    // their Create when a carried instance of the object exists
    // (FUN_0053dcf8), so returning to a room that lists the player does not
    // leave the old player and the room's new player side by side.
    let carried_objects: std::collections::BTreeSet<usize> =
        carried.iter().map(|i| i.object).collect();
    for inst in &room.instances {
        let obj = inst.fields[2] as usize;
        if obj >= w.objects.len() {
            continue;
        }
        if carried_objects.contains(&obj) {
            continue;
        }
        // A gap slot is not an object: the record says so by having no events
        // and no name, and an instance in one is a data error, not a loss.
        if game.objects.get(obj).map(|o| o.is_none()).unwrap_or(true) {
            continue;
        }
        let id = w.create(obj);
        if let Ok(entry) = w.get(id) {
            // fields[0]/[1] are already the runner's signed x/y (room.rs).
            entry.x = inst.fields[0] as f64;
            entry.y = inst.fields[1] as f64;
            // The room position is where `action_move_start` returns to.
            entry.xstart = entry.x;
            entry.ystart = entry.y;
            // The runner's CInstance ctor (FUN_004ab45c) seeds
            // xprevious/yprevious with the spawn position too — a collision or
            // place_meeting during Create/Room Start reads the spawn position,
            // not (0,0).
            entry.xprevious = entry.x;
            entry.yprevious = entry.y;
        }
    }
    w.restore_persistent(carried);
    // Sounds are keyed by name because that is how the GML reaches them after
    // the name-to-slot step above.
    let sounds: Vec<Sound> = game.sounds.iter().flatten().cloned().collect();
    for (slot, s) in game.sounds.iter().enumerate() {
        if let Some(s) = s {
            w.sound_names.insert(slot as i32, s.name.clone());
        }
    }
    w.sounds = gmsnd::table::Table::from_sounds(&sounds);
    w.resources = game.resources.clone();
    w.game_id = game.game_id;
    // The game's own constants are values, not variables: resolve numeric
    // literals and the runner's colour/key constants (`back_color=c_dkgray`)
    // into the same table the GML variable lookup already consults.
    for (name, value) in &game.constants {
        let resolved = value
            .parse::<f64>()
            .ok()
            .or_else(|| w.constants.get(value).copied())
            .unwrap_or(0.0);
        w.constants.insert(name.clone(), resolved);
    }
    for script in game.scripts.iter().flatten() {
        let program = gmvm::parser::parse(&script.source)
            .map_err(|e| format!("script {:?}: {e}", script.name))?;
        std::rc::Rc::make_mut(&mut w.scripts).insert(script.name.clone(), std::rc::Rc::new(program));
    }
    w.index_facing_sprites();
    Ok(w)
}

fn empty_object() -> Object {
    Object {
        name: String::new(),
        f04: 0,
        f08: false,
        f09: false,
        f0c: 0,
        f10: false,
        f14: 0,
        f18: 0,
        events: Vec::new(),
    }
}

/// A world for `room` that has been through the game's own boot: the runner
/// creates the FIRST room's instances (the room order's head, the title
/// screen), and that room's Game Start (Other, kind 2) events run — `Prep`
/// sets `lives = 1`, `health = 100`, `score = 0`. Those are game globals, so
/// they carry into every later room; the title's instances do not (none of
/// the title objects are persistent). A world built straight into a play room
/// without this step reads `lives = 0`, which opens the game's own anticheat
/// gates (`draw.bars`: `if lives < 1` spawns Antihackr every step — the
/// splash, the -9999999 score, and the game_save spam).
/// The globals the game's own Game Start leaves behind, taken from the room
/// order's head. A debug launch that starts directly in a later room must use
/// these, not run Game Start against the later room's instances: `Prep` lives in
/// the title room, so without it a direct launch reads `lives = 0` and opens
/// `draw.bars`' anticheat gate (two Antihackr splashes every step, a -9999999
/// score and a `game_save` per step).
pub fn game_globals(
    game: &Game,
) -> Result<(f64, f64, f64, std::collections::HashMap<String, gmvm::value::Value>), Box<dyn std::error::Error>> {
    let head = game.room_order.first().copied().unwrap_or(0) as usize;
    let title = game
        .rooms
        .get(head)
        .and_then(|r| r.as_ref())
        .ok_or("the room order's head names no room")?;
    let mut boot = world(game, title)?;
    game_start(&mut boot)?;
    Ok((boot.lives, boot.score, boot.health, boot.globals.clone()))
}

pub fn booted_world(game: &Game, room: &Room) -> Result<World, Box<dyn std::error::Error>> {
    let head = game
        .room_order
        .first()
        .copied()
        .unwrap_or(0) as usize;
    let title = game
        .rooms
        .get(head)
        .and_then(|r| r.as_ref())
        .ok_or("the room order's head names no room")?;
    let mut boot = world(game, title)?;
    game_start(&mut boot)?;
    let (lives, score, health) = (boot.lives, boot.score, boot.health);
    let mut w = world(game, room)?;
    // The head room's Game Start owns the game-wide globals (the title's
    // load/sound/control setup writes them), not just the three HUD counters.
    // Dropping them here made a booted non-title room run with half the title's
    // state.
    w.globals = boot.globals.clone();
    w.lives = lives;
    w.score = score;
    w.health = health;
    Ok(w)
}

/// Start a room the way `FUN_0053dcf8` does: every instance's Create event
/// (group 0) in slot order, then the room's own creation code, then Room Start
/// (Other, kind 4).
///
/// The event ids are GM's own: group is the event family the matcher
/// (`FUN_004b0234`) indexes at node+0x1c, kind is the sub-event. Other's kinds
/// are, from the runner's own label table: 0 Outside Room, 1 Intersect Boundary,
/// 2 Game Start, 3 Game End, 4 Room Start, 5 Room End, 6 No More Lives,
/// 7 Animation End, 8 End Of Path, 9 No More Health, 10..25 User Defined.
pub fn start(world: &mut World, room: &Room) -> Result<(), gmvm::error::Error> {
    start_with(world, room, false)
}

/// Start a room, with `game_start` controlling the Game Start event. The
/// runner (`FUN_0053dcf8`) dispatches, in order: every instance's Create
/// event, then Game Start (7,2) — only when creating the game's FIRST room's
/// instances — then the room's creation code, then Room Start (7,4).
pub fn start_with(
    world: &mut World,
    room: &Room,
    game_start: bool,
) -> Result<(), gmvm::error::Error> {
    // The runner's room loader clears the keyboard and mouse tables first
    // (`FUN_0053dcf8` -> `FUN_00513eb8`), before any Create or Room Start
    // event runs.
    world.reset_input();
    // Persistent instances carried in from the previous room do not run
    // Create again: FUN_0053dcf8 only runs it for entries whose +0x108 flag is
    // clear, and it sets that flag on everything the carried list matched.
    let restored = world.take_restored();
    let ids: Vec<i32> = world.live().map(|i| i.id).collect();
    for id in ids {
        if restored.contains(&id) {
            continue;
        }
        // An earlier Create may have destroyed a later room instance.
        if world.get_ref(id).is_some() {
            world.dispatch_event(id, 0, 0)?;
        }
    }
    if game_start {
        let ids: Vec<i32> = world.live().map(|i| i.id).collect();
        for id in ids {
            if world.get_ref(id).is_some() {
                world.dispatch_event(id, 7, 2)?;
            }
        }
    }
    if !room.creation_code.is_empty() {
        world.run_code(&room.creation_code)?;
    }
    let ids: Vec<i32> = world.live().map(|i| i.id).collect();
    for id in ids {
        if world.get_ref(id).is_some() {
            world.dispatch_event(id, 7, 4)?;
        }
    }
    // No spawn settling: the runner keeps the room records' authored
    // coordinates even when a monster mask overlaps the platform.
    Ok(())
}

/// Game Start (Other, kind 2). Kept for callers that dispatch it separately.
pub fn game_start(world: &mut World) -> Result<(), gmvm::error::Error> {
    let ids: Vec<i32> = world.live().map(|i| i.id).collect();
    for id in ids {
        if world.get_ref(id).is_some() {
            world.dispatch_event(id, 7, 2)?;
        }
    }
    Ok(())
}

/// End the room the way `FUN_0053e270` does: Room End (Other, kind 5) to every
/// live instance, optionally Game End (7,3) when quitting — and nothing else.
/// The runner fires NO Destroy events at room end; it carries the persistent
/// instances out by direct copy.
pub fn end_room(world: &mut World, quitting: bool) -> Result<(), gmvm::error::Error> {
    let ids: Vec<i32> = world.live().map(|i| i.id).collect();
    for id in ids {
        if world.get_ref(id).is_some() {
            world.dispatch_event(id, 7, 5)?;
        }
    }
    if quitting {
        let ids: Vec<i32> = world.live().map(|i| i.id).collect();
        for id in ids {
            if world.get_ref(id).is_some() {
                world.dispatch_event(id, 7, 3)?;
            }
        }
    }
    Ok(())
}

/// Sprite textures by slot, every sub-image.
pub fn textures(game: &Game) -> BTreeMap<i32, Vec<Texture>> {
    let mut out = BTreeMap::new();
    for (slot, s) in game.sprites.iter().enumerate() {
        let Some(s) = s else { continue };
        let frames: Vec<Texture> = (0..s.frames.len()).filter_map(|k| texture_from_sprite(s, k)).collect();
        out.insert(slot as i32, frames);
    }
    out
}

/// Background textures by slot, for tiles and background layers.
pub fn backgrounds(game: &Game) -> BTreeMap<u32, Texture> {
    let mut out = BTreeMap::new();
    for (slot, b) in game.backgrounds.iter().enumerate() {
        let Some(b) = b else { continue };
        out.insert(
            slot as u32,
            Texture { width: b.bitmap.width, height: b.bitmap.height, pixels: b.bitmap.pixels.clone() },
        );
    }
    out
}

/// Fonts by slot, for the text the Draw events place.
pub fn fonts(game: &Game) -> BTreeMap<i32, gmdata::font::Font> {
    let mut out = BTreeMap::new();
    for (slot, f) in game.fonts.iter().enumerate() {
        if let Some(f) = f {
            out.insert(slot as i32, f.clone());
        }
    }
    out
}

/// Room tiles as the renderer wants them: x, y, background, sx, sy, w, h,
/// depth. The runner keeps a per-tile depth (CTile+0x28, a double the loader
/// fills with a signed int→double widening), and the port's draw must sort
/// by it like the runner's own draw list does.
pub fn tiles(room: &Room) -> Vec<(i64, i64, u32, u32, u32, u32, u32, f64)> {
    room.tiles
        .iter()
        .map(|t| (
            t.0[0] as i32 as i64,
            t.0[1] as i32 as i64,
            t.0[2],
            t.0[3],
            t.0[4],
            t.0[5],
            t.0[6],
            t.0[7] as i32 as f64,
        ))
        .collect()
}
