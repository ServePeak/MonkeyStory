//! The world: instances, their ids, the object table, and the GML host.
//!
//! The runner never reuses an instance id, keeps destroyed instances out of
//! iteration, and reads a user variable that was never written as 0.

use crate::instance::Instance;
use gmvm::error::Error;
use gmvm::host::{Host, Who};
use gmvm::value::Value;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// Multiplicative hasher for the `i32` instance-id maps (`id_index`,
/// `box_by_id`): sequential ids through SipHash dominated the Mac
/// sample profile (~6% self). Those maps are get/insert/remove only —
/// never iterated for observable order — so the hasher is
/// parity-invisible. SplitMix-style finalizer spreads sequential ids.
#[derive(Clone, Default)]
pub(crate) struct IdHasher(u64);

impl std::hash::Hasher for IdHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x9E37_79B1_85EB_CA87);
        }
    }
    #[inline]
    fn write_i32(&mut self, n: i32) {
        self.0 = finish_id(n as u32 as u64);
    }
    #[inline]
    fn write_u32(&mut self, n: u32) {
        self.0 = finish_id(n as u64);
    }
    #[inline]
    fn write_usize(&mut self, n: usize) {
        self.0 = finish_id(n as u64);
    }
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
}

#[inline]
fn finish_id(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B1_85EB_CA87);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

pub(crate) type IdMap<V> = HashMap<i32, V, std::hash::BuildHasherDefault<IdHasher>>;

/// `u32`-keyed sibling of `IdMap` (draw `ui_roots`): same hasher,
/// `u32` instance groups rather than `i32` instance ids.
pub(crate) type U32Map<V> = HashMap<u32, V, std::hash::BuildHasherDefault<IdHasher>>;

/// Combining hasher for the small-tuple event caches
/// (`action_lists_cache`, `has_actions_cache`, `phase_objects_cache`):
/// probed per dispatch / per visible instance, never iterated for
/// observable order (`phase_objects` result order comes from the
/// ascending object scan, not map iteration). Unlike `IdHasher`
/// (single-key overwrite), each element is folded in
/// (`state = finish_id(state ^ elem)`) so tuple fields all mix.
#[derive(Clone, Default)]
pub(crate) struct TupleHasher(u64);

impl std::hash::Hasher for TupleHasher {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = finish_id(self.0 ^ b as u64);
        }
    }
    #[inline]
    fn write_u32(&mut self, n: u32) {
        self.0 = finish_id(self.0 ^ n as u64);
    }
    #[inline]
    fn write_usize(&mut self, n: usize) {
        self.0 = finish_id(self.0 ^ n as u64);
    }
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
}

pub(crate) type TupleMap<K, V> = HashMap<K, V, std::hash::BuildHasherDefault<TupleHasher>>;

/// One room tile row: `(x, y, background id, left, top, width, height, depth)`.
pub type TileRow = (i64, i64, u32, u32, u32, u32, u32, f64);
/// `(ui group, root id, x, y)` snapshot of the open windows for one frame.
pub(crate) type WindowRoots = Vec<(u32, i32, f64, f64)>;
/// `(ui group, root id, new x, new y, delta x, delta y)` camera-carry shifts.
pub(crate) type WindowShifts = Vec<(u32, i32, f64, f64, f64, f64)>;
/// The frame's `(instance id, bounding box)` list shared by collision queries.
pub(crate) type BoxList = std::rc::Rc<Vec<(i32, crate::collision::Box2)>>;
/// Cached `(object, group, kind)` resolution: shared action lists per object slot.
/// Memoised ascending object list for one Step-family phase.
pub(crate) type PhaseObjectList = std::rc::Rc<Vec<usize>>;
/// Cached `(object, group, kind)` resolution: shared action lists per object slot.
pub(crate) type CachedActionLists =
    std::rc::Rc<Vec<(std::rc::Rc<Vec<gmdata::object::Action>>, Vec<u32>)>>;

/// An object's event tree behind a shared handle (C4). Every world used to
/// deep-clone all 878 objects' events (actions, GML strings and parameters) on
/// each room change; the trees are immutable after boot, so worlds share them.
/// `DerefMut` is copy-on-write: the rare test that edits a tree clones it then.
#[derive(Debug, Clone, Default)]
pub struct SharedEvents(std::sync::Arc<Vec<gmdata::object::Event>>);

