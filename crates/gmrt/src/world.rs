//! The world: instances, their ids, the object table, and the GML host.
//!
//! The runner never reuses an instance id, keeps destroyed instances out of
//! iteration, and reads a user variable that was never written as 0.

use crate::instance::{Instance, ALARM_COUNT};
use gmvm::error::Error;
use gmvm::host::{Host, Who};
use gmvm::value::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// One object's definition as the runtime needs it: identity, inheritance, the
/// sprite it draws with, and its event/action tree.
#[derive(Debug, Clone)]
pub struct ObjectDef {
    pub name: String,
    /// Index of the parent object, `-1` for none. `def == 4` walks this chain.
    pub parent: i32,
    pub sprite: i32,
    pub mask: i32,
    pub depth: f64,
    pub solid: bool,
    pub visible: bool,
    pub persistent: bool,
    /// The object's event tree, as the data file carries it.
    pub events: Vec<gmdata::object::Event>,
}

impl ObjectDef {
    /// Build a definition from the data file's object record.
    /// Field meanings from the loader (`FUN_004b012c` writes +0x04, +0x08, +0x09,
    /// +0x0c, +0x10, +0x14, +0x18 in that order). The reading that fits every
    /// object examined: +0x04 sprite, +0x08 solid, +0x09 visible, +0x0c depth,
    /// +0x10 persistent, +0x14 parent, +0x18 mask. SCOREKEEP, a persistent depth
    /// -10 instance with no sprite and no parent chain, is the check.
    pub fn from_record(name: String, rec: &gmdata::object::Object, _depth: f64) -> Self {
        ObjectDef {
            name,
            parent: rec.f14 as i32,
            sprite: rec.f04 as i32,
            mask: rec.f18 as i32,
            depth: rec.f0c as f64,
            solid: rec.f08,
            visible: rec.f09,
            persistent: rec.f10,
            events: rec.events.clone(),
        }
    }

    /// The action lists this object runs for `(group, kind)`, in the file's
    /// order. That is the runner's `CEvent` lookup.
    pub fn actions_for(&self, group: u32, kind: u32) -> Vec<&[gmdata::object::Action]> {
        self.events
            .iter()
            .filter(|e| e.group == group && e.kind as u32 == kind)
            .map(|e| e.actions.as_slice())
            .collect()
    }
}

/// What the runtime knows about a sprite: its size, origin and masks. Filled
/// from `gmdata` at load; the world never reads the data file itself.
#[derive(Debug, Clone, Default)]
pub struct SpriteInfo {
    pub width: f64,
    pub height: f64,
    pub xorigin: f64,
    pub yorigin: f64,
    /// One mask per sub-image when the sprite is transparent, otherwise one.
    pub masks: Vec<MaskData>,
    /// Sub-image count — what `image_index` wraps over.
    pub frames: usize,
}

#[derive(Debug, Clone)]
pub struct MaskData {
    pub width: usize,
    pub height: usize,
    /// The mask's bounding box, in sprite coordinates. These are the runner's
    /// mask/sprite bbox offsets (`FUN_004aa958` copies mask+0x10..+0x1c), not
    /// the origin of the pixel array: the pixel grid always starts at the
    /// sprite's top-left corner and every mask pixel is indexed from there.
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub pixels: Vec<u8>,
}

/// Where extracted music and the game's own MSAV saves live. This must survive
/// a relaunch: the first port used the system temp directory, which macOS and
/// cleanup tools may empty, so a save the player made could be gone before they
/// next opened the game. The game's own `game_save`/`game_load` name files
/// relative to this directory.
fn persistent_data_dir() -> std::path::PathBuf {
    let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) else {
        return std::env::temp_dir().join("monkeystory");
    };
    let home = std::path::PathBuf::from(home);
    #[cfg(target_os = "macos")]
    {
        home.join("Library/Application Support/MonkeyStory")
    }
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("APPDATA")
            .map(std::path::PathBuf::from)
            .unwrap_or(home)
            .join("MonkeyStory")
    }
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        home.join(".local/share/monkeystory")
    }
}

#[derive(Debug)]
pub struct World {
    pub instances: Vec<Instance>,
    /// Id → slot lookup. The runner resolves an instance id in constant time;
    /// the port used to scan the whole instance vector on every `get_ref`,
    /// which made `boxes()` and the mask probes quadratic in a 615-instance
    /// room. Maintained by the handful of methods that mutate `instances`.
    id_index: HashMap<i32, usize>,
    /// Live-or-dead instance ids per object slot, in creation order. The
    /// event phases iterate one object's ids at a time; scanning all 600+
    /// instances for each of the game's 878 objects was quadratic.
    object_ids: Vec<Vec<i32>>,
    pub objects: Vec<ObjectDef>,
    /// The object-pair reference table, built once from `objects`. `None`
    /// until the first collision phase (hand-built test worlds), so tests can
    /// fill `objects` before asking it to build.
    pub collision_table: Option<std::sync::Arc<crate::collision_table::CollisionTable>>,
    pub next_id: i32,
    /// The next UI plane for a window and the components it creates. Windows
    /// share depth -10 by data, so without a plane their backgrounds and their
    /// -12/-14 drawers weave through each other when two are open.
    pub next_ui_group: u32,
    /// Frame counter (`PTR_DAT_0058f468`).
    pub clock: u64,
    /// Set when a phase asked for a room change; the frame loop checks it after
    /// every phase, which is what makes a warp instant.
    pub room_change: Option<i32>,
    /// A `game_load` whose target room still has to be entered. The binary
    /// carries this across the room change and applies it after the room's
    /// Create/Room Start events, so the save wins over the room's defaults.
    pub pending_load: Option<crate::save::Save>,
    /// The instance currently bound to `self` (0 when none).
    pub self_id: i32,
    pub other_id: i32,
    /// Non-zero while an event's action list is running. A destroyed caller
    /// stays readable through `get`/`get_ref` only for the rest of that list
    /// (the runner keeps the instance memory alive); outside it the instance is
    /// gone even before the end-of-frame purge.
    pub(crate) event_depth: u32,
    /// Scripts, installed once at boot. `Rc` so a call can clone the table
    /// cheaply while the interpreter borrows the world.
    pub scripts: std::rc::Rc<HashMap<String, std::rc::Rc<Vec<gmvm::ast::Stmt>>>>,
    /// Sprites by index, as `gmdata` read them.
    pub sprites: BTreeMap<i32, SpriteInfo>,
    /// Instances carried into the next room (`inst+0x10`: the object def is
    /// persistent). `FUN_0053dcf8` re-attaches them by object index.
    pub persistent: Vec<Instance>,
    /// Ids of instances that were just carried in from another room. The
    /// runner skips their Create event (`FUN_0053dcf8` checks instance+0x108,
    /// the flag it sets on the carried-in instances); without this a room
    /// change re-runs Create and resets every persistent keeper's state.
    restored: std::collections::BTreeSet<i32>,
    /// The room the world is currently in, as an index into the game's rooms.
    pub current_room: Option<i32>,
    /// The room order (the data's magic-700 section): the sequence
    /// `room_first`, `room_last`, `room_goto_next`, `room_goto_previous` and
    /// the DnD room actions walk. It is a permutation of the room table in this
    /// game, so `next room` is not `room + 1`.
    pub room_order: Vec<i32>,
    /// The current room's size, for `room_width`/`room_height` and the views.
    pub room_width: u32,
    pub room_height: u32,
    /// The room's eight views, and whether the room draws through them.
    pub views: crate::view::Views,
    /// The current room's tiles with their depths (CTile+0x28), for the
    /// depth-sorted draw pass. Empty in worlds booted without a room's tiles.
    pub tiles: Vec<(i64, i64, u32, u32, u32, u32, u32, f64)>,
    /// Resource name to slot, as the runner's compiler resolves a bare
    /// identifier (`HenesysBGM`, `objMonkey`) to an index.
    pub resources: HashMap<String, f64>,
    /// Globals written by room creation code (GM's `global.x` aside, a bare
    /// assignment outside an instance is one of these).
    pub globals: HashMap<String, Value>,
    /// Instances the mouse was over last frame, for Mouse Enter/Leave.
    pub mouse_over: std::collections::BTreeSet<i32>,
    /// The event being dispatched, as `(group, kind)` — diagnostics only.
    pub current_event: (u32, i32),
    /// Parsed GML programs by source text. The runner compiles each code
    /// action once at load; this port reads GML text, so a program is parsed
    /// on first run and reused after that.
    code_cache:
        std::cell::RefCell<HashMap<String, std::rc::Rc<Vec<gmvm::ast::Stmt>>>>,
    /// The frame's bounding boxes, computed once per frame and reused by every
    /// collision and distance query. The instances only move through the event
    /// runner, so a box computed after the motion phase is good for the frame.
    boxes_cache: std::cell::RefCell<Option<std::rc::Rc<Vec<(i32, crate::collision::Box2)>>>>,
    /// id -> cached box, rebuilt with `boxes_cache`. Collision probes walk
    /// every live instance, so looking the box up beats recomputing the
    /// origin-adjusted, rounded mask edges hundreds of times per frame.
    box_by_id: std::cell::RefCell<std::collections::HashMap<i32, crate::collision::Box2>>,
    /// GM's `keyboard_string`: typed characters since the game cleared it.
    pub keyboard_string: String,
    /// The key that is down (`keyboard_key`, the runner's `DAT_006c8670`): the
    /// last key pressed, cleared when that key is released.
    pub keyboard_key: u32,
    /// `keyboard_lastchar` and `keyboard_lastkey`.
    pub keyboard_lastchar: String,
    pub keyboard_lastkey: u32,
    /// The last mouse button the runner saw (`mouse_lastbutton`).
    pub mouse_lastbutton: Option<u32>,
    /// Sprite slot to name, for `sprite_get_name`.
    pub sprite_names: BTreeMap<i32, String>,
    /// Directional sprite pairs, filled by `index_facing_sprites`: sprite slot
    /// -> (left-facing, right-facing). The game swaps facing by hand in each
    /// object's own events (for NUBs, Alarm 2 sets sprite 16/19 toward the
    /// Monkey); there is no engine-level facing pass. The table is kept as
    /// indexed resource data — a frame must not overwrite a sprite an object
    /// selected in its own event.
    pub facing_pairs: BTreeMap<i32, (i32, i32)>,
    /// Sound slot to name: the DnD actions address sounds by index, the audio
    /// seam by name.
    pub sound_names: BTreeMap<i32, String>,
    /// The runner's built-in constants: `c_red`, `vk_left`, `ev_draw`, ...
    /// They are values in the runner's name table, not variables.
    pub constants: HashMap<String, f64>,
    /// This frame's drawing, in the order the Draw events asked for it.
    pub draw: crate::draw::DrawList,
    /// Set by action_restart_game; the frame loop's caller decides what to do.
    pub restart: bool,
    /// Set by action_end_game / game_end: the window closes.
    pub quit: bool,
    /// The relative flag of the action being run (CAction+0x4c through the
    /// runner's global at 0x0058f93c). Position-taking actions add the caller's
    /// position when it is set.
    pub action_relative: bool,
    /// The DnD action's checkbox column (`bool16`), whose meaning is the action
    /// type's own: "relative" for motion, "Filled" for draw-rectangle. Set per
    /// action by the dispatcher, like `action_relative`.
    pub action_checkbox: bool,
    /// True when an argument of the current action is a qualified instance
    /// reference (`Monkey.x`, `mp recov.x`) rather than an expression. Such a
    /// reference already names an absolute position; adding the caller again
    /// makes `precdraw`'s `action_move_to(mp recov.x, mp recov.y, relative)`
    /// walk off its panel and put the pet icon's `Monkey.x/y` create at the
    /// far edge of the view.
    pub action_param_resource: bool,
    /// The runner's score/lives/health globals.
    pub score: f64,
    pub lives: f64,
    pub health: f64,
    /// The game's registration id: the dword the runner's loader sets
    /// at boot and the MSAV writer carries into saves (field 2).
    pub game_id: u32,
    /// Whoever shows the game's message boxes. The auto host answers them, so a
    /// headless run keeps its place and can still say what the game asked.
    pub messages: Box<dyn crate::message::MessageHost>,
    /// The message box's style, which the game sets with `message_background`,
    /// `message_size`, `message_text_font` and friends before it shows one.
    pub message_style: crate::message::Style,
    /// The audio backend. The null one records calls, so a headless run proves
    /// the behaviour without a device.
    pub audio: Box<dyn crate::audio::Backend>,
    /// Sound resources, classified the runner's way.
    pub sounds: gmsnd::table::Table,
    /// Music extraction state: the file written per name.
    pub music: gmsnd::music::MusicPlayer,
    /// Where extracted music goes.
    pub audio_dir: std::path::PathBuf,
    /// Keyboard and mouse state for this frame, as the runner's 256-entry key
    /// table holds it.
    pub input: crate::frame::Input,
    /// Keys released since the last frame, for keyboard_check_released.
    pub released: Vec<u32>,
    /// Keys the outgoing room still reported as down at the moment of entry.
    /// The runner's room loader clears its key table, so these stay out of the
    /// new room until they are released and pressed again.
    pub stale_keys: std::collections::BTreeSet<u32>,
    /// Mouse buttons suppressed by the room-entry input reset until released.
    pub stale_mouse: std::collections::BTreeSet<u32>,
    /// The runner's random state (DAT_00589008), advanced by the same LCG:
    /// state = state * 0x8088405 + 1, result = (range * state) >> 32.
    pub rng: u32,
}