impl SharedEvents {
    /// Wrap an owned event tree in a private (unshared) handle.
    pub fn new(events: Vec<gmdata::object::Event>) -> Self {
        Self(std::sync::Arc::new(events))
    }

    /// Wrap an already-shared event tree.
    pub fn shared(events: std::sync::Arc<Vec<gmdata::object::Event>>) -> Self {
        Self(events)
    }

    /// The event tree as a slice.
    pub fn as_slice(&self) -> &[gmdata::object::Event] {
        &self.0
    }
}

impl From<Vec<gmdata::object::Event>> for SharedEvents {
    fn from(events: Vec<gmdata::object::Event>) -> Self {
        Self::new(events)
    }
}

impl std::ops::Deref for SharedEvents {
    type Target = Vec<gmdata::object::Event>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for SharedEvents {
    fn deref_mut(&mut self) -> &mut Self::Target {
        std::sync::Arc::make_mut(&mut self.0)
    }
}

/// A table shared between worlds (C8): a room change bumps a refcount instead
/// of cloning every entry. `DerefMut` is copy-on-write, so the handful of
/// names a world does add stay local to that world.
#[derive(Debug, Clone)]
pub struct Shared<M>(std::sync::Arc<M>);

impl<M> Shared<M> {
    /// Wrap an owned table in a private (unshared) handle.
    pub fn new(table: M) -> Self {
        Self(std::sync::Arc::new(table))
    }

    /// Wrap an already-shared table.
    pub fn shared(table: std::sync::Arc<M>) -> Self {
        Self(table)
    }

    /// The shared handle itself, for handing to another world.
    pub fn arc(&self) -> &std::sync::Arc<M> {
        &self.0
    }
}

impl<M: Default> Default for Shared<M> {
    fn default() -> Self {
        Self::new(M::default())
    }
}

impl<M> From<M> for Shared<M> {
    fn from(table: M) -> Self {
        Self::new(table)
    }
}

impl<M> std::ops::Deref for Shared<M> {
    type Target = M;
    fn deref(&self) -> &M {
        &self.0
    }
}

impl<M: Clone> std::ops::DerefMut for Shared<M> {
    fn deref_mut(&mut self) -> &mut M {
        std::sync::Arc::make_mut(&mut self.0)
    }
}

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
    /// The object's event tree, as the data file carries it, shared between
    /// worlds (C4) and cloned only if something writes to it.
    pub events: SharedEvents,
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
            events: SharedEvents::new(rec.events.clone()),
        }
    }

    /// Build from a record and an event tree the game already shares, so a
    /// room's world only bumps a refcount (C4).
    pub fn from_shared_events(
        name: String,
        rec: &gmdata::object::Object,
        events: std::sync::Arc<Vec<gmdata::object::Event>>,
    ) -> Self {
        ObjectDef {
            name,
            parent: rec.f14 as i32,
            sprite: rec.f04 as i32,
            mask: rec.f18 as i32,
            depth: rec.f0c as f64,
            solid: rec.f08,
            visible: rec.f09,
            persistent: rec.f10,
            events: SharedEvents::shared(events),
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
    /// Shared with the sprite record (C5) and bit-packed (C7): a world copy
    /// bumps the refcount, and the mask is one bit per pixel.
    pub pixels: gmdata::sprite::MaskPixels,
}

/// Where extracted music and the game's own MSAV saves live. This must survive
/// a relaunch: the first port used the system temp directory, which macOS and
/// cleanup tools may empty, so a save the player made could be gone before they
/// next opened the game. The game's own `game_save`/`game_load` name files
/// relative to this directory.
pub fn persistent_data_dir() -> std::path::PathBuf {
    // Wasm has no env/temp dir (`env::temp_dir` panics there): saves live
    // in the in-memory map the web shell mirrors to IndexedDB, so a plain
    // relative root is fine — the fs calls are redirected by `save.rs`.
    #[cfg(target_arch = "wasm32")]
    {
        return std::path::PathBuf::from("monkeystory");
    }
    #[allow(unreachable_code)]
    {
        let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))
        else {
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
}

#[derive(Debug)]
pub struct World {
    pub instances: Vec<Instance>,
    /// Id → slot lookup. The runner resolves an instance id in constant time;
    /// the port used to scan the whole instance vector on every `get_ref`,
    /// which made `boxes()` and the mask probes quadratic in a 615-instance
    /// room. Maintained by the handful of methods that mutate `instances`.
    id_index: IdMap<usize>,
    /// Live-or-dead instance ids per object slot, in creation order. The
    /// event phases iterate one object's ids at a time; scanning all 600+
    /// instances for each of the game's 878 objects was quadratic.
    object_ids: Vec<Vec<i32>>,
    /// Like `object_ids`, but an id is filed under every object in its
    /// instance's parent chain. `of_object` used to scan every live instance
    /// and walk the chain for each one, which made each applies-to lookup
    /// linear in room size; the bucket is now the answer, filtered for liveness.
    /// The slot travels beside the id in `tree_slots`: liveness is an
    /// `instances[slot].alive` read, where filtering through `get_ref` would
    /// cost a hash lookup per id (measured slower than the scan the bucket
    /// removes). While `dead_records` is false the ids can be copied straight
    /// out, which keeps the common no-death frame from walking the bucket.
    tree_ids: Vec<Vec<i32>>,
    tree_slots: Vec<Vec<u32>>,
    /// Set by `destroy`; cleared when a purge drops the dead records. Only a
    /// cleared flag lets `of_object` skip the liveness filter.
    dead_records: bool,
    pub objects: Vec<ObjectDef>,
    /// For each alarm slot, the objects (ascending) that register that alarm.
    /// Built once when the world is created; `alarms::phase` used to rescan
    /// all 957 objects and walk each parent chain twelve times per frame.
    pub alarm_objects: Vec<Vec<usize>>,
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
    /// Whether this frame's presentation has composed the canvas. The shell
    /// uses it to tell a frame that warped before presentation (canvas still
    /// holds the previous frame) from one that warped after (canvas holds
    /// this frame's finished picture): cleared at frame start, set once
    /// `present` has run. Animation End can warp after presentation, so
    /// `room_change` alone cannot distinguish the two.
    pub frame_presented: bool,
    /// Pass 23 pre-raster skip gate: when true, `present` hashes the frame
    /// (ops, overlay, draw state, view, background inputs, and the
    /// renderer's own texture/font/origin identities via `prepare_skip`)
    /// and a renderer that repaints nothing for an identical signature
    /// reuses its composed canvas instead of clearing and re-rasterising.
    /// Default false; only the desktop shell enables it (HUD off, mirroring
    /// the A3 fingerprint gate), so `Recording`, wgpu and mobile never skip.
    pub skip_signature: bool,
    /// The signature of the frame currently being presented (pass 23),
    /// set by `present` before `background_layers` so the renderer can
    /// compare it against the signature it last rasterised. `None` when
    /// the skip is not armed for this frame.
    pub skip_pending_signature: Option<crate::draw::FrameSignature>,
    /// Whether this frame's raster was elided by the pre-raster skip
    /// (pass 23). Cleared at frame start; the desktop shell reads it to
    /// skip the foreground `layers(false, ...)` pass too, exactly as A3
    /// skips the upload for a byte-identical canvas.
    pub frame_skipped: bool,
    /// A `game_load` whose target room still has to be entered. The binary
    /// carries this across the room change and applies it after the room's
    /// Create/Room Start events, so the save wins over the room's defaults.
    pub pending_load: Option<crate::save::Save>,
    /// A dialog suspended by a deferring host (web/mobile). The statement
    /// that asked is stored whole (program + index) and re-run with the
    /// player's answer once dismissed; see `World::ask_dialog`.
    pub pending_dialog: Option<crate::message::PendingDialog>,
    /// The player's answer for the suspended dialog, stashed by the shell
    /// on dismissal and consumed by the re-run statement's builtin.
    pub dialog_answer: Option<crate::message::Answer>,
    /// Index of the DnD action currently executing (set by the action
    /// runner before each `dispatch_one`); read when a dialog suspends
    /// to record the resume point.
    pub dialog_action_cursor: usize,
    /// The action list `dialog_action_cursor` indexes into: `(object, list)`
    /// of the event being run, so a dialog that suspends inside a code action
    /// can be resumed into the rest of that list. `None` outside a list.
    pub dialog_action_list: Option<(usize, usize)>,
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
    pub tiles: Vec<TileRow>,
    /// Resource name to slot, as the runner's compiler resolves a bare
    /// identifier (`HenesysBGM`, `objMonkey`) to an index.
    pub resources: Shared<HashMap<String, f64>>,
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
    code_cache: std::cell::RefCell<HashMap<String, std::rc::Rc<Vec<gmvm::ast::Stmt>>>>,
    /// The last code/expression text resolved, with its tree. Dispatch is
    /// object-grouped, so one object's instances run the same action back
    /// to back — the previous text almost always matches, and a content
    /// comparison against the stored copy is far cheaper than hashing the
    /// whole text into the map above (a GML program can be a kilobyte).
    last_code: std::cell::RefCell<Option<(String, std::rc::Rc<Vec<gmvm::ast::Stmt>>)>>,
    /// Parsed action-parameter expressions, keyed by their exact text. The
    /// text never changes after load, so the same tree was re-parsed on every
    /// dispatch (room 1's Step events do that hundreds of times a frame).
    expr_cache: std::cell::RefCell<HashMap<String, std::rc::Rc<gmvm::ast::Expr>>>,
    /// The last parameter-expression text evaluated, with its tree — the
    /// same one-entry memo as `last_code`, for the map below.
    last_expr: std::cell::RefCell<Option<(String, std::rc::Rc<gmvm::ast::Expr>)>>,
    /// Reused op buffers for the present layers (world, screen, strip, menu,
    /// keys, cursor). The partition used to allocate all six every frame and
    /// drop their capacity at the end.
    pub draw_scratch: [Vec<crate::draw::Op>; 6],
    /// Reused id buffer for the boundary-event scans (Outside Room / View).
    pub boundary_scratch: Vec<i32>,
    /// Reused id snapshot for the object-grouped dispatch phases. Every phase,
    /// and every object inside it, used to copy its id list into a new `Vec`
    /// before dispatching; the phases run one at a time, so one buffer serves
    /// them all.
    pub(crate) dispatch_ids_scratch: Vec<i32>,
    /// Reused `(slot, id, frame count)` buffer for the animation advance. The
    /// per-frame `collect()` reallocated it as the room grew.
    pub(crate) animation_scratch: Vec<(usize, i32, f64)>,
    /// Pooled interpreter scopes: an action-parameter expression or code
    /// action used to construct a fresh `Scope` (locals vec, globals map,
    /// global-name set) per dispatch. The `Interp` shell itself borrows the
    /// host, so only its `vars` travels through the pool.
    pub(crate) interp_pool: Vec<gmvm::scope::Scope>,
    /// Recycled action-argument buffer: `action_args` built a fresh
    /// `Vec<Value>` per action execution.
    pub(crate) action_args_scratch: Vec<Value>,
    /// True while `events::action_args` holds `action_args_scratch`.
    pub(crate) action_args_in_use: bool,
    /// Resolved action lists by `(object, group, kind)`. The event lookup
    /// walked the parent chain and deep-cloned every `Action` (with its
    /// strings) once per dispatched instance; a room dispatches the same
    /// `(object, event)` hundreds of times a frame. The entry is shared, so a
    /// hit is two refcount bumps.
    action_lists_cache: std::cell::RefCell<TupleMap<(usize, u32, u32), CachedActionLists>>,
    /// Reused collision-phase buffers: the box copy, the cell grid, the
    /// local-slot maps and the pending sets, all cleared instead of dropped.
    pub(crate) collision_scratch: std::cell::RefCell<crate::collision::CollisionScratch>,
    /// Reused Draw-classification buffers: the five op-range vectors, the UI
    /// root map and the sort buffer. `present` hands the ranges back.
    pub(crate) draw_plan_scratch: std::cell::RefCell<crate::frame::DrawPlanScratch>,
    /// Reused window-root buffers: `window_roots` runs twice per frame and
    /// each call used to allocate a vector (the settle pass also built a tree).
    pub(crate) window_roots_scratch: std::cell::RefCell<WindowRoots>,
    pub(crate) window_current_scratch: std::cell::RefCell<WindowRoots>,
    pub(crate) window_shifts_scratch: std::cell::RefCell<WindowShifts>,
    /// The frame's bounding boxes, computed once per frame and reused by every
    /// collision and distance query. The instances only move through the event
    /// runner, so a box computed after the motion phase is good for the frame.
    boxes_cache: std::cell::RefCell<Option<BoxList>>,
    /// Capacity reused by the next `boxes()` rebuild. Taking the cache on
    /// invalidation kept the allocation alive across frames.
    boxes_scratch: std::cell::RefCell<Vec<(i32, crate::collision::Box2)>>,
    /// id -> cached box, rebuilt with `boxes_cache`. Collision probes walk
    /// every live instance, so looking the box up beats recomputing the
    /// origin-adjusted, rounded mask edges hundreds of times per frame.
    box_by_id: std::cell::RefCell<IdMap<crate::collision::Box2>>,
    /// `set_input` edge computation scratch: previous-frame sorted tables
    /// and the running pressed set, kept so a frame's input pass does not
    /// allocate four vectors. run_instance_code / program lookups also route
    /// through here indirectly via `code_cache`.
    pub(crate) input_scratch: [Vec<u32>; 4],
    /// Reused `(slot, wanted sprite)` buffer for the facing flip pass.
    pub(crate) face_scratch: Vec<(usize, i32)>,
    /// Reused visible-view snapshot for the boundary pass.
    pub(crate) boundary_views: Vec<(usize, i32, i32, i32, i32)>,
    /// Memoised `has_actions` answers by `(object, group, kind)`. Draw checks
    /// this per visible instance per frame; the parent-chain scan of
    /// `def.events` was repeated for every instance of an object.
    has_actions_cache: std::cell::RefCell<TupleMap<(usize, u32, u32), bool>>,
    /// Memoised per-phase object lists: the ascending objects that run a
    /// Step-family `(group, kind)` phase (own or inherited event). A phase
    /// used to hash `(object, group, kind)` for all 957 objects every frame;
    /// the list is rebuilt only when `clear_action_lists` runs.
    phase_objects_cache: std::cell::RefCell<TupleMap<(u32, u32), PhaseObjectList>>,
    /// Slot of `self_id`, refreshed whenever `self_id` is assigned or the
    /// instance vector is rebuilt, so the dozens of `get_ref(self_id)` calls
    /// per event skip the hash lookup.
    self_slot: std::cell::Cell<Option<usize>>,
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
    pub sprite_names: Shared<BTreeMap<i32, String>>,
    /// Object name to slot. `with("Name")`, `Object.field` and the resource
    /// reference all used to scan the 957-entry object table comparing strings.
    pub object_by_name: HashMap<String, usize>,
    /// Directional sprite pairs, filled by `index_facing_sprites`: sprite slot
    /// -> (left-facing, right-facing). The game swaps facing by hand in each
    /// object's own events (for NUBs, Alarm 2 sets sprite 16/19 toward the
    /// Monkey); there is no engine-level facing pass. The table is kept as
    /// indexed resource data — a frame must not overwrite a sprite an object
    /// selected in its own event.
    pub facing_pairs: std::sync::Arc<BTreeMap<i32, (i32, i32)>>,
    /// Sound slot to name: the DnD actions address sounds by index, the audio
    /// seam by name.
    pub sound_names: Shared<BTreeMap<i32, String>>,
    /// The runner's built-in constants: `c_red`, `vk_left`, `ev_draw`, ...
    /// They are values in the runner's name table, not variables.
    pub constants: Shared<HashMap<String, f64>>,
    /// This frame's drawing, in the order the Draw events asked for it.
    pub draw: crate::draw::DrawList,
    /// Number of trailing `cursorobject` ops in the last presented
    /// `draw.overlay` (the cursor layer). Deferred web shells re-rasterize the
    /// frozen modal background without them; never changes normal draw output.
    pub last_cursor_op_count: usize,
    /// Set by action_restart_game; the frame loop's caller decides what to do.
    pub restart: bool,
    /// Set by action_end_game / game_end: the window closes.
    pub quit: bool,
    /// Set by the injected `settingsgg` menu entry's click (see
    /// `gmrt::settings`): the shell opens the Settings panel. The
    /// frame loop's caller polls and clears it, like `quit`.
    pub settings_requested: bool,
    /// When `Some(0..3)`, interactive shells route `game_save` calls to
    /// `slots::local_slot_path(&self.audio_dir, slot)` so in-game autosaves
    /// update the active local save slot. `None` (default, headless/tests)
    /// keeps the original filename behavior byte-identical.
    pub active_save_slot: Option<u8>,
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
    /// Sound resources, classified the runner's way. Shared by every world:
    /// each room used to rebuild the table, copying every embedded sample.
    pub sounds: std::sync::Arc<gmsnd::table::Table>,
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
            id_index: IdMap::default(),
            object_ids: Vec::new(),
            tree_ids: Vec::new(),
            tree_slots: Vec::new(),
            dead_records: false,
            objects: Vec::new(),
            collision_table: None,
            // The runner's counter starts at 100000 and PRE-increments
            // (FUN_004aed84), so the first id is 100001.
            next_id: 100_001,
            next_ui_group: 1,
            clock: 0,
            room_change: None,
            frame_presented: false,
            skip_signature: false,
            skip_pending_signature: None,
            frame_skipped: false,
            pending_load: None,
            pending_dialog: None,
            dialog_answer: None,
            dialog_action_cursor: 0,
            dialog_action_list: None,
            self_id: 0,
            other_id: 0,
            event_depth: 0,
            scripts: std::rc::Rc::new(HashMap::new()),
            sprites: BTreeMap::new(),
            alarm_objects: Vec::new(),
            current_room: None,
            room_order: Vec::new(),
            persistent: Vec::new(),
            restored: std::collections::BTreeSet::new(),
            room_width: 0,
            room_height: 0,
            views: crate::view::Views::default(),
            tiles: Vec::new(),
            resources: Shared::new(HashMap::new()),
            globals: HashMap::new(),
            keyboard_string: String::new(),
            keyboard_key: 0,
            keyboard_lastchar: String::new(),
            keyboard_lastkey: 0,
            mouse_over: std::collections::BTreeSet::new(),
            current_event: (0, -1),
            boxes_cache: std::cell::RefCell::new(None),
            boxes_scratch: std::cell::RefCell::new(Vec::new()),
            box_by_id: std::cell::RefCell::new(IdMap::default()),
            input_scratch: Default::default(),
            face_scratch: Vec::new(),
            boundary_views: Vec::new(),
            has_actions_cache: std::cell::RefCell::new(TupleMap::default()),
            phase_objects_cache: std::cell::RefCell::new(TupleMap::default()),
            self_slot: std::cell::Cell::new(None),
            code_cache: std::cell::RefCell::new(HashMap::new()),
            last_code: std::cell::RefCell::new(None),
            expr_cache: std::cell::RefCell::new(HashMap::new()),
            last_expr: std::cell::RefCell::new(None),
            draw_scratch: Default::default(),
            boundary_scratch: Vec::new(),
            dispatch_ids_scratch: Vec::new(),
            animation_scratch: Vec::new(),
            interp_pool: Vec::new(),
            // (Scopes are pooled lazily on first use.)
            action_args_scratch: Vec::new(),
            action_args_in_use: false,
            action_lists_cache: std::cell::RefCell::new(TupleMap::default()),
            collision_scratch: Default::default(),
            draw_plan_scratch: Default::default(),
            window_roots_scratch: Default::default(),
            window_current_scratch: Default::default(),
            window_shifts_scratch: Default::default(),
            mouse_lastbutton: None,
            sprite_names: Shared::new(BTreeMap::new()),
            object_by_name: HashMap::new(),
            facing_pairs: std::sync::Arc::new(BTreeMap::new()),
            sound_names: Shared::new(BTreeMap::new()),
            constants: Shared::new(crate::constants::table()),
            draw: crate::draw::DrawList::default(),
            last_cursor_op_count: 0,
            restart: false,
            quit: false,
            settings_requested: false,
            active_save_slot: None,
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
            sounds: std::sync::Arc::new(gmsnd::table::Table::default()),
            music: gmsnd::music::MusicPlayer::default(),
            audio_dir: persistent_data_dir(),
            input: crate::frame::Input::empty(),
            released: Vec::new(),
            stale_keys: std::collections::BTreeSet::new(),
            stale_mouse: std::collections::BTreeSet::new(),
        }
    }
}