impl Default for World {
    fn default() -> Self {
        World {
            instances: Vec::new(),
            id_index: HashMap::new(),
            object_ids: Vec::new(),
            objects: Vec::new(),
            collision_table: None,
            // The runner's counter starts at 100000 and PRE-increments
            // (FUN_004aed84), so the first id is 100001.
            next_id: 100_001,
            next_ui_group: 1,
            clock: 0,
            room_change: None,
            pending_load: None,
            self_id: 0,
            other_id: 0,
            event_depth: 0,
            scripts: std::rc::Rc::new(HashMap::new()),
            sprites: BTreeMap::new(),
            current_room: None,
            room_order: Vec::new(),
            persistent: Vec::new(),
            restored: std::collections::BTreeSet::new(),
            room_width: 0,
            room_height: 0,
            views: crate::view::Views::default(),
            tiles: Vec::new(),
            resources: HashMap::new(),
            globals: HashMap::new(),
            keyboard_string: String::new(),
            keyboard_key: 0,
            keyboard_lastchar: String::new(),
            keyboard_lastkey: 0,
            mouse_over: std::collections::BTreeSet::new(),
            current_event: (0, -1),
            boxes_cache: std::cell::RefCell::new(None),
            box_by_id: std::cell::RefCell::new(std::collections::HashMap::new()),
            code_cache: std::cell::RefCell::new(HashMap::new()),
            mouse_lastbutton: None,
            sprite_names: BTreeMap::new(),
            facing_pairs: BTreeMap::new(),
            sound_names: BTreeMap::new(),
            constants: crate::constants::table(),
            draw: crate::draw::DrawList::default(),
            restart: false,
            quit: false,
            action_relative: false,
            action_checkbox: false,
            action_param_resource: false,
            score: 0.0,
            lives: 0.0,
            health: 0.0,
            game_id: 0u32,
            rng: 0,
            messages: Box::new(crate::message::AutoHost::new()),
            message_style: crate::message::Style::default(),
            audio: Box::new(gmsnd::backend::NullBackend::new()),
            sounds: gmsnd::table::Table::default(),
            music: gmsnd::music::MusicPlayer::default(),
            audio_dir: persistent_data_dir(),
            input: crate::frame::Input::empty(),
            released: Vec::new(),
            stale_keys: std::collections::BTreeSet::new(),
            stale_mouse: std::collections::BTreeSet::new(),
        }
    }
}

impl World {
    /// Pair every directional animation by name (`Enemywalk`/`EnemywalkR`,
    /// `MonkeyStandL`/`MonkeyStandR`, `MoopL`/`MoopR`, `walkl`/`walkr`). The
    /// old version only paired names containing "walk", which is why NPCs and
    /// other animated actors kept the sprite they were born with. The pairing
    /// is data-driven: no object list is involved, so a new NPC only needs the
    /// game's usual L/R suffix to be handled.
    pub fn index_facing_sprites(&mut self) {
        // Sprite names are NOT unique: the data has several resources named
        // `WalkL`/`WalkR` (Warrior 49x64, slime 41x34, ...). A name-only map
        // paired Warrior's 60 with the slime's 500, so walking flipped its
        // collision mask from 64px to 34px and the actor dropped into the
        // platform it had been standing on. Match the opposite-side candidate
        // by the sprite's own size instead; an ambiguous same-size candidate
        // is left unpaired rather than guessed.
        let mut by_name: BTreeMap<String, Vec<i32>> = BTreeMap::new();
        for (slot, name) in &self.sprite_names {
            by_name.entry(name.clone()).or_default().push(*slot);
        }
        let size = |slot: i32| {
            self.sprites
                .get(&slot)
                .map(|s| (s.width, s.height))
        };
        let pick = |name: &str, dims: Option<(f64, f64)>| -> Option<i32> {
            let dims = dims?;
            let mut found = by_name
                .get(name)?
                .iter()
                .copied()
                .filter(|slot| size(*slot) == Some(dims));
            let first = found.next()?;
            if found.next().is_some() {
                return None;
            }
            Some(first)
        };
        let names: Vec<(i32, String)> =
            self.sprite_names.iter().map(|(slot, name)| (*slot, name.clone())).collect();
        for (slot, name) in names {
            let dims = size(slot);
            let (left, right) = if let Some(stem) = name.strip_suffix('R') {
                let left_name = format!("{stem}L");
                let left = pick(&left_name, dims).or_else(|| {
                    if stem == name {
                        None
                    } else {
                        pick(stem, dims)
                    }
                });
                match left {
                    Some(left) => (left, slot),
                    None => continue,
                }
            } else if let Some(stem) = name.strip_suffix('r') {
                let left_name = format!("{stem}l");
                match pick(&left_name, dims) {
                    Some(left) => (left, slot),
                    None => continue,
                }
            } else if let Some(stem) = name.strip_suffix('L') {
                let right_name = format!("{stem}R");
                match pick(&right_name, dims) {
                    Some(right) => (slot, right),
                    None => continue,
                }
            } else if let Some(stem) = name.strip_suffix('l') {
                let right_name = format!("{stem}r");
                match pick(&right_name, dims) {
                    Some(right) => (slot, right),
                    None => continue,
                }
            } else {
                let right_name = format!("{name}R");
                match pick(&right_name, dims) {
                    Some(right) => (slot, right),
                    None => continue,
                }
            };
            if left != right {
                self.facing_pairs.insert(slot, (left, right));
            }
        }
        // Some NPCs do not follow the L/R suffix convention: the town's blue
        // mushroom uses `WalkLMu` (495) and `WalkRmush` (496). Pair the sprites
        // an object actually assigns from its own `action_sprite_set` events;
        // this is object-specific, so duplicate global names cannot cross-pair
        // it with an unrelated character.
        for def in &self.objects {
            let mut left = None;
            let mut right = None;
            for event in &def.events {
                for action in &event.actions {
                    if action.name != "action_sprite_set" {
                        continue;
                    }
                    let Some(sprite) = action
                        .str_params
                        .first()
                        .and_then(|value| value.trim().parse::<i32>().ok())
                    else {
                        continue;
                    };
                    let Some(name) = self.sprite_names.get(&sprite) else { continue };
                    let lower = name.to_ascii_lowercase();
                    let stem = lower.strip_prefix("walk").unwrap_or(&lower);
                    match stem.chars().next() {
                        Some('l') if left.is_none() => left = Some(sprite),
                        Some('r') if right.is_none() => right = Some(sprite),
                        _ => {}
                    }
                }
            }
            if let (Some(left), Some(right)) = (left, right) {
                if left != right && size(left) == size(right) {
                    self.facing_pairs.insert(left, (left, right));
                    self.facing_pairs.insert(right, (left, right));
                }
            }
        }
    }

    /// Whether an object belongs to the runner's Enemy collision class. This
    /// is the same class table the collision phase uses, not a second list of
    /// names. The table is built lazily for hand-made worlds.
    pub fn object_is_enemy(&mut self, object: usize) -> bool {
        if self.collision_table.is_none() {
            self.collision_table = Some(std::sync::Arc::new(
                crate::collision_table::CollisionTable::from_defs(&self.objects),
            ));
        }
        self.collision_table
            .as_ref()
            .and_then(|table| table.class_of(object))
            .map(|class| class == crate::collision_table::CollisionClass::Enemy)
            .unwrap_or(false)
    }