/// Mutable borrow of one instance through [`World::get`]. The box cache is
/// keyed on `x`, `y`, `sprite_index`, `image_xscale`, `image_yscale` and
/// `image_index`; `get` used to drop the whole cache on every borrow, and
/// ~25 builtins fetch `self` through here after touching only
/// hspeed/vspeed/alarms/vars (in the cage that reached 286 drops/frame and
/// ~89k box recomputes/frame). The guard snapshots those six fields on entry
/// and drops the cache on drop only if the caller actually changed one, so
/// every existing caller — including tests that write `x` through `get` —
/// keeps the old correctness with none of the churn.
pub struct MutInstance<'w> {
    world: *mut World,
    slot: usize,
    id: i32,
    snap: (f64, f64, i32, f64, f64, f64),
    _borrow: std::marker::PhantomData<&'w mut World>,
}

impl<'w> MutInstance<'w> {
    fn record(&self) -> &Instance {
        // Sound while the guard is in active use: the phantom borrow keeps
        // `World` and its instance vector unmoved, so `slot` still holds this
        // instance. Drop (below) re-validates the id instead, because the
        // borrow's last *use* can precede later world mutations in the same
        // scope, which may grow or compact the vector before the guard drops.
        // SAFETY (rustc 2024 raw-pointer autoref): address the vector through
        // a raw pointer to the field, then index without forming a place-ref
        // on `*self.world`.
        let base = unsafe { std::ptr::addr_of!((*self.world).instances) };
        // SAFETY: same as `record` — slot-valid for the guard's active use.
        let vec_ref: &Vec<Instance> = unsafe { &*base };
        &vec_ref[self.slot]
    }
}

impl<'w> std::ops::Deref for MutInstance<'w> {
    type Target = Instance;
    fn deref(&self) -> &Instance {
        self.record()
    }
}

impl<'w> std::ops::DerefMut for MutInstance<'w> {
    fn deref_mut(&mut self) -> &mut Instance {
        let base = unsafe { std::ptr::addr_of_mut!((*self.world).instances) };
        // SAFETY: same as `record` — slot-valid for the guard's active use.
        let vec_ref: &mut Vec<Instance> = unsafe { &mut *base };
        &mut vec_ref[self.slot]
    }
}

impl<'w> Drop for MutInstance<'w> {
    fn drop(&mut self) {
        // SAFETY: same phantom-borrow invariant as `record`; the guard's
        // world pointer is valid for the guard's whole life, and `get`
        // (not indexing) tolerates any slot movement since creation.
        let world = unsafe { &*self.world };
        let changed = match world.instances.get(self.slot) {
            // The slot still holds our record: compare the box fields.
            // NaN != NaN, so a NaN write invalidates too — the safe direction.
            Some(i) if i.id == self.id => {
                (
                    i.x,
                    i.y,
                    i.sprite_index,
                    i.image_xscale,
                    i.image_yscale,
                    i.image_index,
                ) != self.snap
            }
            // The vector moved under us (compaction after the last use):
            // invalidate conservatively rather than trust a stale snapshot.
            _ => true,
        };
        if changed {
            world.invalidate_box(self.id);
        }
    }
}