    /// Directories a game data file may live in. The first entry is the
    /// persistent save directory; the rest are the places a player naturally
    /// puts a downloaded `.sav`: beside the executable, beside the `.app`
    /// bundle (the macOS extraction directory), and the working directory.
    /// Without these, a save dropped next to MonkeyStory.app was invisible to
    /// the Load prompt even though `file_exists` was called on it.
    pub fn data_file_dirs(&self) -> Vec<PathBuf> {
        let mut dirs = vec![self.audio_dir.clone()];
        if let Ok(exe) = std::env::current_exe() {
            let mut dir = exe.parent().map(Path::to_path_buf);
            for _ in 0..4 {
                let Some(d) = dir else { break };
                dirs.push(d.clone());
                dir = d.parent().map(Path::to_path_buf);
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            dirs.push(cwd);
        }
        let mut seen = std::collections::BTreeSet::new();
        dirs.retain(|d| seen.insert(d.clone()));
        dirs
    }

    /// Resolve a game data file (`game_load`, `file_exists`) in the same order
    /// the player would look for it. Only existing files count, and the name
    /// is used exactly as typed: the runner's `file_exists` is
    /// `GetFileAttributesA` on the literal argument (`FUN_0040adc0` via
    /// `table_00560498`), so it never appends `.sav`.
    pub fn find_data_file(&self, name: &str) -> Option<PathBuf> {
        if name.trim().is_empty() {
            return None;
        }
        self.data_file_dirs()
            .iter()
            .map(|dir| dir.join(name))
            .find(|path| path.is_file())
    }

    /// No-op, kept only so callers/tests can pin the spawn coordinate.
    ///
    /// The runner does not settle spawns: its instance constructor
    /// (`004ab45c`) copies the spawn x/y, zeroes the speeds, computes the bbox
    /// and marks the instance alive — nothing lifts it out of a solid. The GML
    /// dump has no `place_free`, `move_contact_solid` or `move_contact_all`,
    /// and every `action_move_contact` is in a Collision/Step event, never in
    /// Create. An earlier port heuristic searched up to 96px upward for a free
    /// row and rewrote `y`/`yprevious`/`ystart`; that invented a runner
    /// behaviour and moved overlapping spawns (including the old enemy-solid
    /// case) away from their authored coordinates. Keep the entry point so the
    /// regression tests can call the same surface the spawners used, but never
    /// change the instance.
    pub fn settle_spawned_actor(&mut self, _id: i32) {}

    /// No-op: room entry must leave every instance at its authored position.
    pub fn settle_spawned_actors(&mut self) {}

    /// The sub-image count of the sprite an INSTANCE draws (its own
    /// `sprite_index`, or the nearest ancestor's when it has none). Used by the
    /// animation advance, which is per instance. An instance with no sprite
    /// never wraps (the runner skips the advance).
    pub fn sprite_frame_count(&self, id: i32) -> f64 {
        let Some(inst) = self.get_ref(id) else { return 0.0 };
        // An instance whose own `sprite_index` is -1 draws its parent's
        // sprite (`sprite_of`). Reading the raw field here returned 0 frames,
        // so an inherited-sprite child never advanced its image or fired
        // Animation End, even though it was visibly animating.
        let sprite = self.sprite_of(inst);
        self.frames_of_sprite(sprite)
    }

    /// The sub-image count of a SPRITE SLOT, for the draw_* builtins whose
    /// first argument is a sprite index rather than an instance.
    pub fn frames_of_sprite(&self, sprite: i32) -> f64 {
        if sprite < 0 {
            return 0.0;
        }
        self.sprites.get(&sprite).map(|s| s.frames as f64).unwrap_or(0.0)
    }

    pub fn create(&mut self, object: usize) -> i32 {
        let id = self.next_id;
        self.next_id += 1;
        let mut inst = Instance::new(id, object);
        if let Some(def) = self.objects.get(object) {
            inst.depth = def.depth;
            inst.visible = def.visible;
            inst.solid = def.solid;
            inst.persistent = def.persistent;
            // `sprite_index` starts as the object's own sprite (which is -1 when
            // it has none, even if a parent does). The draw walks the parent
            // chain when it is -1, but the *variable* is the object's own value,
            // and the game sets it constantly: facing, attacking, animating.
            inst.sprite_index = def.sprite;
        }
        self.invalidate_box_cache();
        self.id_index.insert(id, self.instances.len());
        if self.object_ids.len() <= object {
            self.object_ids.resize(object + 1, Vec::new());
        }
        self.object_ids[object].push(id);
        self.instances.push(inst);
        id
    }

    /// Rebuild the id → slot lookup after the instance vector is reordered or
    /// filtered. Every caller also invalidates the bbox cache.
    fn rebuild_id_index(&mut self) {
        self.id_index.clear();
        self.object_ids.clear();
        for (slot, inst) in self.instances.iter().enumerate() {
            self.id_index.insert(inst.id, slot);
            if self.object_ids.len() <= inst.object {
                self.object_ids.resize(inst.object + 1, Vec::new());
            }
            self.object_ids[inst.object].push(inst.id);
        }
    }

    /// Create an instance and give it the creator's UI plane. A window root
    /// (a negative-depth instance created from outside a window) starts a new
    /// plane; every component it creates inherits that plane, including the
    /// buttons a later alarm adds. This is the draw-order grouping for windows:
    /// the whole newer window is above the whole older one, not interleaved by
    /// the children's individual -12/-14 depths.
    pub fn create_from(&mut self, object: usize, parent: i32) -> i32 {
        let parent_group = self.get_ref(parent).map(|p| p.ui_group).unwrap_or(0);
        let depth = self.objects.get(object).map(|d| d.depth).unwrap_or(0.0);
        let root = parent_group == 0 && (-15.0..=-9.0).contains(&depth);
        let group = if root {
            let g = self.next_ui_group;
            self.next_ui_group += 1;
            g
        } else {
            parent_group
        };
        let id = self.create(object);
        if group != 0 {
            if let Ok(inst) = self.get(id) {
                inst.ui_group = group;
            }
        }
        id
    }

    /// Carry every open window with the camera after a follow. Window
    /// coordinates are room coordinates with `view_xview`/`view_yview` added;
    /// adding the same delta the camera moved keeps their screen position. The
    /// skill table and inventory do not have a Step that re-adds the view, so
    /// without this common pass they slid away as soon as the player walked.
    pub fn carry_windows_across_camera(&mut self, old: (f64, f64), new: (f64, f64)) {
        let (dx, dy) = (new.0 - old.0, new.1 - old.1);
        if dx == 0.0 && dy == 0.0 {
            return;
        }
        self.invalidate_box_cache();
        for inst in self.instances.iter_mut().filter(|i| i.alive && i.ui_group != 0) {
            inst.x += dx;
            inst.y += dy;
            inst.xprevious += dx;
            inst.yprevious += dy;
            inst.xstart += dx;
            inst.ystart += dy;
        }
    }

    /// The root of every open UI window: its group's lowest instance id (the
    /// window object is created before its components). Used to carry the whole
    /// window along when the root moves in End Step.
    pub fn window_roots(&self) -> Vec<(u32, i32, f64, f64)> {
        let mut roots: BTreeMap<u32, (i32, f64, f64)> = BTreeMap::new();
        for i in self.instances.iter().filter(|i| i.alive && i.ui_group != 0) {
            roots
                .entry(i.ui_group)
                .and_modify(|r| {
                    if i.id < r.0 {
                        *r = (i.id, i.x, i.y);
                    }
                })
                .or_insert((i.id, i.x, i.y));
        }
        roots.into_iter().map(|(g, (id, x, y))| (g, id, x, y)).collect()
    }

    /// Carry a window's components with its root when the root moves during
    /// End Step. `Stats` (object 53) positions itself from `statsbarthi` in
    /// 3/2, after every child's 3/0 has already copied the previous root
    /// position. Without this pass the stat drawer and buttons are drawn at
    /// the mouse-spawn position for one frame and snap to the window on the
    /// next — the reported "stat numbers flash in from another spot". The
    /// instance already at the new root (the drag handle that moved it) is not
    /// shifted again; its own Step puts it back at the root next frame anyway.
    pub fn settle_window_children(&mut self, before: &[(u32, i32, f64, f64)]) {
        let current: BTreeMap<u32, (i32, f64, f64)> =
            self.window_roots().into_iter().map(|(g, id, x, y)| (g, (id, x, y))).collect();
        let mut shifts: Vec<(u32, i32, f64, f64, f64, f64)> = Vec::new();
        for &(group, root, old_x, old_y) in before {
            let Some(&(id, new_x, new_y)) = current.get(&group) else {
                continue;
            };
            if id != root {
                continue;
            }
            let (dx, dy) = (new_x - old_x, new_y - old_y);
            if dx != 0.0 || dy != 0.0 {
                shifts.push((group, root, new_x, new_y, dx, dy));
            }
        }
        if shifts.is_empty() {
            return;
        }
        self.invalidate_box_cache();
        for inst in self.instances.iter_mut().filter(|i| i.alive && i.ui_group != 0) {
            for &(group, root, new_x, new_y, dx, dy) in &shifts {
                if inst.ui_group != group || inst.id == root {
                    continue;
                }
                // The driver that the root follows is already at the new root.
                if inst.x == new_x && inst.y == new_y {
                    continue;
                }
                inst.x += dx;
                inst.y += dy;
            }
        }
    }

    /// Finish a `game_load` once the target room exists. `game_load` can only
    /// ask for the room; the binary rebuilds it and then calls this before the
    /// next frame. Restoring here, after Room Start, is what makes a save
    /// actually resume the game: the old loader restored the three counters and
    /// the room index but left every instance at its room-start default.
    ///
    /// Instances are matched by object slot and creation order, so the ids of
    /// the room's own instances survive and variables that point at them remain
    /// valid. Extra saved instances are created; extra live ones are destroyed.
    pub fn apply_pending_load(&mut self) -> bool {
        let Some(save) = self.pending_load.clone() else { return false };
        if self.current_room != Some(save.room) {
            // The caller changed its mind about the room; keep the save for the
            // room it names.
            self.pending_load = Some(save);
            return false;
        }
        self.pending_load = None;
        // The reload dispatch clears the input tables before rebuilding
        // (`FUN_0053e51c` -> `FUN_00513eb8`). The save carries no input state,
        // so nothing the player held in the old room survives into the load.
        self.reset_input();
        self.score = save.score;
        self.lives = save.lives;
        self.health = save.health;
        self.clock = save.frame;

        // Named globals first: they are the port extension and carry the real
        // variable names. The numeric list is the original layout; map its
        // resource ids back to names where it can, without overwriting a named
        // value.
        for (index, (name, value, text)) in save.named_globals.iter().enumerate() {
            let v = if text.is_empty() && !save.string_globals.contains(&index) {
                Value::Real(*value)
            } else {
                Value::Str(text.as_str().into())
            };
            self.globals.insert(name.clone(), v);
        }
        let by_slot: std::collections::HashMap<u32, String> = self
            .resources
            .iter()
            .filter(|(_, slot)| **slot >= 0.0)
            .map(|(name, slot)| (*slot as u32, name.clone()))
            .collect();
        for (id, value) in &save.globals {
            if *id == 0 {
                continue;
            }
            if let Some(name) = by_slot.get(id) {
                self.globals.entry(name.clone()).or_insert(Value::Real(*value));
            }
        }

        let mut available: std::collections::BTreeMap<usize, std::collections::VecDeque<i32>> =
            std::collections::BTreeMap::new();
        for inst in self.instances.iter().filter(|i| i.alive) {
            available.entry(inst.object).or_default().push_back(inst.id);
        }
        for (index, (object, x, y, vars)) in save.instances.iter().enumerate() {
            if *object >= self.objects.len() {
                continue;
            }
            let reused = available.get_mut(object).and_then(|q| q.pop_front());
            let id = match reused {
                Some(id) => id,
                None => self.create(*object),
            };
            let default_sprite = self.objects.get(*object).map(|o| o.sprite).unwrap_or(-1);
            let Ok(inst) = self.get(id) else { continue };
            inst.x = *x;
            inst.y = *y;
            if let Some(s) = save.instance_state.get(index) {
                // The runner's FUN_004ab990 dump: motion, facing sprite,
                // animation phase and every alarm survive the load. Zeroing
                // them here made a timed buff or attack chain silently vanish.
                inst.xstart = s.xstart;
                inst.ystart = s.ystart;
                inst.xprevious = s.xprevious;
                inst.yprevious = s.yprevious;
                inst.hspeed = s.hspeed;
                inst.vspeed = s.vspeed;
                inst.last_direction = s.last_direction;
                inst.gravity = s.gravity;
                inst.gravity_direction = s.gravity_direction;
                inst.friction = s.friction;
                inst.sprite_index = s.sprite_index;
                inst.image_index = s.image_index;
                inst.image_speed = s.image_speed;
                inst.image_xscale = s.image_xscale;
                inst.image_yscale = s.image_yscale;
                inst.angle = s.angle;
                inst.depth = s.depth;
                inst.visible = s.visible;
                inst.solid = s.solid;
                inst.persistent = s.persistent;
                inst.alarms = s.alarms;
            } else {
                // A save made before the extension only carried x/y/vars.
                inst.xstart = *x;
                inst.ystart = *y;
                inst.xprevious = *x;
                inst.yprevious = *y;
                inst.hspeed = 0.0;
                inst.vspeed = 0.0;
                inst.last_direction = 0.0;
                inst.sprite_index = default_sprite;
                inst.image_index = 0.0;
                inst.image_speed = 1.0;
                inst.alarms = [-1; crate::instance::ALARM_COUNT];
            }
            inst.alive = true;
            inst.vars.clear();
            for (var_index, (name, value, text)) in vars.iter().enumerate() {
                // An empty string carries no text in the original layout; the
                // port's MSVT extension records which empty values were
                // strings so a loaded form's `amount`/`txt` stay strings.
                let v = if text.is_empty() && !save.string_vars.contains(&(index, var_index)) {
                    Value::Real(*value)
                } else {
                    Value::Str(text.as_str().into())
                };
                inst.vars.insert(name.clone(), v);
            }
        }
        let leftovers: Vec<i32> = available.into_values().flatten().collect();
        for id in leftovers {
            self.destroy(id);
        }
        self.purge_dead();
        self.invalidate_box_cache();
        true
    }

    pub fn get(&mut self, id: i32) -> Result<&mut Instance, Error> {
        // A mutable instance is about to change (position, sprite, scale), and
        // the bbox cache is keyed on exactly those fields. Dropping it here
        // covers every caller that moves an instance through `get`; the frame's
        // direct motion loop invalidates separately.
        self.invalidate_box_cache();
        let slot = *self.id_index.get(&id).ok_or(Error::Message("no such instance"))?;
        let inst = self.instances.get_mut(slot).ok_or(Error::Message("no such instance"))?;
        // The index can be one behind a freshly destroyed record until the
        // frame's purge; only the dead self stays addressable during an event.
        if inst.id != id || (!inst.alive && !(self.event_depth > 0 && id == self.self_id)) {
            return Err(Error::Message("no such instance"));
        }
        Ok(inst)
    }

    pub fn get_ref(&self, id: i32) -> Option<&Instance> {
        let slot = *self.id_index.get(&id)?;
        let inst = self.instances.get(slot)?;
        if inst.id != id || (!inst.alive && !(self.event_depth > 0 && id == self.self_id)) {
            return None;
        }
        Some(inst)
    }

    /// Is this the record of an instance destroyed earlier in the current
    /// event, kept readable because the rest of its action list still runs?
    pub fn is_dead_self(&self, id: i32) -> bool {
        self.event_depth > 0
            && id == self.self_id
            && self.id_index.get(&id).and_then(|s| self.instances.get(*s))
                .map(|i| i.id == id && !i.alive).unwrap_or(false)
    }

    /// Destroy: the runner marks the instance dead. The memory (and therefore
    /// its position/variables) stays valid until the frame's action list has
    /// finished, which is what lets a death chain create its loot relative to
    /// the corpse even after `action_kill_object`. `purge_dead` drops those
    /// records at the end of the frame, so lookups and draws never see them.
    pub fn destroy(&mut self, id: i32) {
        self.invalidate_box_cache();
        if let Some(slot) = self.id_index.get(&id).copied() {
            if let Some(inst) = self.instances.get_mut(slot) {
                if inst.id == id {
                    inst.alive = false;
                }
            }
        }
    }

    /// Drop the dead records `destroy` kept for the rest of the current frame.
    pub fn purge_dead(&mut self) {
        if self.instances.iter().any(|i| !i.alive) {
            self.invalidate_box_cache();
            self.instances.retain(|i| i.alive);
            self.rebuild_id_index();
        }
    }

    /// The object slot and creation slot of an id, in O(1).
    pub fn object_and_slot(&self, id: i32) -> Option<(usize, usize)> {
        let slot = *self.id_index.get(&id)?;
        self.instances.get(slot).map(|i| (i.object, slot))
    }

    /// The ids of instances of one object, in creation order, as of the last
    /// mutation. Event phases filter out ones destroyed mid-phase themselves.
    pub fn ids_of_object(&self, object: usize) -> &[i32] {
        self.object_ids.get(object).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Live instances in creation order (the runner's slot order).
    /// Take the persistent instances out of the world, for the next room.
    pub fn take_persistent(&mut self) -> Vec<Instance> {
        let (persistent, rest): (Vec<Instance>, Vec<Instance>) = self
            .instances
            .drain(..)
            .partition(|i| i.persistent && i.alive);
        self.invalidate_box_cache();
        self.instances = rest;
        self.rebuild_id_index();
        persistent
    }

    /// Re-attach persistent instances the previous room carried over.
    pub fn restore_persistent(&mut self, carried: Vec<Instance>) {
        self.invalidate_box_cache();
        for mut inst in carried {
            inst.alive = true;
            // The id counter is game-wide in the runner, not per room. A fresh
            // World starts at 100001 again, so without this a carried
            // persistent instance and the next room's first newborn would share
            // an id; get_ref then resolves the stale one and the newborn is
            // unreachable.
            self.next_id = self.next_id.max(inst.id.saturating_add(1));
            self.restored.insert(inst.id);
            self.instances.push(inst);
        }
        self.rebuild_id_index();
    }

    /// Take the carried-in ids for this room's Create pass. The runner runs
    /// Create only for instances whose +0x108 flag is clear; persistent
    /// instances carried in already had theirs.
    pub fn take_restored(&mut self) -> std::collections::BTreeSet<i32> {
        std::mem::take(&mut self.restored)
    }

    pub fn live(&self) -> impl Iterator<Item = &Instance> {
        self.instances.iter().filter(|i| i.alive)
    }

    pub fn count(&self) -> usize {
        self.instances.iter().filter(|i| i.alive).count()
    }

    /// Take the audio backend out, for a caller that is about to build the next
    /// room's world and wants the same player to keep going.
    pub fn audio_for_handover(&mut self) -> Box<dyn crate::audio::Backend> {
        std::mem::replace(&mut self.audio, Box::new(gmsnd::backend::NullBackend::new()))
    }

    /// Where a room sits in the room order, if it is in it.
    pub fn room_position(&self, room: i32) -> Option<usize> {
        self.room_order.iter().position(|r| *r == room)
    }

    /// `room_first`: the first room in the order.
    pub fn room_first(&self) -> Option<i32> {
        self.room_order.first().copied()
    }

    /// `room_last`: the last room in the order.
    pub fn room_last(&self) -> Option<i32> {
        self.room_order.last().copied()
    }

    /// The room `room_goto_next` goes to, or `None` at the end of the order.
    pub fn room_next(&self, room: i32) -> Option<i32> {
        let at = self.room_position(room)?;
        self.room_order.get(at + 1).copied()
    }

    /// The room `room_goto_previous` goes to, or `None` at the start.
    pub fn room_previous(&self, room: i32) -> Option<i32> {
        let at = self.room_position(room)?;
        at.checked_sub(1).and_then(|i| self.room_order.get(i).copied())
    }

    /// A parameter written as a resource reference: the name of an object and
    /// one of its variables, like `mp recov.x`. The game has objects whose names
    /// contain a space (`mp recov`, `mprecovinc`), so this text is *not* an
    /// expression GameMaker could compile either; the runner takes it as a
    /// reference to the first instance of that object rather than as code.
    pub fn resource_reference(&mut self, text: &str) -> Option<Value> {
        let (object, field) = text.rsplit_once('.')?;
        let (object, field) = (object.trim(), field.trim());
        if object.is_empty() || field.is_empty() || object.contains(|c: char| c.is_ascii_digit()) {
            return None;
        }
        if !self.objects.iter().any(|d| d.name == object) {
            return None;
        }
        // An object with no live instance reads 0, which is what GameMaker does
        // with `obj.var` when there is nothing of that object in the room.
        self.object_get(object, field, None).ok()
    }

    /// The three variables the runner keeps in globals rather than in the
    /// instance table: `score`, `lives` and `health`. They matter because the
    /// game writes them from *other* instances — a monster's damage runs
    /// `action_set_health("-Monkey.damagetaken", relative)` — so they belong to
    /// the world, not to whoever happened to be the caller.
    pub fn world_variable(&self, name: &str) -> Option<Value> {
        Some(Value::Real(match name {
            "score" => self.score,
            "lives" => self.lives,
            "health" => self.health,
            // `room` is GameMaker's current-room global; assigning it is a
            // warp (`set_world_variable`), and reading it must return the same
            // room index rather than an unset user variable.
            "room" => self.current_room.unwrap_or(0) as f64,
            _ => return None,
        }))
    }

    /// Write one of those, answering whether the name was one of them. A bare
    /// write to `room` is the other global the game makes: GM8's manual, on
    /// `room` — *"You can change the room by assigning a value to it"* — so the
    /// assignment sets the pending room change, exactly as `room_goto` does.
    pub fn set_world_variable(&mut self, name: &str, value: &Value) -> Result<bool, Error> {
        let Value::Real(n) = value else { return Ok(false) };
        match name {
            "score" => self.score = *n,
            "lives" => {
                // FUN_00520a3c rounds the assigned count through the runner's
                // x87 round and, only when a positive count crosses to under
                // one, dispatches No More Lives (7,6) to every live instance.
                let old = self.lives;
                self.lives = n.round_ties_even();
                if old > 0.0 && self.lives < 1.0 {
                    let ids: Vec<i32> = self.live().map(|i| i.id).collect();
                    for id in ids {
                        crate::events::dispatch(self, id, 7, 6)?;
                    }
                }
            }
            "health" => {
                // orphan_00520ad0: no rounding (health is a double), and No
                // More Health (7,9) only on the positive-to-`<= 0` crossing.
                let old = self.health;
                self.health = *n;
                if old > 0.0 && self.health <= 0.0 {
                    let ids: Vec<i32> = self.live().map(|i| i.id).collect();
                    for id in ids {
                        crate::events::dispatch(self, id, 7, 9)?;
                    }
                }
            }
            "room" => self.room_change = Some(*n as i32),
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// A built-in variable whose value is computed rather than stored. The
    /// bounding box is the one the game's own code reads (`Monkey.bbox_bottom`
    /// decides whether a ledge opens), and GameMaker's edges are inclusive,
    /// which is what `collision::bbox` already returns.
    pub fn computed_var(&self, id: i32, name: &str) -> Option<Value> {
        if name == "xstart" || name == "ystart" {
            let inst = self.get_ref(id)?;
            return Some(Value::Real(if name == "xstart" { inst.xstart } else { inst.ystart }));
        }
        // The sprite's own size, which is what `sprite_width`/`sprite_height`
        // report — not the scaled box the collision code uses.
        if matches!(name, "sprite_width" | "sprite_height") {
            let inst = self.get_ref(id)?;
            let info = self.sprites.get(&self.sprite_of(inst))?;
            return Some(Value::Real(match name {
                "sprite_width" => info.width,
                _ => info.height,
            }));
        }
        let b = self.bbox_of(id)?;
        Some(Value::Real(match name {
            "bbox_left" => b.left,
            "bbox_right" => b.right,
            "bbox_top" => b.top,
            "bbox_bottom" => b.bottom,
            _ => return None,
        }))
    }

    /// The sound resource at a slot, which `action_if_sound` and the sound
    /// actions address by index.
    pub fn sound_name(&self, slot: i32) -> Option<String> {
        self.sound_names.get(&slot).cloned()
    }

    /// Would `id` collide if it stood at `(x, y)`? `against_all` is the DnD
    /// "against: all objects" flag; otherwise only solid instances count, which
    /// is what `FUN_004e4c88` checks. The caller is never its own obstacle.
    ///
    /// The test is the runner's precise one: bbox first, then the sprite mask.
    /// The bbox-only version stopped `action_move_contact` as soon as a corner
    /// of the caller's box touched a platform, which is what left enemies
    /// clinging to platform corners instead of walking off them.
    pub fn collides_at(&self, id: i32, x: f64, y: f64, against_all: bool) -> bool {
        let Some(me) = self.get_ref(id) else { return false };
        let Some(probe) = self.mask_box_at(me, x, y) else { return false };
        for other in self.live() {
            if other.id == id {
                continue;
            }
            if !against_all && !other.solid {
                continue;
            }
            // The solid flag answers "can this block movement", but the game's
            // new base classes say enemies do not physically collide with one
            // another or with the player. `action_move_contact` and `place_free`
            // both come through here; without this check a landing enemy would
            // stop on top of another solid enemy, and the player would be
            // blocked by an invisible Nubv2.
            if let Some(table) = &self.collision_table {
                if table.class_blocks(me.object, other.object) {
                    continue;
                }
            }
            // `other` is tested at its own position, so the per-frame id cache
            // has the exact box already; recomputing the origin-adjusted mask
            // edges for every candidate was the frame's hottest collision cost.
            let Some(b) = self.bbox_of(other.id) else { continue };
            if probe.overlaps(&b) && self.masks_overlap_at(me, x, y, other, other.x, other.y) {
                return true;
            }
        }
        false
    }

    /// `place_free`: is there no SOLID instance at `(x, y)`? This is the
    /// object-0 branch of `action_if_empty` (`FUN_004e4948`), which the game
    /// uses for ground/ledge checks.
    pub fn place_free_at(&self, id: i32, x: f64, y: f64) -> bool {
        !self.collides_at(id, x, y, false)
    }

    /// `place_empty`: is there no instance at all at `(x, y)`? This is the
    /// non-zero branch of `action_if_empty` (`FUN_004e48b4`). The runner does
    /// not filter this by the action's object argument; it tests every live
    /// instance.
    pub fn place_empty_at(&self, id: i32, x: f64, y: f64) -> bool {
        !self.collides_at(id, x, y, true)
    }

    /// The caller's box moved to `(x, y)`, tested against instances of `object`
    /// (-3 for any). This is `place_meeting`: the same precise test the runner's
    /// `0x4ad1a0` / `0x4ac734` cores use.
    pub fn meeting_at(&self, caller: i32, x: f64, y: f64, object: i32) -> bool {
        let Some(inst) = self.get_ref(caller) else { return false };
        let Some(mine) = self.mask_box_at(inst, x, y) else { return false };
        for other in self.live() {
            if other.id == caller {
                continue;
            }
            // A GML object argument can be an object index (and then a parent
            // includes its children), a concrete instance id (>= 100000, the
            // runner's id space), or -3 for every instance. Other negatives
            // select nothing, exactly as the runner's object table does.
            if !self.object_matches(other.object, object)
                && !(object >= 100_000 && other.id == object)
            {
                continue;
            }
            let Some(b) = self.bbox_of(other.id) else { continue };
            if mine.overlaps(&b) && self.masks_overlap_at(inst, x, y, other, other.x, other.y) {
                return true;
            }
        }
        false
    }

    /// The mask record an instance uses for its current sub-image. A sprite
    /// with `transparent` masks has one per frame; `FUN_004a4d84` converts the
    /// frame index with `% frame_count`, and the value it receives comes from
    /// `FUN_004238e8` — floor, not round (0x004034a4 switches x87 to
    /// truncation, then negative values decrement). The renderer also picks
    /// `subimg.floor()`, so rounding here tested a different frame's mask than
    /// the one drawn.
    fn mask_for<'a>(&self, inst: &Instance, info: &'a SpriteInfo) -> Option<&'a MaskData> {
        if info.masks.len() <= 1 {
            return info.masks.first();
        }
        let frame = inst.image_index.floor() as i64;
        let index = frame.rem_euclid(info.masks.len() as i64) as usize;
        info.masks.get(index).or_else(|| info.masks.first())
    }

    /// Is `(x, y)` inside this instance's precise mouse mask? The runner's
    /// `FUN_004ac734(inst, 1, ..., mouse_x, mouse_y)` takes the bbox branch and
    /// then tests the current frame's mask; the port used to stop at the bbox,
    /// so clicks in a sprite's transparent corner still hit the instance.
    fn point_in_instance(&self, inst: &Instance, x: f64, y: f64) -> bool {
        let Some(box2) = self.bbox_of_inst(inst) else { return false };
        if x < box2.left || x > box2.right || y < box2.top || y > box2.bottom {
            return false;
        }
        let sprite = self.mask_of(inst);
        let Some(info) = self.sprites.get(&sprite) else { return true };
        let Some(mask) = self.mask_for(inst, info) else { return true };
        if mask.width == 0
            || mask.height == 0
            || mask.pixels.len() != mask.width * mask.height
        {
            return true;
        }
        let xs = inst.image_xscale;
        let ys = inst.image_yscale;
        if xs == 0.0 || ys == 0.0 {
            return false;
        }
        // The pixel grid is indexed from the sprite's top-left corner. The
        // mask bbox (left/top/right/bottom) is only the broad-phase rectangle;
        // subtracting it here shifted the ink of sprites whose mask starts
        // below/right of their origin (the teleporter's plate) out of reach.
        let px = (x - inst.x) / xs + info.xorigin;
        let py = (y - inst.y) / ys + info.yorigin;
        if px < 0.0 || py < 0.0 || px >= mask.width as f64 || py >= mask.height as f64 {
            return false;
        }
        let ix = px.floor() as usize;
        let iy = py.floor() as usize;
        mask.pixels[iy * mask.width + ix] != 0
    }

    /// The pixel half of a collision test: `a` is placed at `(ax, ay)`.
    /// Missing masks fall back to the bbox result (true), matching the
    /// runner's "no mask means the broad phase decides" path.
    fn masks_overlap_at(
        &self,
        a: &Instance,
        ax: f64,
        ay: f64,
        b: &Instance,
        bx: f64,
        by: f64,
    ) -> bool {
        let (sa, sb) = (self.mask_of(a), self.mask_of(b));
        let (Some(ma), Some(mb)) = (self.sprites.get(&sa), self.sprites.get(&sb)) else {
            return true;
        };
        let (Some(ka), Some(kb)) = (self.mask_for(a, ma), self.mask_for(b, mb)) else {
            return true;
        };
        if ka.pixels.len() != ka.width * ka.height || kb.pixels.len() != kb.width * kb.height {
            return true;
        }
        let (axs, ays) = (a.image_xscale, a.image_yscale);
        let (bxs, bys) = (b.image_xscale, b.image_yscale);
        if axs == 0.0 || ays == 0.0 || bxs == 0.0 || bys == 0.0 {
            return false;
        }
        // World-space mask boxes. The pixel arrays are in sprite coordinates,
        // indexed from the sprite's top-left corner, so the overlap is walked
        // in world space and each coordinate is mapped back through the
        // instance's own position/scale/origin. Mask bbox offsets are NOT a
        // pixel-array origin: teleshaper's bbox starts at (7,122) inside a
        // 65x136 pixel grid.
        // A mask's bbox offsets are in sprite pixel-array coordinates
        // (FUN_004aa958 subtracts the sprite origin from every edge), so
        // world space is `position + (offset - origin) * scale`. The pixel
        // indices below add the origin back when mapping a world coordinate
        // to the pixel array; the scan window must use the same convention,
        // or a non-zero origin shifts the tested pixels away from the real
        // ink and overlaps are missed.
        let abox = crate::collision::Box2 {
            left: ax + (ka.left - ma.xorigin) * axs,
            top: ay + (ka.top - ma.yorigin) * ays,
            right: ax + (ka.right + 1.0 - ma.xorigin) * axs,
            bottom: ay + (ka.bottom + 1.0 - ma.yorigin) * ays,
        };
        let bbox = crate::collision::Box2 {
            left: bx + (kb.left - mb.xorigin) * bxs,
            top: by + (kb.top - mb.yorigin) * bys,
            right: bx + (kb.right + 1.0 - mb.xorigin) * bxs,
            bottom: by + (kb.bottom + 1.0 - mb.yorigin) * bys,
        };
        let x0 = abox.left.max(bbox.left).ceil();
        let y0 = abox.top.max(bbox.top).ceil();
        let x1 = abox.right.min(bbox.right).floor();
        let y1 = abox.bottom.min(bbox.bottom).floor();
        if x1 < x0 || y1 < y0 {
            return false;
        }
        let mut y = y0;
        while y <= y1 {
            let mut x = x0;
            while x <= x1 {
                let ia = (((y - ay) / ays + ma.yorigin).floor() as i64 * ka.width as i64
                    + ((x - ax) / axs + ma.xorigin).floor() as i64) as isize;
                let ib = (((y - by) / bys + mb.yorigin).floor() as i64 * kb.width as i64
                    + ((x - bx) / bxs + mb.xorigin).floor() as i64) as isize;
                if ia >= 0
                    && ib >= 0
                    && (ia as usize) < ka.pixels.len()
                    && (ib as usize) < kb.pixels.len()
                    && ka.pixels[ia as usize] != 0
                    && kb.pixels[ib as usize] != 0
                {
                    return true;
                }
                x += 1.0;
            }
            y += 1.0;
        }
        false
    }

    /// The full test: boxes first, then masks.
    pub fn collides(&self, a: i32, b: i32) -> bool {
        let (Some(box_a), Some(box_b)) = (self.bbox_of(a), self.bbox_of(b)) else {
            return false;
        };
        if !box_a.overlaps(&box_b) {
            return false;
        }
        let (Some(inst_a), Some(inst_b)) = (self.get_ref(a), self.get_ref(b)) else {
            return false;
        };
        self.masks_overlap_at(inst_a, inst_a.x, inst_a.y, inst_b, inst_b.x, inst_b.y)
    }

    /// Resolve `who` to an instance id.
    fn who(&self, who: Who) -> i32 {
        match who {
            Who::Self_ => self.self_id,
            Who::Other => self.other_id,
            // Global accesses are intercepted before this resolver; id 0 is
            // the room-creation scope if one ever reaches it.
            Who::Global => 0,
        }
    }

    /// Instances of an object and its descendants — what `with (object)` means.
    /// A room-level or view variable, if `name` is one.
    ///
    /// The runner's variable table (the string block at file offset 0x122864)
    /// lists exactly these names; `room_set_view` at 0x0057045c is what fixes
    /// the field each one maps to.
    fn view_var(&self, name: &str, index: Option<u32>) -> Option<Value> {
        // The runner's accessors clamp every index outside 0..7 to view 0, not
        // to a zero answer. The same clamp is used by the setters below.
        let i = index.unwrap_or(0) as usize;
        let i = if i < self.views.list.len() { i } else { 0 };
        let v = self.views.list.get(i);
        Some(match name {
            "view_enabled" => Value::Real(if self.views.enabled { 1.0 } else { 0.0 }),
            "view_current" => Value::Real(self.views.current as f64),
            "view_visible" => Value::Real(if v.map(|v| v.visible).unwrap_or(false) { 1.0 } else { 0.0 }),
            "view_xview" => Value::Real(v.map(|v| v.xview).unwrap_or(0) as f64),
            "view_yview" => Value::Real(v.map(|v| v.yview).unwrap_or(0) as f64),
            "view_wview" => Value::Real(v.map(|v| v.wview).unwrap_or(0) as f64),
            "view_hview" => Value::Real(v.map(|v| v.hview).unwrap_or(0) as f64),
            "view_xport" => Value::Real(v.map(|v| v.xport).unwrap_or(0) as f64),
            "view_yport" => Value::Real(v.map(|v| v.yport).unwrap_or(0) as f64),
            "view_wport" => Value::Real(v.map(|v| v.wport).unwrap_or(0) as f64),
            "view_hport" => Value::Real(v.map(|v| v.hport).unwrap_or(0) as f64),
            "view_angle" => Value::Real(v.map(|v| v.angle).unwrap_or(0.0)),
            "view_hborder" => Value::Real(v.map(|v| v.hborder).unwrap_or(0) as f64),
            "view_vborder" => Value::Real(v.map(|v| v.vborder).unwrap_or(0) as f64),
            "view_hspeed" => Value::Real(v.map(|v| v.hspeed).unwrap_or(0) as f64),
            "view_vspeed" => Value::Real(v.map(|v| v.vspeed).unwrap_or(0) as f64),
            "view_object" => Value::Real(v.map(|v| v.object).unwrap_or(-1) as f64),
            _ => return None,
        })
    }

    /// Write a room-level or view variable. Returns false when the name is not
    /// one, so the caller falls through to the instance's own variables.
    fn set_view_var(&mut self, name: &str, index: Option<u32>, value: f64) -> bool {
        if name == "view_enabled" {
            self.views.enabled = value >= 0.5;
            return true;
        }
        if name == "view_current" {
            // view_current is read-only in the runner.
            return true;
        }
        let i = index.unwrap_or(0) as usize;
        let i = if i < self.views.list.len() { i } else { 0 };
        if self.views.list.is_empty() {
            return false;
        }
        let v = &mut self.views.list[i];
        let n = value as i32;
        match name {
            "view_visible" => v.visible = value >= 0.5,
            "view_xview" => v.xview = n,
            "view_yview" => v.yview = n,
            "view_wview" => v.wview = n,
            "view_hview" => v.hview = n,
            "view_xport" => v.xport = n,
            "view_yport" => v.yport = n,
            "view_wport" => v.wport = n,
            "view_hport" => v.hport = n,
            "view_angle" => v.angle = value,
            "view_hborder" => v.hborder = n,
            "view_vborder" => v.vborder = n,
            "view_hspeed" => v.hspeed = n,
            "view_vspeed" => v.vspeed = n,
            "view_object" => v.object = n,
            _ => return false,
        }
        true
    }

    /// Advance the room's views by one step, following the object each names.
    /// `FUN_004beca4` is called by `FUN_004bf830` after the Draw events and
    /// before the draw list is presented. The object lookup is parent-inclusive
    /// for an object index, and exact for a concrete instance id (>= 100000),
    /// which is what the runner's two branches do.
    pub fn update_views(&mut self) {
        let (w, h) = (self.room_width as i32, self.room_height as i32);
        let targets: std::collections::BTreeMap<i32, Option<(f64, f64)>> = self
            .views
            .list
            .iter()
            .map(|v| (v.object, self.view_target(v.object)))
            .collect();
        crate::view::update(&mut self.views, w, h, &|object| {
            targets.get(&object).copied().flatten()
        });
    }

    fn view_target(&self, object: i32) -> Option<(f64, f64)> {
        if object < 0 {
            return None;
        }
        let found = if object >= 100_000 {
            self.live().find(|i| i.id == object)
        } else {
            self.live().find(|i| self.object_matches(i.object, object))
        };
        found.map(|i| (i.x, i.y))
    }

    pub fn of_object(&self, object: usize) -> Vec<i32> {
        // FUN_004e40f0's >= 100000 branch counts the one instance with that
        // id; object_matches works on object slots, so this branch belongs
        // here, not in a comparison of the slot with the id.
        if object >= 100_000 {
            return self.live().filter(|i| i.id == object as i32).map(|i| i.id).collect();
        }
        let mut out = Vec::new();
        for inst in self.live() {
            if self.object_matches(inst.object, object as i32) {
                out.push(inst.id);
            }
        }
        out
    }

    /// Does an instance of `actual` answer a query for `wanted`? The runner
    /// files every instance under each object in its parent chain
    /// (`FUN_004ad930` walks `CObject+0x14`), so a query for a parent includes
    /// its children. `-3` is `all`, a concrete instance id (>= 100000) is
    /// exact, and any other negative object selects nothing.
    pub fn object_matches(&self, actual: usize, wanted: i32) -> bool {
        if wanted == -3 {
            return true;
        }
        if wanted < 0 {
            return false;
        }
        // Concrete instance ids are handled by `of_object`/the callers that
        // accept an id; this predicate only knows object slots.
        if wanted >= 100_000 {
            return false;
        }
        let mut o = actual as i32;
        let mut guard = 0;
        while guard < 64 {
            guard += 1;
            if o == wanted {
                return true;
            }
            match self.objects.get(o as usize) {
                Some(def) if def.parent >= 0 => o = def.parent,
                _ => return false,
            }
        }
        false
    }

    /// The current instance's sub-image, for `draw_sprite`'s -1.
    pub fn self_image_index(&self) -> f64 {
        self.get_ref(self.self_id).map(|i| i.image_index).unwrap_or(0.0)
    }

    /// The sprite index an instance draws with: its own object's, or the
    /// nearest ancestor's when the object has none.
    pub fn sprite_of(&self, inst: &Instance) -> i32 {
        // The instance's own `sprite_index` wins when it has one: the game sets
        // it for every facing and every attack. The object chain is the fallback,
        // which is what the runner does when the value is -1.
        if inst.sprite_index >= 0 {
            return inst.sprite_index;
        }
        let mut o = inst.object as i32;
        let mut guard = 0;
        while guard < 64 {
            guard += 1;
            let Some(def) = self.objects.get(o as usize) else { break };
            if def.sprite >= 0 {
                return def.sprite;
            }
            if def.parent < 0 {
                break;
            }
            o = def.parent;
        }
        -1
    }

    /// The mask index an instance collides with (`mask_index`, falling back to
    /// the sprite).
    pub fn mask_of(&self, inst: &Instance) -> i32 {
        let object = inst.object;
        if let Some(def) = self.objects.get(object) {
            if def.mask >= 0 {
                return def.mask;
            }
        }
        self.sprite_of(inst)
    }

    /// The second half of the runner's solid response: re-apply one frame of
    /// motion from the saved previous position. `9bb4` does this after the
    /// Collision events, then tests again and falls back to a full reset.
    pub fn move_from_previous(&mut self, id: i32) {
        let (x, y) = match self.get_ref(id) {
            Some(inst) => (inst.xprevious + inst.hspeed, inst.yprevious + inst.vspeed),
            None => return,
        };
        if let Ok(inst) = self.get(id) {
            inst.x = x;
            inst.y = y;
        }
        self.invalidate_box_cache();
    }

    /// The runner's `FUN_004abf7c`: put the instance back where it was before
    /// this frame's motion, then refresh the box cache the way the runner
    /// refreshes its bbox at +0xb8.
    pub fn revert_to_previous(&mut self, id: i32) {
        let (x, y) = match self.get_ref(id) {
            Some(inst) => (inst.xprevious, inst.yprevious),
            None => return,
        };
        if let Ok(inst) = self.get(id) {
            inst.x = x;
            inst.y = y;
        }
        self.invalidate_box_cache();
    }

    /// The bounding box of a live instance, when it has a sprite.
    pub fn bbox_of(&self, id: i32) -> Option<crate::collision::Box2> {
        if let Some(b) = self.box_by_id.borrow().get(&id).copied() {
            return Some(b);
        }
        let inst = self.get_ref(id)?;
        if !inst.alive {
            return None;
        }
        self.bbox_of_inst(inst)
    }

    /// The same box for an instance already in hand. The collision probes walk
    /// every live instance on every call; resolving each id through `get_ref`
    /// made that loop quadratic in the cage's 600+ instances and was a large
    /// part of the frame time once the precise mask tests replaced the boxes.
    fn bbox_of_inst(&self, inst: &Instance) -> Option<crate::collision::Box2> {
        self.mask_box_at(inst, inst.x, inst.y)
    }

    /// The instance's mask box when its origin is at `(x, y)`. The broad phase
    /// is the MASK's bbox, not the sprite's full rectangle: a teleporter's
    /// trigger is a 14-pixel strip at the bottom of a 136-pixel sprite, and the
    /// runner's `FUN_004aa958` builds +0xb8..+0xc4 from mask+0x10..+0x1c. Using
    /// the sprite rectangle here made every masked trigger (teleporters, hit
    /// boxes, some enemies) collide in the wrong place.
    fn mask_box_at(&self, inst: &Instance, x: f64, y: f64) -> Option<crate::collision::Box2> {
        let sprite = self.mask_of(inst);
        let info = self.sprites.get(&sprite)?;
        let xs = inst.image_xscale;
        let ys = inst.image_yscale;
        if xs == 0.0 || ys == 0.0 {
            return None;
        }
        // FUN_004aa958 rounds every edge through FUN_00403498 (x87
        // round-to-nearest-even) after adding the +1 on right/bottom. The box
        // is the broad phase, so a fractional speed (gravity, a 0.5 step)
        // must not leave it half a pixel off.
        let edge = |v: f64| v.round_ties_even();
        let Some(mask) = self.mask_for(inst, info) else {
            let w = info.width * xs.abs();
            let h = info.height * ys.abs();
            let b = crate::collision::bbox(x, y, w, h, info.xorigin * xs, info.yorigin * ys);
            return Some(crate::collision::Box2 {
                left: edge(b.left),
                top: edge(b.top),
                right: edge(b.right),
                bottom: edge(b.bottom),
            });
        };
        // A mask's bbox is in sprite coordinates, but the instance is placed at
        // its origin. FUN_004aa958 subtracts the sprite origin (+0xc/+0x10)
        // before rounding the edges. Omitting it shifted every real masked
        // object by its origin: ropes (origin 3,16) ended 16px too soon, and
        // projectiles/actors collided at the wrong place.
        let (ox, oy) = (info.xorigin * xs, info.yorigin * ys);
        let (mut left, mut right) = ((mask.left * xs) - ox, ((mask.right + 1.0) * xs) - ox);
        let (mut top, mut bottom) = ((mask.top * ys) - oy, ((mask.bottom + 1.0) * ys) - oy);
        if left > right {
            std::mem::swap(&mut left, &mut right);
        }
        if top > bottom {
            std::mem::swap(&mut top, &mut bottom);
        }
        Some(crate::collision::Box2 {
            left: edge(x + left),
            top: edge(y + top),
            right: edge(x + right),
            bottom: edge(y + bottom),
        })
    }

    /// Drop the frame's box cache and its id lookup together.
    fn invalidate_box_cache(&self) {
        self.boxes_cache.borrow_mut().take();
        self.box_by_id.borrow_mut().clear();
    }

    /// Every live instance that has a bounding box, in slot order.
    pub fn boxes(&self) -> std::rc::Rc<Vec<(i32, crate::collision::Box2)>> {
        // The cache is per frame: invalidated whenever the world's own state
        // changes through the mutators below, and rebuilt lazily here.
        if let Some(cached) = self.boxes_cache.borrow().as_ref() {
            return std::rc::Rc::clone(cached);
        }
        let ids: Vec<i32> = self.live().map(|i| i.id).collect();
        let out: Vec<(i32, crate::collision::Box2)> = ids
            .into_iter()
            .filter_map(|id| self.bbox_of(id).map(|b| (id, b)))
            .collect();
        self.box_by_id.borrow_mut().clear();
        for (id, b) in &out {
            self.box_by_id.borrow_mut().insert(*id, *b);
        }
        let boxed = std::rc::Rc::new(out);
        self.boxes_cache.borrow_mut().replace(std::rc::Rc::clone(&boxed));
        boxed
    }

    /// Drop the per-frame bbox cache. Anything that moves instances outside
    /// the world's own mutators (the frame's motion pass) must call this, or
    /// the collision phase pairs against stale positions — a frame late,
    /// which strands a mover inside the solid it should have landed on.
    pub fn invalidate_boxes(&self) {
        self.invalidate_box_cache();
    }

    /// Close the newest open in-game window by running its own close button's
    /// Mouse Left Released event. Returns whether a window was open.
    ///
    /// The runner has no Escape-to-close rule: Escape is the runner's quit
    /// key, and the only Escape binding in the game data is `Menubutton`, which
    /// toggles the menu. The host must not let Escape end the process, so the
    /// frame loop maps it to this method instead: the topmost UI plane (the
    /// `ui_group` the windows already use for draw order) is closed through its
    /// `...close...` button, not by destroying instances behind the game's
    /// back. `closestats`, `Close Skill table`, `Inventorycloser`,
    /// `Shopcloser`, `Closepetskill`, `Closekeyconfig`, `Creditsclose` and
    /// `Equipclose` all carry that event.
    pub fn close_top_window(&mut self) -> Result<bool, Error> {
        let ids: Vec<i32> = self.live().map(|i| i.id).collect();
        let top_group = ids
            .iter()
            .filter_map(|id| self.get_ref(*id))
            .filter(|i| i.ui_group != 0)
            .map(|i| i.ui_group)
            .max();
        // The menu is a window too, even though its objects keep ui_group 0
        // (they are not created through the window-root path). Compare its
        // creation id with the newest window's root id to decide which one was
        // opened last: Escape closes that one only.
        let menu = ids.iter().copied().find(|id| {
            self.get_ref(*id)
                .and_then(|i| self.objects.get(i.object))
                .map(|o| o.name == "Menuchoices")
                .unwrap_or(false)
        });
        let close_menu = match (menu, top_group) {
            (Some(menu), Some(group)) => {
                let root = ids
                    .iter()
                    .copied()
                    .filter(|id| self.get_ref(*id).map(|i| i.ui_group == group).unwrap_or(false))
                    .min()
                    .unwrap_or(menu);
                menu > root
            }
            (Some(_), None) => true,
            (None, _) => false,
        };
        if close_menu {
            if let Some(button) = ids.iter().copied().find(|id| {
                self.get_ref(*id)
                    .and_then(|i| self.objects.get(i.object))
                    .map(|o| o.name == "Menubutton")
                    .unwrap_or(false)
            }) {
                // Run the game's own toggle: it destroys Menuchoices and sets
                // the button's state back to 0, exactly as a second Escape
                // would. The caller consumes the key so the same press cannot
                // also close the window underneath.
                self.dispatch_event(button, 9, 27)?;
                return Ok(true);
            }
        }
        let Some(group) = top_group else {
            return Ok(false);
        };
        let closer = ids.iter().copied().find(|id| {
            let Some(inst) = self.get_ref(*id).filter(|i| i.ui_group == group) else {
                return false;
            };
            let Some(def) = self.objects.get(inst.object) else {
                return false;
            };
            def.name.to_ascii_lowercase().contains("close")
                && crate::events::has_actions(self, inst.object, 6, 4)
        });
        let Some(id) = closer else {
            return Ok(false);
        };
        // Mouse Left Released is event (6, 4). Dispatching it directly is the
        // same handler a click on the close button would run; the button's own
        // actions restore the window's state and kill its contents.
        self.dispatch_event(id, 6, 4)?;
        Ok(true)
    }

    /// Instances whose bounding box contains `(x, y)`, topmost first (the draw
    /// order reversed). Mouse events are delivered to these; GM's own hit test.
    pub fn instances_at(&self, x: f64, y: f64) -> Vec<i32> {
        // `visible` is a drawing flag, not a hit-test flag: the Stats window's
        // drag handle (object 873, `statsbarthi`) is deliberately invisible and
        // receives the mouse events that move the window. Filtering it out
        // left the window locked at its initial view position.
        let mut hits: Vec<(f64, i32)> = self
            .live()
            .filter(|i| self.point_in_instance(i, x, y))
            .map(|i| (i.depth, i.id))
            .collect();
        hits.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(b.1.cmp(&a.1)));
        hits.into_iter().map(|(_, id)| id).collect()
    }

    /// The runner empties its keyboard and mouse tables when a room is entered
    /// (`FUN_0053dcf8` calls `FUN_00513eb8`: the last key, the 256-entry
    /// held/pressed/released key tables, `keyboard_string`, and the 3-button
    /// mouse tables). Called by every room entry: `mkboot::start_with` for a
    /// warp and `apply_pending_load` for the reload path.
    pub fn reset_input(&mut self) {
        self.input = crate::frame::Input::empty();
        self.released.clear();
        self.keyboard_string.clear();
        self.keyboard_key = 0;
        self.keyboard_lastchar.clear();
        self.keyboard_lastkey = 0;
        self.stale_keys.clear();
        self.stale_mouse.clear();
    }

    /// The runner clears the same key and mouse tables when a modal message or
    /// question closes: every `FUN_004e32ec` caller (`table_0056392c`,
    /// `table_00563a10`, `table_00564040`, `table_0054c918`) calls
    /// `FUN_00513eb8`, the clear a room entry performs. Keys the player is
    /// still holding are therefore not held on the next frame, and a still-down
    /// key is not a fresh press until released and pressed again.
    pub fn dialog_closed(&mut self) {
        let held = std::mem::replace(&mut self.input, crate::frame::Input::empty());
        self.reset_input();
        self.stale_keys = held.keys.into_iter().collect();
        self.stale_mouse = held.mouse.into_iter().collect();
    }

    /// Remember the keys and buttons the outgoing room reported as down when
    /// the new room was entered. The runner's reset (`FUN_00513eb8`) empties
    /// the event-driven tables, so these are not held in the new room until
    /// they come up and are pressed again. Call right after entering
    /// (`start_with`/`apply_pending_load` have already cleared the tables).
    pub fn stale_held_input(&mut self, outgoing: &crate::frame::Input) {
        self.stale_keys = outgoing.keys.iter().copied().collect();
        self.stale_mouse = outgoing.mouse.iter().copied().collect();
    }

    /// Load this frame's input. `pressed` is computed against the previous
    /// frame's held keys, which is how keyboard_check_pressed differs from
    /// keyboard_check.
    pub fn set_input(&mut self, mut new: crate::frame::Input) {
        // A room entry clears the runner's key and mouse tables, and its key
        // state is event-driven (`WM_KEYDOWN`/`WM_KEYUP`); keys the outgoing
        // room still reported down are not held again until a new key-down.
        // `stale_held_input` recorded them, so filtering here prevents
        // `set_input` from deriving a press edge out of the empty table
        // (which fired the return portal). A release drops the suppression.
        self.stale_keys.retain(|key| new.keys.contains(key));
        self.stale_mouse.retain(|button| new.mouse.contains(button));
        new.keys.retain(|key| !self.stale_keys.contains(key));
        new.mouse.retain(|button| !self.stale_mouse.contains(button));
        let previous: std::collections::BTreeSet<u32> = self.input.keys.iter().copied().collect();
        let now: std::collections::BTreeSet<u32> = new.keys.iter().copied().collect();
        // A window loop reports the edges it saw, so the caller's lists are
        // honoured; a caller that only reports held keys gets the edges derived
        // from the change since the previous frame.
        let mut released: std::collections::BTreeSet<u32> = previous.difference(&now).copied().collect();
        released.extend(new.released.iter().copied());
        let mut released: Vec<u32> = released.into_iter().collect();
        released.sort_unstable();
        self.released = released.clone();
        let mut pressed: std::collections::BTreeSet<u32> = now.difference(&previous).copied().collect();
        pressed.extend(new.pressed.iter().copied());
        let mut pressed: Vec<u32> = pressed.into_iter().collect();
        pressed.sort_unstable();
        let previous_mouse: std::collections::BTreeSet<u32> = self.input.mouse.iter().copied().collect();
        let now_mouse: std::collections::BTreeSet<u32> = new.mouse.iter().copied().collect();
        // The window reports mouse edges too, and a scripted trace may report
        // an edge without the held list; keep both sources, deduplicated.
        let mut mouse_pressed: std::collections::BTreeSet<u32> =
            now_mouse.difference(&previous_mouse).copied().collect();
        mouse_pressed.extend(new.mouse_pressed.iter().copied());
        let mut mouse_pressed: Vec<u32> = mouse_pressed.into_iter().collect();
        mouse_pressed.sort_unstable();
        let mut mouse_released: std::collections::BTreeSet<u32> =
            previous_mouse.difference(&now_mouse).copied().collect();
        mouse_released.extend(new.mouse_released.iter().copied());
        let mut mouse_released: Vec<u32> = mouse_released.into_iter().collect();
        mouse_released.sort_unstable();
        // This runs *before* `self.input` is replaced, so reading the old
        // vector made `mouse_lastbutton` one frame behind the click. The
        // runner's mouse table is ordered by button, hence the sorted set.
        self.mouse_lastbutton = now_mouse.iter().next().copied().or(self.mouse_lastbutton);
        // Typed characters go through the key table: backspace deletes, and
        // every other key appends when it is a printable character.
        for ch in &new.chars {
            match ch {
                8 => {
                    self.keyboard_string.pop();
                }
                13 => {}
                c if (*c as u8 as char).is_ascii_graphic() || *c == b' ' as u32 => {
                    let c = *c as u8 as char;
                    self.keyboard_string.push(c);
                    self.keyboard_lastchar = c.to_string();
                }
                _ => {}
            }
            self.keyboard_lastkey = *ch;
        }
        // The runner edits `keyboard_string` from WM_CHAR, but a window
        // delivers Backspace as the VK_BACK key edge, not as a typed 0x08:
        // both front ends report only `pressed`/`keys` for it. Pop once on a
        // fresh press edge, and skip it when the caller already supplied the
        // character, so a shell doing both does not delete twice.
        if !new.chars.contains(&8) && new.pressed.contains(&8) {
            self.keyboard_string.pop();
        }
        for key in new.keys.iter() {
            if !previous.contains(key) {
                self.keyboard_lastkey = *key;
            }
        }
        // `keyboard_key` follows the runner: the key-down sets it, releasing
        // that same key clears it, and other keys do not disturb it.
        if let Some(key) = pressed.last() {
            self.keyboard_key = *key;
        }
        if released.contains(&self.keyboard_key) {
            self.keyboard_key = 0;
        }
        self.input = crate::frame::Input {
            // The runner dispatches keyboard and mouse events in key/button
            // order, not in whatever order the window reported them; a
            // scripted trace or minifb's key vector can carry either.
            keys: now.iter().copied().collect(),
            pressed,
            released,
            mouse: now_mouse.iter().copied().collect(),
            chars: new.chars,
            mouse_x: new.mouse_x,
            mouse_y: new.mouse_y,
            mouse_pressed,
            mouse_released,
            wheel_up: new.wheel_up,
            wheel_down: new.wheel_down,
        };
    }

    /// The key-state table lookup the runner performs: held, pressed, released.
    pub fn key_held(&self, code: u32) -> bool {
        self.input.keys.contains(&code)
    }

    /// True when any key in the 256-entry table is held (vk_anykey).
    pub fn any_key_held(&self) -> bool {
        !self.input.keys.is_empty()
    }

    /// True when any key in the pressed table is set (`keyboard_check_pressed`'s
    /// vk_anykey branch).
    pub fn any_key_pressed(&self) -> bool {
        !self.input.pressed.is_empty()
    }

    /// True when any key in the released table is set.
    pub fn any_key_released(&self) -> bool {
        !self.released.is_empty()
    }

    /// True when any of the three button slots is held
    /// (`mouse_check_button`'s mb_any branch). The runner scans buttons 1..3,
    /// which are the port's internal slots 0..2.
    pub fn any_mouse_held(&self) -> bool {
        self.input.mouse.iter().any(|button| *button < 3)
    }

    /// True when any of the three button slots went down this frame.
    pub fn any_mouse_pressed(&self) -> bool {
        self.input.mouse_pressed.iter().any(|button| *button < 3)
    }

    /// True when any of the three button slots went up this frame.
    pub fn any_mouse_released(&self) -> bool {
        self.input.mouse_released.iter().any(|button| *button < 3)
    }

    pub fn key_pressed(&self, code: u32) -> bool {
        self.input.pressed.contains(&code)
    }

    pub fn key_released(&self, code: u32) -> bool {
        self.released.contains(&code)
    }

    pub fn mouse_held(&self, button: u32) -> bool {
        self.input.mouse.contains(&button)
    }

    /// Advance the runner's LCG and scale to `[0, range)`, exactly as
    /// FUN_0040338c does. Deterministic from the seed, which is what a parity
    /// harness needs.
    pub fn random(&mut self, range: u32) -> u32 {
        self.rng = self.rng.wrapping_mul(0x8088405).wrapping_add(1);
        ((range as u64 * self.rng as u64) >> 32) as u32
    }

    /// `random(range)`: the runner's real-valued drawer (FUN_004033a8). It
    /// advances the same LCG, then returns `state / 2^32 * range`. Keeping
    /// this separate from the integer `FUN_0040338c` path is load-bearing:
    /// `random(1) < 0.2` must be a probability, not always 0.
    pub fn random_real(&mut self, range: f64) -> f64 {
        self.rng = self.rng.wrapping_mul(0x8088405).wrapping_add(1);
        ((self.rng as f64) * 2f64.powi(-32)) * range
    }

    /// `action_if_object`: is there an instance of `object` (an object index, an
    /// instance id, or -3 for any) whose mask collides with the caller's?
    pub fn object_colliding_with(&self, caller: i32, object: i32) -> bool {
        let candidates: Vec<i32> = if object == -3 {
            self.live().map(|i| i.id).collect()
        } else if object < 100000 {
            self.of_object(object as usize)
        } else {
            vec![object]
        };
        candidates
            .into_iter()
            .any(|id| id != caller && self.collides(caller, id))
    }

    /// Evaluate one GML expression in the current instance's scope. This is
    /// what the runner does to an action's parameter text before dispatch.
    pub fn eval_expression(&mut self, source: &str) -> Result<Value, Error> {
        let expr = gmvm::parser::parse_expression(source)?;
        let scripts = self.scripts.clone();
        let mut interp = gmvm::interp::Interp::new(self);
        interp.scripts = scripts;
        interp.eval(&expr)
    }

    /// Dispatch one event family/sub-event to one instance, restoring `self`
    /// afterwards. The room loader uses it for Create and Game Start.
    pub fn dispatch_event(&mut self, id: i32, group: u32, kind: u32) -> Result<Value, Error> {
        let saved = self.self_id;
        let result = crate::events::dispatch(self, id, group, kind);
        self.self_id = saved;
        result.map(|_| Value::Real(0.0))
    }

    /// Run GML with the current instance bound: a code action's body or an
    /// `execute_string` call.
    pub fn run_instance_code(&mut self, source: &str) -> Result<Value, Error> {
        self.run_instance_code_with_args(source, &[])
    }

    /// Like `run_instance_code`, with `args` bound as `argument0..15` (the
    /// runner's execute_string saves/restores its argument registers and binds
    /// the extra arguments this way).
    pub fn run_instance_code_with_args(&mut self, source: &str, args: &[gmvm::value::Value]) -> Result<Value, Error> {
        // The runner compiles a code action once at load; the port parses on
        // first run and reuses the program after that, because the source of a
        // code action never changes at runtime.
        //
        // No source rewriting. The runner's draw state is global and the game
        // never calls `draw_set_halign` (`DAT_0058f2b4` is 0 in the image), so
        // SCOREKEEP's overhead name is drawn left-aligned at `Monkey.x+25`,
        // exactly like every other `draw_text` the game makes.
        let program = self.program_for(source)?;
        let scripts = self.scripts.clone();
        let mut interp = gmvm::interp::Interp::new(self);
        interp.scripts = scripts;
        if !args.is_empty() {
            let mut frame = std::collections::BTreeMap::new();
            for (i, v) in args.iter().enumerate().take(gmvm::interp::ARGUMENT_SLOTS) {
                frame.insert(format!("argument{i}"), v.clone());
            }
            frame.insert("argument_count".into(), Value::Real(args.len() as f64));
            interp.vars.push_frame(frame);
        }
        interp.run(&program)
    }

    /// The parsed program for a piece of GML, parsing it on first use.
    fn program_for(&self, source: &str) -> Result<std::rc::Rc<Vec<gmvm::ast::Stmt>>, Error> {
        if let Some(hit) = self.code_cache.borrow().get(source) {
            return Ok(std::rc::Rc::clone(hit));
        }
        // A malformed GML fragment is a typed runner error, not a panic that
        // takes down the whole frame (G1: no silent skips, no aborts).
        let parsed = std::rc::Rc::new(gmvm::parser::parse(source)?);
        self.code_cache
            .borrow_mut()
            .insert(source.to_string(), std::rc::Rc::clone(&parsed));
        Ok(parsed)
    }

    /// Run a piece of GML with no instance bound: the room's creation code.
    /// In the runner this is the room's `code` string, compiled and run once
    /// when the room is entered.
    pub fn run_code(&mut self, source: &str) -> Result<Value, Error> {
        let program = gmvm::parser::parse(source)?;
        let scripts = self.scripts.clone();
        let saved = self.self_id;
        self.self_id = 0;
        let result = {
            let mut interp = gmvm::interp::Interp::new(self);
            interp.scripts = scripts;
            interp.run(&program)
        };
        self.self_id = saved;
        result
    }

    /// Run a script by name with `self` bound to `id`.
    pub fn run_script(&mut self, name: &str, args: &[Value]) -> Result<Value, Error> {
        let body = self
            .scripts
            .get(name)
            .cloned()
            .ok_or(Error::Message("no such script"))?;
        let saved = self.self_id;
        let scripts = self.scripts.clone();
        let result = {
            let mut interp = gmvm::interp::Interp::new(self);
            interp.scripts = scripts;
            interp.call_script(name, &body, args)
        };
        self.self_id = saved;
        result
    }
}

fn key(name: &str, index: Option<u32>) -> String {
    match index {
        None => name.to_string(),
        Some(i) => format!("{name}[{i}]"),
    }
}

impl Host for World {
    fn instance_get(&mut self, who: Who, name: &str, index: Option<u32>) -> Result<Option<Value>, Error> {
        // An explicit `global.name` never resolves against an instance. The
        // game keeps hprand/mprand/atkrand/magicrand across events this way.
        if who == Who::Global {
            if index.is_none() {
                if let Some(v) = self.world_variable(name) {
                    return Ok(Some(v));
                }
            }
            return Ok(Some(
                self.globals.get(&key(name, index)).cloned().unwrap_or(Value::Real(0.0)),
            ));
        }
        // Room globals and the view array are not instance variables: the
        // runner resolves them before it looks at an instance.
        match name {
            "room_width" => return Ok(Some(Value::Real(self.room_width as f64))),
            "room_height" => return Ok(Some(Value::Real(self.room_height as f64))),
            _ => {}
        }
        if let Some(v) = self.view_var(name, index) {
            return Ok(Some(v));
        }
        // The score/lives/health globals and the input variables are not
        // instance variables: GameMaker reads them anywhere, including room
        // creation code and through another object, so they resolve first.
        if index.is_none() {
            if let Some(v) = self.world_variable(name) {
                return Ok(Some(v));
            }
        }
        if index.is_none() {
            match name {
                "mouse_x" => return Ok(Some(Value::Real(self.input.mouse_x))),
                "mouse_y" => return Ok(Some(Value::Real(self.input.mouse_y))),
                "mouse_button" => {
                    return Ok(Some(Value::Real(self.input.mouse.first().map(|b| *b as f64).unwrap_or(0.0))))
                }
                "keyboard_key" => return Ok(Some(Value::Real(self.keyboard_key as f64))),
                "keyboard_lastchar" => return Ok(Some(Value::Str(self.keyboard_lastchar.as_str().into()))),
                "keyboard_string" => return Ok(Some(Value::Str(self.keyboard_string.as_str().into()))),
                "keyboard_lastkey" => return Ok(Some(Value::Real(self.keyboard_lastkey as f64))),
                "mouse_lastbutton" => {
                    return Ok(Some(Value::Real(self.mouse_lastbutton.map(|b| b as f64).unwrap_or(0.0))))
                }
                _ => {}
            }
        }
        let id = self.who(who);
        let Some(inst) = self.id_index.get(&id).and_then(|s| self.instances.get(*s)) else {
            // Room creation code runs with no instance bound: only resources and
            // room globals resolve, everything else is unset.
            if id == 0 {
                if let Some(v) = self.globals.get(&key(name, index)) {
                    return Ok(Some(v.clone()));
                }
                return Ok(Some(
                    self.resources
                        .get(name)
                        .or_else(|| self.constants.get(name))
                        .map(|v| Value::Real(*v))
                        .unwrap_or(Value::Real(0.0)),
                ));
            }
            return Err(Error::Message("no self instance"));
        };
        // alarm[i] is the only subscripted builtin variable with a fixed array.
        if name == "alarm" {
            return Ok(match index {
                Some(i) => inst.alarm(i as usize).map(|v| Value::Real(v as f64)),
                None => None,
            });
        }
        if index.is_none() {
            if let Some(v) = inst.get(name) {
                return Ok(Some(v));
            }
            if let Some(v) = self.computed_var(id, name) {
                return Ok(Some(v));
            }
        }
        if index.is_none() {
            if let Some(slot) = self.resources.get(name) {
                return Ok(Some(Value::Real(*slot)));
            }
            if let Some(v) = self.constants.get(name) {
                return Ok(Some(Value::Real(*v)));
            }
        }
        Ok(Some(inst.vars.get(&key(name, index)).cloned().unwrap_or(Value::Real(0.0))))
    }

    fn instance_set(&mut self, who: Who, name: &str, index: Option<u32>, value: Value) -> Result<bool, Error> {
        // A GML assignment can move an instance or change its sprite/scale.
        // This path writes the instance record directly (it does not go through
        // `get`), so it must drop the cached collision boxes itself; otherwise
        // the collision phase after a Step that did `x += ...` tests last
        // frame's box and lets the mover sink into a solid.
        self.invalidate_box_cache();
        if who == Who::Global {
            if index.is_none() && self.set_world_variable(name, &value)? {
                return Ok(true);
            }
            self.globals.insert(key(name, index), value);
            return Ok(true);
        }
        if index.is_none() && self.set_world_variable(name, &value)? {
            return Ok(true);
        }
        if name == "keyboard_string" {
            if let Value::Str(s) = &value {
                self.keyboard_string = s.to_string();
                return Ok(true);
            }
        }
        if let Value::Real(n) = value {
            if self.set_view_var(name, index, n) {
                return Ok(true);
            }
        }
        let id = self.who(who);
        let slot = self.id_index.get(&id).copied();
        let Some(inst) = slot.and_then(|s| self.instances.get_mut(s)) else {
            if id == 0 {
                // A global assignment from room creation code: kept so later
                // scripts see it.
                self.globals.insert(name.to_string(), value);
                return Ok(true);
            }
            return Err(Error::Message("no self instance"));
        };
        if name == "alarm" {
            if let (Some(i), Value::Real(v)) = (index, &value) {
                return Ok(inst.set_alarm(i as usize, crate::alarms::steps(*v)));
            }
            return Ok(false);
        }
        if index.is_none() && inst.set(name, &value) {
            return Ok(true);
        }
        inst.vars.insert(key(name, index), value);
        Ok(true)
    }

    fn call(&mut self, name: &str, args: &[Value]) -> Result<Value, Error> {
        // A DnD "execute script" action names the script directly, so the
        // script table is consulted before the builtin table.
        if self.scripts.contains_key(name) {
            return self.run_script(name, args);
        }
        crate::builtins::call(self, name, args)
    }

    fn select(&mut self, target: &Value) -> Result<Vec<i32>, Error> {
        match target {
            // GM's special object selectors, which `with` accepts directly:
            // all = every live instance, self = the caller, other = the
            // current other, noone = none. They are not object slots; treating
            // -3 as an object index selected nothing.
            Value::Real(-3.0) => Ok(self.live().map(|i| i.id).collect()),
            Value::Real(-1.0) => Ok(self.live().filter(|i| i.id == self.self_id).map(|i| i.id).collect()),
            Value::Real(-2.0) => Ok(self.live().filter(|i| i.id == self.other_id).map(|i| i.id).collect()),
            Value::Real(-4.0) => Ok(Vec::new()),
            Value::Real(o) if *o < 0.0 => Ok(Vec::new()),
            Value::Real(o) => Ok(self.of_object(*o as usize)),
            Value::Str(s) => {
                let idx = self.objects.iter().position(|d| d.name == **s);
                Ok(idx.map(|o| self.of_object(o)).unwrap_or_default())
            }
        }
    }

    fn enter_instance(&mut self, id: i32) {
        self.other_id = self.self_id;
        self.self_id = id;
    }

    fn leave_instance(&mut self) {
        self.self_id = self.other_id;
        self.other_id = 0;
    }

    fn object_get(&mut self, object: &str, field: &str, index: Option<u32>) -> Result<Value, Error> {
        let idx = self
            .objects
            .iter()
            .position(|d| d.name == object)
            .ok_or(Error::Message("no such object"))?;
        let ids = self.of_object(idx);
        // GM reads 0 from an object with no live instances instead of failing.
        let Some(first) = ids.first().copied() else {
            return Ok(Value::Real(0.0));
        };
        if index.is_none() {
            if let Some(v) = self.world_variable(field) {
                return Ok(v);
            }
        }
        let inst = self.id_index.get(&first).and_then(|s| self.instances.get(*s)).expect("live instance");
        if field == "alarm" {
            return Ok(match index {
                Some(i) => inst.alarm(i as usize).map(|v| Value::Real(v as f64)).unwrap_or(Value::Real(0.0)),
                None => Value::Real(0.0),
            });
        }
        if index.is_none() {
            if let Some(v) = inst.get(field) {
                return Ok(v);
            }
            if let Some(v) = self.computed_var(first, field) {
                return Ok(v);
            }
        }
        Ok(inst.vars.get(&key(field, index)).cloned().unwrap_or(Value::Real(0.0)))
    }

    fn object_set(&mut self, object: &str, field: &str, index: Option<u32>, value: Value) -> Result<(), Error> {
        // Same as instance_set: `Monkey.x = ...` bypasses `get`.
        self.invalidate_box_cache();
        if index.is_none() && self.set_world_variable(field, &value)? {
            return Ok(());
        }
        let idx = self
            .objects
            .iter()
            .position(|d| d.name == object)
            .ok_or(Error::Message("no such object"))?;
        let ids = self.of_object(idx);
        for id in ids {
            let slot = self.id_index[&id];
            let inst = self.instances.get_mut(slot).expect("live");
            // `Other.alarm[n] = steps` is the same built-in alarm array as
            // `alarm[n] = steps` in the instance's own scope. Without this
            // branch the assignment became a user variable literally named
            // "alarm[7]" and the other object's alarm never fired (the
            // Monkey's attack set SCOREKEEP.alarm[7] to clear `anim`).
            if field == "alarm" {
                if let (Some(i), Value::Real(v)) = (index, &value) {
                    inst.set_alarm(i as usize, crate::alarms::steps(*v));
                }
                continue;
            }
            if index.is_none() && inst.set(field, &value) {
                continue;
            }
            inst.vars.insert(key(field, index), value.clone());
        }
        Ok(())
    }
}

/// The alarm count is part of the runtime's shape; re-exported for tests.
pub const ALARMS: usize = ALARM_COUNT;

/// A user map for hosts that need one.
pub type UserVars = BTreeMap<String, Value>;