pub mod bbox;
pub mod collision;
pub mod eval;
pub mod host;
pub mod input;
pub mod instances;
pub mod load;
pub mod objects;
pub mod rooms;
pub mod spawn;
pub mod views;
pub mod windows;

/// Object name -> slot. Loaded worlds carry the prebuilt index; hand-built
/// worlds (tests, probes) only fill `objects`, so the index is an accelerator
/// with a scan fallback, not a requirement.
fn object_slot(world: &World, name: &str) -> Option<usize> {
    world
        .object_by_name
        .get(name)
        .copied()
        .or_else(|| world.objects.iter().position(|d| d.name == name))
}

/// Elements of `sorted` that are not in `other`, both sorted ascending.
fn merge_difference(sorted: &[u32], other: &[u32], out: &mut Vec<u32>) {
    let (mut i, mut j) = (0, 0);
    while i < sorted.len() {
        while j < other.len() && other[j] < sorted[i] {
            j += 1;
        }
        if j >= other.len() || other[j] != sorted[i] {
            out.push(sorted[i]);
        }
        i += 1;
    }
}

/// Add the caller-reported edges to a sorted, deduplicated list.
fn merge_edges(out: &mut Vec<u32>, extra: &mut Vec<u32>) {
    extra.sort_unstable();
    extra.dedup();
    for &value in extra.iter() {
        if let Err(at) = out.binary_search(&value) {
            out.insert(at, value);
        }
    }
}

fn key(name: &str, index: Option<u32>) -> String {
    match index {
        None => name.to_string(),
        Some(i) => format!("{name}[{i}]"),
    }
}
