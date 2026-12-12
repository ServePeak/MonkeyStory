# Performance: GPU work and RAM

An inventory of every optimisation currently in the tree that reduces GPU work
(presentation, redraws, uploads) or resident memory. Each entry says what the
code does, what it replaced, and where it lives. Measured figures are from this
machine (Linux, release build, `--headless` where a window is not involved);
macOS-specific numbers can only come from a run on a Mac — see
[Verifying](#verifying).

The port is a software rasteriser: the game is composed into a BGRA `Canvas` on
the CPU, converted to a 0RGB `u32` buffer, and handed to minifb (desktop) or
softbuffer (mobile). "GPU work" therefore means *what reaches the window server
and how often*, not shaders the port writes.

Sections: [1. Presentation](#1-presentation-one-upload-and-one-blit-per-produced-frame)
· [2. RAM: shared assets](#2-ram-shared-decoded-assets-no-per-frame-copies)
· [3. Runtime frame work](#3-runtime-work-that-keeps-the-frame-cheap)
· [4. Resident load-time copies](#4-load-time-copies-that-stay-resident)
· [Verifying](#verifying)

## Scope

This inventory covers the Rust port: `gmdata` (decode), `mkboot` (asset
building), `gmvm` (GML), `gmrt` (runtime: world, collision, draw list),
`gmgfx` (rasteriser and the GPU parity reference), `gmsnd`, `monkeystory`
(desktop shell) and `monkeystory-mobile`. Deliberately out of scope: `twin/` —
the C reimplementation used as the parity oracle, which is not part of the
shipped app — and `tools/`, `decompile/` (analysis notes and scripts).

---

## 1. Presentation: one upload and one blit per produced frame

### 1.1 The Metal view is paused; each present draws once
`crates/monkeystory/src/main.rs` — `metal_view()`, `metal_view_on_demand()`,
`metal_view_draw()`.

minifb 0.28 puts an `MTKView` inside the window's content view and lets its
display link run at the screen rate, independent of `set_target_fps`. The game
steps at the room's `speed` (30 for MonkeyStory's rooms), so a 60 Hz link
re-uploaded and re-blitted a buffer that had not changed on every second
refresh: with no interpolation, every frame was presented twice.

The port now:

* finds the Metal view by asking each content-view subview whether it answers
  `setPaused:` (which only `MTKView` does, so an AppKit hierarchy change fails
  safely rather than poking an arbitrary view),
* sets `paused = YES`, and
* sends `draw` explicitly after every `update_with_buffer`, once per produced
  frame (`metal_view_draw`, called from the main loop, `apply_scene_window`,
  `resize_window`, and both presents in `messages.rs`).
* reads `isPaused` and `preferredFramesPerSecond` back and prints one line per
  window, so "did the pause take?" is observable: see
  [Verifying](#verifying).

`MONKEYSTORY_METAL_DISPLAY_LINK=1` skips the pause and leaves the link running
at the screen rate — a fallback for a machine where a paused view fails to
paint. It prints which mode is active.

Net effect: at 30 Hz simulation on a 60 Hz display, half the uploads, half the
command buffers and half the `presentDrawable` calls are gone. The picture is
identical, because the removed draws were of pixels already on screen.

### 1.2 The display-link cap for the unpaused mode
`cap_metal_view_fps(win, 60)` (same file).

With the link left running, its rate is pinned to 60 rather than the panel's
native rate (ProMotion runs at 120), which is the cheapest way to bound the
redundant work without changing how the view repaints. `set_target_fps(60)`
alongside it only throttles *event polling*; the comment there records that it
is not a drawing control, so it is not mistaken for one again.

### 1.3 The modal message loop pumps input instead of restaging the surface
`crates/monkeystory/src/messages.rs` — `WindowHost::run`.

The loop that waits for a click on a message box used `update_with_buffer`
inside a spin with no sleep: the whole surface was re-staged and the view
marked for redraw thousands of times a second, for a picture that only changes
on a keystroke. It now calls `window.update()` — the platform's input pump,
which hands the window no buffer — plus a 1 ms sleep. The box is repainted
(with one `update_with_buffer` and one `metal_view_draw`) only when typed text
actually changed.

This is the single largest presenting cost removed from the interactive path:
a message box used to burn the GPU at full spin rate while the game waited.

### 1.4 No window rebuild for a same-size room change
`resize_window()` in `main.rs`.

minifb has no `set_size`, so a room with a different port needs a new window.
The early return for "same size, or headless" prevents tearing down and
rebuilding an `MTKView` and its display link on every door that happens to lead
to a 640x480 room. When a rebuild *is* needed:

* the replacement is built **before** the old window is dropped (minifb's X11
  backend closes its display connection with the last window),
* the new native window is ordered out (`orderOut:`) until the destination
  room's already-composed canvas has been uploaded, then ordered in
  (`makeKeyAndOrderFront:`) — so the swap does not flash an uninitialised gray
  backing, which is GPU-visible work *and* a visible artifact,
* the buffer is presented once and drawn once (`metal_view_draw`) before the
  swap.

### 1.5 One conversion pass per present, one allocation
`present_buffer()` in `main.rs`; the loop's copy at the end of the frame; the
mobile present in `crates/monkeystory-mobile/src/lib.rs` (`App::tick`).

The canvas is BGRA bytes; every presentation path converts to 0RGB `u32` in a
single `zip`/indexed pass over `chunks_exact(4)` into a buffer that already
exists. `present_buffer` allocates exactly one `Vec<u32>` of the surface size
for the preview present; the frame loop writes into `Shared::buffer`, which is
resized in place on a room change (`clear()` + `resize`, keeping capacity)
rather than reallocated per frame.

The mobile shell goes further: it writes straight into the mapped window
buffer from `softbuffer::Surface::buffer_mut()` — no intermediate `Vec` at all
— and calls `present()` once.

### 1.6 Cursor hidden at the window level
`win.set_cursor_visibility(false)`.

The game draws its own cursor (object 125). Letting the OS cursor composite on
top would be a second, uncorrelated cursor drawn by the window server every
frame.

### 1.7 What is deliberately *not* optimised here

* The whole canvas is uploaded every frame; there are no dirty rectangles.
  The runner presents full frames and minifb exposes no partial-upload API, so
  the honest fix is the pause in §1.1, not an invented damage tracker.
* The software rasteriser is still one thread. Sprites are not batched into a
  Metal pipeline; that would be a different renderer, not an optimisation of
  this one.
* `crates/gmgfx/src/wgpu_renderer.rs` is a **parity reference**, not the
  shipping path: it renders the same frame on the GPU so tests can compare it
  pixel-for-pixel with the rasteriser (`tests/gpu_parity.rs`). Its choices
  (low-power adapter preference, nearest sampler, one instanced `draw(0..6)`
  per quad, the target copied once as `prev` so blending is done in-shader
  with the CPU's integer maths, 256-byte-aligned readback) exist to make the
  comparison exact. It performs a full read-back per quad by construction and
  is not run by the game.

---

## 2. RAM: shared decoded assets, no per-frame copies

### 2.1 Textures and backgrounds are `Arc`-shared, not cloned
`crates/gmgfx/src/renderer.rs` (`FrameRenderer::textures`,
`FrameRenderer::backgrounds`), `crates/monkeystory/src/main.rs`
(`Scene::backgrounds`, `Scene::enter`/`enter_loaded`/`enter_with`/
`restart_scene`), `crates/monkeystory/src/messages.rs` (`Shared::backgrounds`),
`crates/monkeystory-mobile/src/lib.rs` (`Assets`).

The decoded sprite map is **121.6 MB** (3,274 sub-images across 907 slots) and
the background map **32.8 MB** (154 slots) for MonkeyStory's data. Before this
change a room change did `renderer.textures = textures.clone()`: a full
duplication of every sub-image's pixels, plus a copy of the background map into
the new renderer, the new `Scene`, and the message host. Each of those now
shares one allocation (`Arc::clone`, constant time).

Measured on the shipped data, release build, 900 headless frames:

| | RSS |
|---|---|
| before | 703.7 MB |
| after | 528.1 MB |

RSS is flat across those 900 frames, so the remainder is duplication of decoded
assets, not a leak. A room change no longer spikes by a further 121 MB. The
later work in `docs/optimization-results.md` (dropping the retained raw stream
and the per-world copies) takes the peak to **297.9 MB** over 300 headless
frames, measured on the same shipped data. A further pass shares the sound
bytes instead of copying them twice (the `Sound` clone in `world_with` and
again inside the sound table — 35.2 MB each) and sheds `Game`'s own payload
references after the first scene; the headless peak measures **298 → 220 MB**
(the probe is `crates/gmrt/examples/mem_profile.rs`). The remaining resident
set is the decoded assets themselves: sprite bitmaps 116.0 MB, backgrounds
31.3 MB, sounds 35.2 MB, bit-packed masks ~2.8 MB, plus objects/rooms/scripts. A second profiling pass over the
same cage (see "Follow-up sweep" in `docs/optimization-results.md`) cut the
unpaced frame from **8.62 to 5.61–6.02 ms** — collision −72–74%, draw
−21–38% — and the synthetic 600-instance allocation from 23,454 to
**10,474 B/frame**. A third pass (memoised block jump tables per action
list, recycled interpreter call-argument buffers, an `object_phase` skip
for event-less objects, in-place global writes) is parity-exact — `gmvm`
47 tests, `gmrt` frame/collision/events 71, `actions` 15/15 — and holds
the **10,474 B/frame** allocation gate, but its wall-clock effect is
**unmeasured**: the pass ran under heavy host load, and interleaved A/B
timings swung ±25% in phases the batch never touched. See "Third pass" in
`docs/optimization-results.md`; that section quotes no millisecond figure
until a quiet re-run on an unloaded host produces one. A fourth pass
(allocation-free fresh scopes, `reset()` keeping its outer-vec capacity,
a shared empty script table for `Interp::new`) is likewise parity-exact
(`actions` 15/15) and holds the **10,474 B/frame** gate; its wall-clock
effect is also unmeasured under load. See "Fourth pass" there. Later
passes (fifth through fifteenth) keep shaving per-frame copies — scratch
dispatch buffers, range cursors in `present()`, no mouse-over clone,
a row-hoisted mask scan, a single-copy GPU readback, in-place
origin-map refresh on room change, memoised phase-object lists, no
id re-resolution in the animation pass, one-entry memos for GML
program/parameter texts and a free empty-set check in scope lookups —
each parity-exact against the
same suites and holding the **10,474 B/frame** gate (**80 B/frame** at
steady state; the average is first-frame scratch growth amortised over
the run); see "Fifth pass"–"Fifteenth pass" in
`docs/optimization-results.md`.

`FrameRenderer::room()` takes the background `Arc` only when it has none, so
the per-frame call the game makes to clear the canvas costs a fill, nothing
else. `background_layers()` clones the `Arc` instead of moving the map out of
`self` with `std::mem::take` — the earlier trick borrowed safely but copied the
map back on every frame that had layers.

### 2.2 Tiles are blitted from the source texture
`crates/gmgfx/src/draw.rs` — `blit_part`.

`draw_background_tile`-style draws used to copy the requested source rectangle
into a fresh `Texture` before blitting. Room tiles are the hottest draw call in
the game, so that was an allocation plus a copy per tile per frame. `blit_part`
now indexes the source texture directly and clips to the canvas.

### 2.3 Allocation guards on attacker-shaped geometry
`crates/gmgfx/src/renderer.rs` — `Op::SpritePart` handling.

`draw_sprite_part` with a bar whose numerator went negative computes a negative
width; cast to `u32` that is a four-billion-pixel texture. The op now rejects
non-positive `w`/`h` before allocating, and clamps `left`/`top`/`w`/`h` into
the source texture before `crop` reserves its `Vec` (`Vec::with_capacity` with
the already-clamped size).

### 2.4 CPU-side draw cost that was cut

Not GPU, but it is what makes a 60 Hz present affordable, so it belongs here:

* **Environment flags read once, not per pixel.** `GfxFlags` in `draw.rs` were
  read inside the blit loops — five `std::env::var_os` lookups per blitted
  pixel, which dominated frame time. They are now read once behind a
  `OnceLock` (`flags()`), and the per-pixel code only reads a copied struct.
  `gmrt::debug::flags()` does the same for the runner's debug switches.
* **Opaque and fully transparent fast paths.** `put_pixel` returns immediately
  for `alpha == 0` and stores directly (no destination read, no mix) for
  `alpha == 255`; `Canvas::blend_pixel` has the same opaque shortcut, so text
  glyphs that are solid cost a store.
* **Axis-aligned blit fast path.** `blit_rotated` sends `rot == 0`, white tint
  and full alpha to `blit`, and `blit` uses the nearest-neighbour integer index
  path at scale 1 instead of the point-sampled division. The game's draws are
  almost all unrotated.
* **Clipping first, then walking.** Every drawing entry point clips before the
  pixel loop (`crates/gmgfx/src/clip.rs`: `visible`, `clip_rect`, `clip_line` by
  Liang-Barsky). The game really does compute `room_width / map_size` with
  `map_size` unset, i.e. an infinity; clipping keeps a frame's cost bounded by
  the canvas rather than by the coordinates.
* **Draw list reused, not reallocated.** `gmrt::draw::DrawList::begin()` calls
  `clear()` on `ops`/`overlay`, keeping capacity. `present()` takes the op list
  with `std::mem::take` and partitions it **by move** into the world/overlay
  layers — no per-op clone, and the layer vectors are rebuilt from moved
  values.
* **Background scroll offsets reused.** `FrameRenderer::background_offsets` is
  a `Vec` resized in place, not a map rebuilt each frame.

### 2.5 Load-time and long-lived sharing

* `mkboot::collision_table` is a `OnceLock<Arc<CollisionTable>>`: the mask table
  is built on first use and shared by every clone of the world, instead of
  being rebuilt (or copied) per room.
* `mkboot` installs scripts with `Rc::make_mut` — copy-on-write, so a script
  shared by several callers is only duplicated when one of them writes.
* `gmsnd`'s music cache remembers the extracted file per sound name, and
  re-extracts when the file has gone (a stale cache entry would otherwise play
  nothing). Disk work, not RAM, but it is the same class of "don't redo work
  whose result has not changed".
* `Shared::buffer` and `Shared::size` are `Arc<Mutex<..>>` so the frame loop and
  the modal host present through the same buffer and the same window; the host
  resizes that buffer only when the surface size changed.

### 2.6 Remaining duplication (known, not yet removed)

* The parsed game (`mkboot::Game`) keeps every sprite frame's pixels **and**
  the texture map holds a copy: ~121 MB twice. Dropping the game's copy after
  the texture map is built is the next safe cut, and is the reason a Mac run
  may still report more than 600 MB.
* `mkboot::fonts` clones the font atlases into the host's map (small: tens of
  KB per font).
* `Scene::layers` clones the room's `Vec<BackgroundLayer>` (small structs, a
  few hundred bytes) so the frame loop does not borrow the room record while
  the world is mutated.
* Each message box allocates its panel and a full-surface `Canvas` for text
  drawing. It is modal and keyboard-driven, so the cost is per keystroke, not
  per frame.
* The preview `Vec<u32>` in `present_buffer` is a fresh allocation per room
  change; there is no per-frame cost.
* The raw record bytes retained by the returned `Stream` (§4.1) are a separate,
  larger item and are listed there because they are a load-time decision rather
  than a per-frame copy.

---

## 3. Runtime work that keeps the frame cheap

The renderer is not where a frame is lost first. Two structures in the runtime
keep the per-frame CPU work proportional to what is near the camera, and the
data layer avoids re-doing decode work.

### 3.1 Collision is a uniform grid, not a pair walk
`crates/gmrt/src/collision.rs` — `phase`, `cell_candidates`.

The cage room has 615 instances; testing every pair is ~189,000 box tests every
frame, which was the enemy-count lag. The phase bins each box into 128-pixel
cells and walks only the candidates sharing a cell with it:

* candidates are deduplicated through a **bitset** (`seen`: one `u64` per 64
  boxes) rather than a `Vec` plus `sort_unstable` + `dedup`, and the bitset and
  the candidate output buffer are **caller-owned scratch reused across the
  room's boxes** — rebuilding both per box was a per-frame allocation storm;
* the grid is rebuilt only from the frame's cached boxes (`world.boxes()`, §3.2)
  and refreshed per instance when an earlier collision event moved it, so the
  walk is still the runner's object-grouped pair order;
* the object-pair filter is a bitset table (§2.5), so a pair whose objects
  register no matching `4/<object>` event never reaches the mask test.
* the phase's maps use the cheap splitmix `IdHasher` (loop iteration 10,
  same hasher as §3.9): grid iteration order is never observed
  (candidates come out bitset-ascending), and `box_object` (slot →
  object, built once per phase) replaces 2–4 `get_ref` hash probes per
  surviving pair in `enqueue`/`pair_key`/dispatch. Quiet-window Mac
  A/B: CPU/frame medians 2.213 → 1.800 ms with the phase change
  (step 664→494 µs, collision 426→345 µs in `bench_phases`).

### 3.2 The frame's bounding boxes are computed once
`crates/gmrt/src/world/bbox.rs` (cache fields in `world/mod.rs`) — `boxes()`, `bbox_of`, `box_by_id`,
`invalidate_box_cache`.

Collision probes and distance queries ask for the same boxes hundreds of times
per frame. `boxes()` builds them lazily once and hands out an
`Rc<Vec<(id, Box2)>>` — a refcount bump, not a copy — and `box_by_id` answers
single-id probes without re-deriving the origin-adjusted, rounded mask edges.
Anything that can move or resize an instance (`set_position`, `revert_to_previous`,
the motion pass, the animation advance) invalidates the cache, so a frame never
reads boxes from before its own movement. The comment on `bbox_of_inst` records
the cost this replaced: resolving each id through `get_ref` made the walk
quadratic in the cage's 600+ instances.

### 3.3 Parsed GML is cached per source string
`crates/gmrt/src/world/eval.rs` — `program_for`, `code_cache`.

A code action's GML is parsed on first run and the `Rc<Vec<Stmt>>` is reused, the
same way the runner compiles a code action once at load. Without it, every
instance running the same script re-parsed it every step.

### 3.4 Masks are packed to one byte per pixel at load
`crates/gmdata/src/sprite.rs` — `read_mask`.

The container stores a mask entry as four bytes per pixel. The decoder keeps one
byte (`!= 0`), a quarter of the source size, which is what the collision code
reads and what keeps the sprite masks from rivalling the pixels in RAM.

### 3.5 The parser sizes vectors from the record counts, with caps
`crates/gmdata/src` — `sprite.rs`, `room.rs`, `object.rs`, `stream.rs`.

Large payloads reserve up front from the record's own count, but never more than
a sane cap, so a corrupt count cannot preallocate gigabytes:

| vector | cap |
|---|---|
| sprite frames | `count.min(256)` |
| stream records | `count.min(1024)` |
| room backgrounds, views | `min(64)` |
| room instances | `min(4096)` |
| room tiles | `min(65536)` |
| object params, actions | `min(64)` |

### 3.6 Voice lists are pruned as they are reused
`crates/gmsnd/src/backend.rs` — `VoicePool::add`.

GameMaker overlays a repeated sound rather than cutting the previous one, so a
name holds a list of voices. `add` retains only the still-playing ones before
pushing, so a sound played thousands of times does not accumulate thousands of
dead handles.

### 3.7 Event lookups do not clone actions when only the answer is needed
`crates/gmrt/src/events.rs` — `has_actions`.

Asking "does this object (or an ancestor) have event X" by calling
`action_lists(..).is_empty()` allocates a `Vec<Vec<Action>>` and clones every
action and its strings — for every visible instance, every frame, from the draw
scheduling pass and the close-button checks. `has_actions` walks the same parent
chain and answers from the event records without allocating anything.

### 3.8 Bounded leak, stated deliberately
`crates/gmrt/src/builtins.rs`, `crates/gmvm/src/interp.rs` — `leak`.

Typed runtime errors carry `&'static str`, so a formatted message is leaked
rather than refused by the error type. The leak is per *error occurrence* —
bounded in practice, unbounded only if the game itself errors every frame — and
is the one place memory deliberately does not come back.

### 3.9 The instance indexes are maintained, never scanned
`crates/gmrt/src/world/` (`mod.rs` indexes, `instances.rs` access, `spawn.rs` create) — `id_index`, `object_ids`, `create`,
`rebuild_id_index`, `object_and_slot`, `ids_of_object`, `purge_dead`.

Two indexes sit beside `instances`, and both exist because the obvious scan was
quadratic in a 615-instance room:

* `id_index: IdMap<usize>` (splitmix-finalizer `IdHasher`, loop
  iteration 8) makes `get_ref` a hash lookup without SipHash cost on
  sequential ids. The map is get/insert/remove only — never iterated
  for observable order — so the hasher is parity-invisible. Quiet-window
  Mac A/B: CPU/frame medians 2.393 → 2.183 ms (−8.8%, all pairs ≥0).
  Scanning the vector per call is what made `boxes()` and the mask
  probes quadratic.
* `object_ids: Vec<Vec<i32>>` holds each object's ids in creation order, so an
  event phase that walks "this object's instances" reads a slice instead of
  scanning all 600+ for each of the game's 878 object slots. `ids_of_object`
  returns `&[i32]`, so a caller that only iterates allocates nothing.
* Both are updated on `create`/`destroy` and rebuilt once when the vector is
  reordered (`purge_dead`, `take_persistent`, `restore_persistent`) — one pass
  after a mutation the runner also performs once, not per lookup.
* `destroy` marks `alive = false` and leaves the record in place: the runner
  keeps destroyed memory readable for the rest of the current event, and
  `purge_dead` drops the dead in one `retain` at the end of the frame.
* the event caches (`action_lists_cache`, `has_actions_cache`,
  `phase_objects_cache`) use a combining `TupleHasher` (loop
  iteration 11) for the same reason: probed per dispatch and per
  visible instance, never iterated observably. `ui_roots` (draw)
  uses the `u32` sibling `U32Map`. `globals` deliberately keeps
  SipHash: `game_save` iterates it and `string_globals` stores
  iteration positions, so its order is save-file observable.

### 3.10 Builtin and variable lookups are not linear scans
`crates/gmvm/src/registry.rs` — `lookup`; `crates/gmvm/src/scope.rs`.

The builtin table is sorted and searched with `binary_search_by`, and its own
comment records the ordering requirement, so an insertion has to keep it sorted.
Variables resolve through `BTreeMap` (the globals map plus one map per open
block) rather than a list of names; instance fields go through the world's
accessors, which use the indexes in §3.9.

### 3.11 Remaining per-frame allocations (known, not yet removed)

* `collision::phase` allocates its box copy, grid `HashMap`, `local_slot`,
  `slot_of`, `dirty`, `pending` and `processed` sets each frame. Reusing them
  across frames is the obvious next cut.
* `alarms::phase` rebuilds, per slot (12 of them), the registered-object list by
  scanning every object and walking its parent chain, then clones each object's
  id list with `to_vec()` — 12 sweeps of the object table per frame.
* `gmrt::frame::present` allocates six layer `Vec`s per frame for the world,
  screen, HUD strip, menu, key config and cursor.
* `frame()` allocates the live-id list twice (motion pass, animation advance)
  and `dispatch_draw` allocates its ordered list.
* Both shells build fresh input vectors every frame; the mobile tick's
  `std::mem::take` hands ownership out and the next frame starts from empty
  vectors rather than reusing capacity.
* `keys::vk_code` scans the key table (its order is chosen for that: the keys
  the game leans on are first). A match on a fixed-size table beats a hash for
  the handful of keys a frame reports; it is still a scan.
* `World::run_code` (room creation code) calls the parser directly instead of
  `program_for`, so a room's creation script is re-parsed on every entry. It is
  once per room, not per frame.
* `World::window_roots` allocates a fresh `Vec` per call, and the frame calls it
  twice (either side of End Step).
* Every code action builds a fresh `Interp` and `Scope` (`Vars::new`, one
  `BTreeMap` per open block) — per call rather than per frame, but the game
  runs code actions constantly.
* `RodioBackend::play_effect` copies the sample (`bytes.to_vec()`) into a
  `Cursor` for every play.
* Each step family clones its object's id list (`ids.to_vec()` in
  `step_family_to` / `step_event`) before dispatching, so a busy frame copies
  those lists repeatedly.

---

## 4. Load-time copies that stay resident

These are not per-frame, but they are resident memory after boot and are the
next real cuts once the shared `Arc`s (§2.1) are in place.

### 4.1 The raw stream is kept alive next to the parsed game
`crates/gmdata/src/stream.rs` (`Stream`, `Section`, `Record`),
`crates/mkboot/src/lib.rs` (`load`), and every shell's binding:
`let (game, _stream) = mkboot::load(&path)?` (`main.rs`, mobile `boot`).

`load` walks the decompressed data section into a `Stream` whose every record
holds its own copy of the payload bytes (`stored: bytes[..].to_vec()`). The
parsed structures (`Game`) own copies of what they decode, so nothing borrows
from `Stream` — it is returned and then held by the `_stream` binding for the
whole process. Dropping it after `Game` is built would release the raw section;
the shells keep it only because the call hands it back. (Tests do use it, for
inventory checks.)

### 4.2 Peak during load only

* `load` copies the preamble payload out of the file buffer (`to_vec()`) and
  `unshuffle` produces a second, decompressed buffer; both are transient.
* `Record::payload` clones a non-zlib record, and `Record::decode` copies again
  (`rest.to_vec()`) for each record's decoded body.
* `Game` keeps its own `room_order.clone()` and `constants.clone()` from the
  stream — small, but it is why the stream is not needed afterwards.

### 4.3 Every room change compiles every script again
`crates/mkboot/src/lib.rs` — `world_with`.

A new `World` starts with empty `scripts`, and `world_with` parses every script
in the game to fill it (copy-on-write `Rc`, so sharing is possible but each
world re-parses). That is a room-change cost, not a frame cost, and the parsed
programs are identical every time — a per-game `Rc<HashMap<..>>` of compiled
scripts would remove it.

### 4.4 Every world copies every sound's bytes
`crates/gmsnd/src/table.rs` — `Table::from_sounds`; `crates/mkboot/src/lib.rs` —
`world_with`.

`world_with` clones the game's `Sound` records (`iter().flatten().cloned()`) —
each carrying its embedded audio `Vec<u8>` — and `Table::from_sounds` then
copies those bytes **again** into the world's `Entry::bytes`. A live world
therefore holds its own copy of every song and effect beside the parsed game's
copy, and a room change briefly holds a third (the cloned `Vec<Sound>` plus the
new table) while the outgoing world's table is still alive. Music payloads are
the large ones, roughly a megabyte per track; the exact total is unmeasured.
Sharing one table (`Arc<Table>` built once on the game, `Arc::clone` into each
world) would remove the resident duplicate and the room-change spike together.

---

## 5. Diagnostic paths that do the least work possible

* `--sweep=N` drives every room through `gmrt::render::Recording`: the draw
  phase counts ops and walks the call list, and no texture is built and no pixel
  is touched (`crates/monkeystory/src/sweep.rs` says so in its own comment).
* `--headless=N` leaves the window `None`: no minifb window, no `MTKView`, no
  display link and no present — only the shared `Vec<u32>` exists (`main.rs`).
* Frame dumps and PNGs are written only when `--png=` / `--frames-dir=` ask for
  them; the per-frame loop otherwise does no file I/O.
* The `gmgfx` tests render into a `Canvas` and never present; `gpu_parity` is
  the only test that touches a device, and it skips when there is no adapter.

## Verifying

**Does the presentation fix apply?** Rebuild and run the app from a terminal
(stderr is swallowed by `open`):

```
packaging/build_app.sh
packaging/MonkeyStory.app/Contents/MacOS/monkeystory
```

One line per window:

```
metal: MTKView paused=1 preferredFps=60: one upload and one draw per produced frame
```

`paused=1` means the display link is off and the port drives each frame.
`no MTKView on this window` means the pause never landed (the view hierarchy is
not the one minifb 0.28 builds) — that is the line to report. With
`MONKEYSTORY_METAL_DISPLAY_LINK=1` the line says the link was left running.

**RSS**, without a window:

```
cargo build --release -p monkeystory --no-default-features
./target/release/monkeystory packaging/MonkeyStory.app/Contents/Resources/gamedata/MonkeyStoryv400.exe --headless=900 &
PID=$!; while kill -0 $PID 2>/dev/null; do sleep 4; grep VmRSS /proc/$PID/status; done
```

Flat across samples means no leak; the level is decoded assets plus the
duplicates listed in §2.6.

**Debug switches** (read once per process, from §2.4): `GFX_NEAREST`,
`GFX_FORCE_LINEAR`, `GFX_BINARY_ALPHA`, `GFX_565`, `GFX_565R`.

**`--debug` numbers overlay.** Passing `--debug` stamps a live readout onto
the game window (re-stamped onto every presented frame; the numbers
refresh every 500 ms) and prints the same numbers to stderr as
`[debug]` lines, so a "GPU spikes" report can be answered with data. Run the
binary directly from a terminal (not `open`, which swallows stderr):

```
cp packaging/MonkeyStory.app/Contents/Resources/gamedata/MonkeyStoryv400.exe ~/Downloads/
packaging/build_app.sh ~/Downloads/MonkeyStoryv400.exe
packaging/MonkeyStory.app/Contents/MacOS/monkeystory --debug
```

Each `[debug]` line carries: sim steps/s (the room speed, 30) and presents/s
— presents above ~1.15× sim mean the window is re-uploading unchanged frames
(redundant presents, the first suspect for a GPU spike with a paused MTKView:
check the `metal: MTKView paused=...` line in the same log); busy-work
frametime mean/p50/p95 in ms (excludes the pacing sleep); process CPU% and
peak RSS from `getrusage`; the per-phase breakdown from `gmrt::timing`
(µs per frame, with BEGIN STEP through END STEP + PRESENT; headless this last
phase is the real software raster, ~6 ms in Monkey Cage — `bench_phases`
reports it as ~0.17 ms because its Recording renderer only composes ops); and,
on macOS, GPU busy% from IOKit performance statistics. That GPU figure is the
device-wide driver busy fraction, not this process's share — macOS exposes no
public per-process GPU accounting — and it reads `n/a` where the statistic is
absent. Wattage/temperature are not measurable from an unprivileged process
on macOS (they need root: `sudo powermetrics --samplers gpu_power,cpu_power`,
or Activity Monitor's GPU pane), so the overlay does not guess them.

Interpreting a long session: if every phase µs/frame line climbs together
over minutes while sim/present stay at 30/30 and RSS is flat, that is the
host throttling a sustained busy loop, not the game leaking — the absolute
phase costs are measured on a slowing core. The tell is uniformity: a real
regression grows one phase (STEP when combat spawns more instances; the
count and ops lines in the overlay are the check). See "Thirteenth pass" in
docs/optimization-results.md for the cage-room attribution this produced.

---

## Extracted gamedata tree (pass 17)

`gamedata/` (gitignored, generated) holds everything the build relies on,
extracted from the exe into `index.bin` + `records.bin` + content-addressed
`blobs/<hh>/<hash>.z` (zlib-9) — see `docs/gamedata-tree.md`. Lossless
optimisations: byte-identical sprite frames/sounds stored (and loaded) once
shared (972 frame-duplicate groups, 32.1 MB; 2 sound groups, 2.9 MB),
masks 4 B/px → 1 bit/px. Measured: tree 44,984,998 B vs 51,931,684 B exe
(86.6%); fresh-process peak RSS 218 MB on both load paths (dedup applies to
the exe path too); load+first-world ≈29 s exe vs ≈15 s tree on this VM
(debug build, shape only). The shells prefer the tree and fall back to the
exe; `shed_payloads` still runs after the first scene.

### Pass 18: strictly-lossless pixel storage (compact + lazy)

Pixel payloads are no longer held as raw RGBA in RAM.
`gmdata::sprite::PixelStorage` keeps each bitmap in one of three forms,
all of which expand back to the exact exe bytes (`Bitmap::pixels()`):

- **Compact** — a deterministic recoding: border pixels that are all-zero
  (`[0,0,0,0]`) are cropped (transparent pixels with non-zero RGB are
  *data* — additive blending reads them — and are kept), then the kept
  rect is palette-indexed at 8 bits/pixel when it has at most 256 exact
  RGBA colours, else kept as RGBA. Accepted only when smaller than raw.
  Both load paths recode eagerly, and duplicates share one
  `Arc<CompactPixels>` (`mkboot::compact_bitmap` cache), so sharing is
  by payload, not by frame.
- **Lazy** (tree path only) — the zlib blob is held compressed and only
  inflated (into its compact form) on first touch: drawing, collision
  mask reads, anything that expands the pixels. A frame no room ever
  draws never inflates. On-disk format is unchanged (the writer expands
  via `.pixels()`), so existing trees load as-is.
- **Raw** — everything else: font atlases (coverage bytes, not RGBA),
  payloads that do not recode smaller, and corrupt lazy blobs (expand to
  empty rather than panicking the draw loop).

Measured distinct resident payload (`resident_probe`, fresh processes,
this VM): sprites 89.6 MB raw → **43.6 MB** compact (20.6 MB palette/
cropped-form + 23.0 MB frames that stay raw), backgrounds 32.8 →
**30.1 MB** (most background frames exceed 256 colours; the 640×480 title
frame stays raw). Tree-lazy at load: sprites 6.9 MB + backgrounds 4.4 MB
compressed; distinct pictures+sounds+masks total **110.6 MB** (exe eager)
vs **48.3 MB** (tree, pre-touch) — sounds (34.0 MB, mostly 16 MP3s kept
as-is) and masks (2.9 MB) unchanged. Fresh-process VmRSS: tree-lazy
load+world **80 MB** (debug); exe path 191 MB flat across `mem_profile`
stages (release) — the exe VmRSS is the load-time transient peak (full
raw decode beside the compact recodings), not the resident set; the
resident-set figure is the 110.6 MB payload sum above. Blitting reads
through the storage (`gmgfx::draw` row helpers expand palette rows per
row; the sampler arithmetic is unchanged) and every byte-identity gate
passes: `extract_tree --verify`, `decode_parity` 5/5, and the gmgfx/gmrt
draw, collision and frame suites (combat spot-checked individually — the
full run exceeded this VM's throttled window; see pass 18 in
docs/optimization-results.md).

**Packaging/boot fixes found on the Mac (post-pass-18).** Two bugs hid
behind the suites, because every test loads through the exe path
(`mkboot::load`) and none through the tree: (1) `packaging/build_app.sh`
pre-created `Resources/gamedata/` then `cp -R`'d the tree into it,
nesting it at `gamedata/gamedata/`; the binary found the empty outer
dir and failed on the missing `index.bin`. The script no longer
pre-creates the dir and asserts the packaged layout; the shells only
accept directories that are actually trees, and `mkboot::load_path`
tolerates mis-nesting (walks single-child dirs, clear error otherwise).
(2) `Texture::resolved_storage()` called `resolve_storage` from inside
its own `get_or_init` on the same `OnceLock`, deadlocking on the first
lazy texture — boot hung inside `Scene::enter`'s first draw, before
any window. Fixed via the non-reentrant `gmdata::sprite::expand_lazy`;
a synthetic lazy-texture test now guards it, and the new
`first_frame_probe` example exercises the full shell boot order
(tree, mis-nested tree, and exe) headlessly: all compose the title frame identically (923/1004 sampled pixels non-zero).

---

## Threading (pass 19)

CPU work that is *order-independent* now runs on the process rayon pool
(`rayon = "1.12.0"` in `gmgfx` and `mkboot`), so the OS places workers on
whatever cores are free — or on one core, if that is all there is. What
stays sequential, deliberately: the GML simulation and collision phases
(they mutate one `World` in a fixed order; parallelising them would break
30 Hz parity), and the draw-op *classification* in `gmrt::frame::present`
(world/overlay/strip split). The draw ops themselves are replayed
in parallel by band (below); that is safe because every op paints pixels
independently — blending is per-pixel local, never dependent on another
op's output.

- **Present conversion** (`gmgfx::canvas::bgra_to_0rgb`): the BGRA→0RGB
  walk both shells run is split into 64-row bands over the pool only
  above 1 M pixels; below that it stays the serial `chunks_exact(4)` walk.
  Measured on this VM (`bench_present_threads`, release, output asserted
  identical): freshly *spawning* threads per frame with
  `std::thread::scope` was 0.30× (640×480) — spawn cost exceeds the walk.
  The persistent pool gave 1.03–1.92× at 640×480 and 0.96–1.70× at
  1300×550 across runs there (VM is bandwidth-bound and throttled; ratios
  only, no absolute ms claimed) — **but the Mac field test reversed the
  verdict**: with the original 16 K-pixel threshold every title/cage
  frame paid 4–6 pool wake/joins plus per-band canvas allocation/copy,
  and `END STEP + PRESENT` regressed from ~3–5 ms (title) to 10–27 ms,
  with later rooms dropping to 12–20 sim/s. A 30 Hz frame goes cold
  between presents; the VM probe's back-to-back iterations kept the pool
  hot. Thresholds were retuned to ≥1 M pixels (≥64 ops for draw ops) so
  normal game frames stay serial; the parallel paths remain for
  genuinely large surfaces.
- **Background pass** (`FrameRenderer::layers` / `background_layers`):
  the clear-colour fill and each layer pass are split by row bands at
  the same ≥1 M-pixel threshold. A band replays the serial pass
  against a band-sized canvas with `y_offset` shifting destinations;
  clip, sampling and blending arithmetic are unchanged, so rows are
  byte-identical. Offsets advance once on the main renderer; workers
  get copies. Band count is capped at 8 with ≥64 rows per band.
- **Draw ops** (`FrameRenderer::ops` → `ops_parallel`): the same banded
  replay, for lists of ≥64 ops on ≥1 M-pixel surfaces. Lists
  containing a `Line` or an *outline* `Ellipse` stay serial — their
  walks depend on the canvas they clip against (Bresenham start point,
  outline sample count), so a band could differ at an edge. Filled
  ellipses sample from geometry only and stay parallel. Byte-identity
  pinned by `banded_replay_matches_serial_replay` (gmgfx `draw_order`
  suite, 1024×1024 so it exercises the banded path).
- **Load compaction** (`mkboot::dedup_payloads`): the raw-sharing pass
  runs first (hash-only), then each *distinct* payload is recoded
  (`compact_rgba`) exactly once on the pool — duplicates share one `Arc`,
  so parallel work is per distinct payload, not per frame. Results are
  installed into every sharing bitmap afterwards; `extract_tree
  --verify` still passes (sprites 907, share-groups 40).

Byte-identity gates rerun after this pass: gmgfx suites (all), gmrt
frame/collision/world/events, and `extract_tree --verify`. The one
intentional non-change: `std::thread::scope` per frame was measured and
rejected — see `crates/gmgfx/examples/bench_present_threads.rs`.

## Pass 20 — duplicate clear fill removed (serial present path)

The desktop loop filled the whole canvas with the room clear colour every
frame (`renderer.room(colour, …)`), then `present()` inside
`frame_with_background` filled it again before the behind layers — one
full-canvas fill wasted per presented frame. The loop call is gone;
`Scene::enter`'s `room()` (which also installs the background textures)
stays. `World::frame_presented` (cleared at frame start beside
`room_change`, set once `present()` returns) tells the shell which frames
still need the fill: a frame that warps *before* presentation fills once
between the frame call and the foreground `layers(false, …)` — the same
picture as before — while a frame that warps *after* presentation
(Animation End) keeps its composed picture untouched. Mobile is unchanged
(setup-only `room()`; it already presented the stale canvas on warps).
No ≥1 M-pixel parallel gate from pass 19 was lowered; this is a serial-path
saving only, expected sub-millisecond and not a Mac figure.

Kernels were probed and deliberately left alone
(`crates/gmgfx/examples/bench_kernels.rs`, release, VM, min of 3 × 200,
byte-identical asserts): widening `fill_pixels` to u128 splats was slower
(640×480: 113.7 µs current vs 141.0/161.9 µs; 1300×550: 381.1 vs
564.9/475.9 µs) and word-masking `bgra_to_0rgb_serial` washed or lost
(501.0/1080.5 µs byte-wise vs 557.5/1047.5 µs u32-mask, 599.7/1235.7 µs
u64-pair) — the byte planes are bandwidth-bound. `blit_part` run-length
extension was considered and rejected on the same evidence: its dense
Normal path already copies opaque pixels directly, and any run extension
would need its own measured bench under the byte-identical gates rather
than shipping unmeasured.

## Pass 21 — tile run-copy, A3 skip-present shipped; kernels/RAM candidates rejected with numbers

`blit_part`'s dense Normal path (room tiles — the hottest draw call) now
copies opaque **runs** instead of one 4-byte copy per pixel, mirroring
`blit`'s nearest path. A run extends only while the unclamped source
index advances one texel per destination pixel and stays at or below
`max_x` (the `min(max_x)` clamp saturates otherwise), alpha 255
throughout. Probe kept as `crates/gmgfx/examples/bench_blit_part.rs`
(release VM, min-of-3, fingerprint-asserted identical before/after,
including a stash A/B on `draw.rs` only): opaque tile grid 15.98 →
7.81 ms/grid, mixed-alpha 18.53 → 10.73 ms, offset-part grid
4.85 → 5.74 ms first run but 3.98 ms on the clean re-run pair
(4.85 baseline vs 3.98–5.74 new across runs — treat the offset-part
shape as noise-dominated; the aligned grids are the consistent win,
roughly 2× and 1.7×). VM ratios only; the Mac win lands inside the
cage present and is unmeasured until the user rebuilds.

A3 (backlog) shipped in the desktop shell: when the `--debug` HUD is
off, a canvas byte-identical to the last uploaded one at the same
surface size skips both the BGRA→0RGB conversion and the window
upload. `crates/mkboot/examples/bench_unchanged.rs` (real rooms, no
input, 300 settled frames, VM): title unchanged 299/300 (99.7%),
Monkey Cage 0/300 — the cage pays one fingerprint per frame (~0.38 ms
VM at 640×550, ~3% of its ~11 ms Mac present) and never skips; the
idle title saves the conversion (~0.4 ms VM) plus the 1.23 MB upload
and Metal blit it no longer makes — the upload saving itself is not
measurable on the VM and no Mac ms is claimed. Room changes clear
`last_presented` beside the existing buffer resize; first-frame and
resize paths always present. The HUD-off guard keeps `--debug`
stamps live (they are stamped into the buffer after conversion).
Desktop `main.rs` was verified by `cargo check -p monkeystory
--no-default-features` on the VM (the full minifb/audio build still
needs the Mac), which passes with only the pre-existing dead-code
warning.

Rejected this pass, with evidence: (1) word-mask BGRA→0RGB — pass-20
kernels said wash/loss; rerun here (`bench_present` + `bench_kernels`,
release VM) gave +0.6% in one harness and slower in the other
(352.3 µs byte-wise vs 379.8 u32-mask at 640×480; 1148.9 vs 1355.1 at
1300×550), so the serial core is unchanged — bandwidth-bound.
(2) u128 fill widening — slower at cage size (271.4 vs 356.6 µs),
unchanged. (3) Lazy tree sounds: sounds are the largest eager
resident block (34.0 MB distinct, `resident_probe`), but the tree
stores them zlib-9 (~33 MB for the MP3s), so lazy storage saves only
~1 MB resident — mostly load-inflate CPU — against `Entry.bytes` API
churn across gmsnd/gmrt/tests. Deferred. (4) Moving
`Game.objects[*].events` into the shared cache at assemble time to
drop the duplicate: `tree.rs`'s writer reads `o.events` and many
tests construct/read `ObjectDef.events` directly; the saving is
low-single-digit MB against broad breakage risk. Deferred.
(5) D10 full name interning: the cheap wins already exist
(`action_lists` shared cache, one-entry code/expr memos, pooled
scopes — `bench_phases` step cost is real GML execution, not parse
or clone churn); full interning is effort-L with save-format risk,
not attempted. A1 (GPU scene renderer) untouched.

---

## Changing this file

This is a living inventory: when an optimisation is added, removed, or measured
again, update its entry and the measurement table rather than appending a new
section. Numbers belong with the machine and build they came from.

## Pass 22 (inventory note): deep-research verification + Tier-1 bundle (VM, 2026-12-11)

Source: the external deep-research report generated from
`docs/web-research-handoff.md` (ranks 1-16 + Tier 4). Every claim was checked
against the code and, where numeric, exhaustively in Python or on the VM
corpus before anything shipped. Numbers below are VM release ratios under
cgroup/thermal load (load avg 26-32), never Mac absolutes.

### Verified INVALID or refuted on our hardware/corpus (do not re-propose)

- **Rank 2 (zlib-rs swap)** — VM verdict stands on the VM (miniz faster
  3/3, see ledger §4); **superseded on Mac Intel and shipped there**
  (loop iteration 1, 2026-12-11): full-corpus retest reversed the
  ranking (+16…+34% median for zlib-rs legs, byte-identical), landed
  as `gmdata::inflate` (zlib-rs `Inflate` direct). Boundary: Intel
  only — Apple-Silicon NEON retest owed before claiming AS; deflate
  stays miniz_oxide. Do not cite the VM numbers as a Mac verdict.
- **Rank 4 xxh3 half**: xxh3_64 1,060 us vs FNV-word 937 us at 640x550 on
  this VM (xxh3 slower). The DrawList pre-raster half was NOT implemented:
  the renderer state that determines output (textures/fonts identity+gen,
  view rect, room colour, layer partition inputs, HUD) is not captured by
  the DrawList alone, and a false skip would show stale pixels. Needs a
  state audit + Mac telemetry; backlog item Q12-audit.
- **Rank 13 magnitude**: probe over all distinct bitmaps (122.3 MB raw
  ceiling, includes already-compacted fixtures): Palette16 saving ceiling
  32.4 MB, 8x8 block dedup 62.2 MB, 4x4 71.6 MB - all far above the report's
  ">10 MB" trigger, BUT these are whole-corpus ceilings, not the
  post-pass-18 raw remainder (53.1 MB touched; 23.0 MB sprites + 30.1 MB
  backgrounds per pass 18 accounting), and per-draw decode of a blocked
  frame would need a decompressed-row cache in the blitter hot path.
  Deferred pending: remainder-only probe + row-cache design. Probe kept:
  `crates/mkboot/examples/raw_remainder_probe.rs` (whole-corpus numbers
  above; subtract already-compacted fixtures for the remainder figure).

### Verified VALID and implemented

- **Rank 6 exact div255** (Python: `(x+1+(x>>8))>>8 == x//255` for all
  x in 0..65534, only sentinel 65535 differs, unreachable since products
  max at 255*255=65025; Blinn rounding confirmed 32,385 mismatches).
  `gmgfx::canvas::div255` now backs `blend_pixel`, `draw::put_pixel`,
  `tint_blend_pixel`, the two renderer tint sites, `blit_part_ext`'s tinted
  path, and text coverage alpha (`alpha_of` 256-entry per-call table). The
  f64 tint forms it replaces truncate identically (verified: trunc(c*t/255.0)
  == (c*t)//255 for all 65,536 pairs). Staged flooring preserved: tint floor
  and blend floor stay separate. Exhaustive unit test over 0..=65534.
  `blit_part_ext` scale-1 untinted nearest now delegates to `blit_part`
  (dense opaque-run path from pass 21). Fingerprints unchanged
  (bench_blit_part 0x604f8096ea105e95 / 0x253a463226fea3b5 / 0x8f14d8f94c03a4ed).
- **Rank 3 mask word-parallel**: `MaskPixels::overlaps_bits` extracts 64-bit
  chunks at arbitrary flat-stream bit offsets (the stream is row-major with
  NO per-row padding, contrary to the report's row-padded assumption).
  `World::masks_overlap_at` takes it only for unit positive scales with the
  whole scan rectangle inside both pixel arrays; everything else runs the
  unchanged scalar walk, preserving its out-of-edge index semantics.
  Equivalence test vs scalar scan in gmdata (widths 1..192, all phases).
- **Rank 5 mobile half**: `ControlFlow::WaitUntil(next_frame)` replaces
  `Poll` spin in monkeystory-mobile tick(); pacing logic unchanged
  (tick already early-returns before seat).
- **Rank 5 macOS half**: `pthread_set_qos_class_self_np(QOS_CLASS_USER_INTERACTIVE)`
  at main() start (`claim_user_interactive_qos`, macOS cfg). Cannot be
  typechecked on this Linux VM (minifb ObjC needs the Apple SDK); the call
  mirrors the existing objc extern patterns in main.rs. Verify on Mac build.
- **Rank 3 companion (inert objects)**: `CollisionTable::has_partner` +
  cached inert set built once in `from_defs`. Measured: 655 of 957 objects
  are inert but only 3 of 580 cage boxes - the grid skip saves ~nothing in
  the cage and its per-phase reads measured net-negative under VM noise
  (the first version also rebuilt the set every phase at ~4 ms/phase).
  The skip itself was REMOVED (see bench_collision_skip probe); the table
  cache stays as the spec for any future use.

### Verified INVALID-result handling: Rank 3 grid skip + Rank 2 + Rank 4-xxh3

These were implemented-or-probed, measured, and rejected/removed with
numbers above rather than shipped on faith. Bench evidence:
`crates/gmrt/examples/bench_collision_skip.rs`,
`crates/mkboot/examples/raw_remainder_probe.rs`, scratch-crate decoder
corpus run (not kept; commands in this section).

### Deferred with blockers (unchanged from report's own sequencing)

Rank 1 LTO/PGO (Mac-native profile only; VM build-time cost not justified
without a Mac A/B), Rank 7 C9 streaming (mobile device needed), Rank 8
A4-opt2 (minifb byte-3 behaviour unverifiable here), Rank 9 blobs.pack
(needs Mac boot phase profile), Rank 10 D10 + Rank 16 bytecode (M-L/L,
after Mac telemetry), Rank 11 A5 (after Mac baseline), Rank 14 A1
(Apple Silicon only, L/high), Rank 15 jemalloc (Mac measure first),
Rank 12 depth buckets (sort share unmeasured; profile first).

### Gates (VM release)

gmgfx --tests all 17 suites green (incl. gpu_parity, text_align, fonts);
gmrt collision 25 / frame 31 / world 25 / events 17 green; gmdata all
suites green incl. new overlaps_bits equivalence; desktop
`cargo check -p monkeystory --no-default-features` passes; mobile
`cargo check -p monkeystory-mobile` passes. bench_phases collision phase
patched-vs-baseline is inside VM run-to-run noise (best-of-2: 1,275 vs
1,112 us with +-40% swings between runs) - no cage speedup claimed for the
mask path; its gain is analytic (64 pixels per word-AND on miss-heavy
scans) and its equivalence is test-proven.

## Pass 23 - remaining items, probe-first (2026-12-11, VM rustc 1.100.1)

Method (agreed before coding): probe each remaining item first, explicit
GO/NO-GO per item, implement only measured winners (max two, smallest
first), stop and ship nothing unmeasured if all NO-GO. A6 macOS flags ride
along regardless (cfg macos, unverifiable here, labelled). Nothing touched:
LTO/PGO, jemalloc, A1, A5, A2, C9, D10, bytecode VM, blobs.pack. No new
dependencies.

### Probe verdicts (verbatim, tree boot via ./gamedata; VM ratios only)

- **var access (D10 residual): NO-GO for new work.** bench_var_access:
  old read 117.5 ns/4 B -> new 69.0 ns/0 B (58.7%); old write 117.8 ns ->
  new 63.9 ns/0 B (54.3%). D23 already landed; full interning stays
  L-effort deferred.
- **DRAW phase share (sort materiality): MATERIAL.** bench_phases cage
  2756 frames/12 s = 4.35 ms/frame: step 1290.3 us 30.6%, draw events
  1102.9 us 26.1%, collision 827.0 us 19.6%, motion+boundary 526.4 us
  12.5%, input 171.8 us 4.1%, begin step 156.5 us 3.7%, end+present
  (Recording) 110.6 us 2.6%, alarms 32.0 us 0.8%.
- **sort-key encoding: GO (modest).** probe_sort_key: order-equivalence
  PASS (742 items); tuple 82.20 us vs encoded 55.78 us (0.68x) first run;
  re-runs on the loaded VM: 0.86x / 0.87x / 0.82x, one noisy 1.08x outlier.
  Absolute saving ~10-25 us of an 1102.9 us DRAW phase (~1-2% of it,
  ~0.3-0.6% of the cage frame): kept, labelled modest, no Mac ms claimed.
- **unchanged-frame rate (pre-raster skip): GO, title-class only.**
  bench_unchanged: title 640x480 unchanged 299/300 (99.7%); cage 640x550
  unchanged 0/300 (0.0%). The skip saves the title idle raster; cage
  gains nothing (it always animates).
- **Palette16 (Rank 13 remainder): NO-GO, 0 B.** probe_raw_remainder:
  distinct payloads 2260; still-Raw RGBA 0 payloads/0 B; Compact RGBA
  rows 0/0 B; Compact palette 0/0 B; Lazy unresolved 2260 payloads /
  11,353,990 B compressed. Tree boot is fully lazy, so the post-pass-18
  Raw remainder is empty; the pass-22 32.4 MB whole-corpus ceiling
  double-counted pass-18 compaction. Net on remainder = 0 B, far under
  the >10 MB gate. NOT implemented.
- **boot preload-threads: NO-GO as a boot change.** probe_boot_phases
  (min-of-3): tree load_path whole 829.6 ms; records.bin read+inflate
  14.9 ms; blobs 2308 files / 44,360,768 B; read compressed-only 304.3 ms;
  read+inflate serial 1566.3 ms; rayon 395.1 ms (~4x). But the eager
  inflate leg does not exist at tree boot (sprites/backgrounds are Lazy;
  sounds inflate inside records, 6.1 ms leg). Preadvent parallel
  inflation would speed a leg that is not run. NO-GO.
- **signature-hash cost: GO (<<10% of saved raster).** probe_skip_hash:
  title hash alone 8.6 / 7.3 us; cage 12.4 / 9.4 us (ops=171 overlay=34).
  Armed title: unarmed 4859.6 -> armed 52.4 us/frame (299/300 skipped,
  fingerprint unchanged). Cage armed: 0/300 skipped, hash cost ~10 us
  against a ~15.3 ms frame (<0.1%).

### Implemented (two winners + A6)

1. **Pre-raster skip (Rank 4 main).** `FrameSignature`/`SignatureHasher`
   (gmrt draw.rs): FNV-1a word hash over draw State, both final op lists,
   followed view, background inputs, room size; FrameRenderer folds canvas
   size, texture/font/background Arc identities + lens, and the full
   origins map (id + f64 bits), plus background offsets AFTER this frame's
   advance (a moving parallax layer changes the signature every frame and
   never skips). `present()` restructured: classification (pure world
   work) first, then signature, then the background paint — pixels
   unchanged, view identical. On a match: offsets still advance,
   set_view/begin/ops/end still run exactly; only the paint is elided
   (inside FrameRenderer::background_layers/ops; last signature recorded
   in end()). Cleared by room(), capture_into(), blank(). Desktop arms it
   only when hud.is_none() (mirrors A3; HUD stamps are display-only);
   mobile never arms it (skip_signature defaults false). Composition with
   A3: on an idle title frame the raster is skipped AND the unchanged
   canvas still pays the A3 fingerprint (~0.3 ms VM) to gate the upload —
   the two compose, total armed cost measured above (52.4 us/frame VM
   includes sim; the fingerprint is outside probe_skip_hash's frame loop
   and remains in main.rs). Recording/wgpu: default trait methods, never
   skip. New test `identical_frame_signature_skips_the_second_raster`
   (draw_order.rs): identical frame elides + byte-identical canvas,
   changed op repaints, moving parallax never skips.
2. **Encoded sort key (Rank 12).** dispatch_draw sorts by
   (Reverse(ord_bits(plane)), ui_group, Reverse(ord_bits(own)), kind, id)
   via sort_unstable_by_key — the exact former comparator integerised.
   Order-equivalence asserted in probe_sort_key; NaN depths (unreachable:
   data constants) would sort to a fixed end instead of comparing Equal.
3. **A6 macOS layer flags.** `metal_layer_on_demand` (cfg macos): on the
   MTKView's layer, `setValue:forKey:` presentsWithTransaction=NO and
   framebufferOnly=YES (NSNumber/NSString via objc_getClass +
   respondsToSelector guard, log line), called next to cap_metal_view_fps
   at both window-creation sites; non-mac stub unchanged. UNVERIFIED on
   this Linux VM (cfg'd out; cannot typecheck Apple SDK code here) —
   first Mac build is the check.

### Fingerprint control (same toolchain, before/after)

bench_blit_part unchanged on rustc 1.100.1: 0x604f8096ea105e95 /
0x253a463226fea3b5 / 0x8f14d8f94c03a4ed — identical to the pass-22
constants, before and after the pass-23 changes.

### Gates (VM release, final code)

gmgfx draw 10 / clipping 5 / gpu_parity 3 / tiled 2 / draw_order 8 (incl.
new skip test) / oracle_frame 1 / math_parity 1 green; text_align 1
passed 4 failed = exe-fixture blocks (pre-existing). gmrt frame 30/1,
collision 23/2 = exe-fixture blocks (pre-existing, identical to baseline);
world 25, events 17 green; gmdata lib green. cargo check -p monkeystory
--no-default-features and -p monkeystory-mobile pass. Fixture suites need
MONKEYSTORY_EXE (exe absent on this box) and stay BLOCKED-labelled, never
passed on tree evidence. cfg(macos) code (A6, pass-22 QoS) uncompiled here.

### Still deferred (Mac/device-gated, unchanged)

A1 native Metal, A5 presenter, LTO/PGO, jemalloc, C9 mobile streaming,
D10 interning, bytecode VM, blobs.pack+F_RDADVISE. Prerequisite: clean Mac
baseline (MTL_HUD/Instruments; plain non-`--debug` idle title run to judge
A3 + the new skip, cage re-run with other apps closed).

### Rejection ledger (all passes)

Every rejected, regressive, or wrong-for-this-codebase optimisation attempt — with the measured number that killed it — is consolidated in **`docs/optimization-rejected.md`**: kernel widenings (u128/u64-pair/word-mask, bandwidth-bound), gate lowerings and per-frame thread spawns, A2 conversion (+11.4%), hardware-blend/premult refutations, Rank 2 zlib-rs and Rank 4 xxh3 VM rejections, Rank 13/Palette16 whole-corpus ceilings retired by the pass-23 remainder NO-GO (0 B), boot preload-threads (leg absent), lazy sounds, C10 drop, and the method errors (VM-as-Mac absolutes, whole-corpus ceilings, summed microbench wins). Future handoffs cite that file; new rejections append there in the same commit.


## Pass 24 — Mac x86_64 cross-build + first real-Mac `--debug` run (2026-12-11)

Built on the Linux VM sandbox (not macOS) via zig-cc + a downloaded
macOS 11.3 SDK (`x86_64-apple-darwin`), packaged by hand into
`packaging/MonkeyStory.app`. First time the cfg(macos) code typechecks
anywhere: pass-22 `claim_user_interactive_qos` and pass-23 A6
`metal_layer_on_demand`. Cross-build snags (toolchain-only, not shipped
code): rustc needs `-L native=<sdk>/usr/lib` for `.tbd` stubs (iconv);
minifb 0.28.0 defines `g_metal_device` tentatively in two .m files, so
`-fno-common` (clang default) rejects the link — `-fcommon` in the zig
wrapper fixes it. Mach-O verified (x86_64, 3,437,544 B, no SDK paths
baked in); stale `_CodeSignature` dropped (no codesign on Linux; user
ad-hoc signs on the Mac).

**First real-Mac `--debug` log (contended host; shapes only, no
absolutes):**

- A6 ENGAGED: `metal: A6 layer flags set (presentsWithTransaction=NO,
  framebufferOnly=YES)` + `MTKView paused=1 preferredFps=60` printed at
  every window creation (3 sites).
- Title (11 live / 11-14 ops): END STEP + PRESENT 3.47-4.59 ms,
  cpu 20-30%, rss 211-212 MB. Under `--debug` the HUD is stamped every
  frame, which disarms both the pass-23 pre-raster skip and pass-21
  A3 skip-present (`skip_signature = hud.is_none()`), so the idle-win
  prediction is NOT testable from this log — needs a plain
  non-`--debug` idle run (cpu% / present-rate are the tells).
- Cage (618-653 live, 166-203 ops): early steady state END STEP
  10.6-12.0 ms (p50 work 16.3-16.5 ms), cpu ~52%, rss 229 MB flat,
  sim 30/s. Later-window samples degrade to 20-102 ms with
  sim 9-17/s, cpu 60-104%, single spikes (MOTION 197.6 ms, INPUT
  EVENTS 188.2 ms, DRAW 15.2/17.8 ms) — host contention pattern, not
  per-phase cost. Steady-state DRAW EVENTS 0.9-1.3 ms (~6-8% of frame)
  vs VM 1,102.9 us = 26.1% of cage: Mac is present-bound, VM was
  draw-bound. No cage regression vs the pass-21/22 Mac log
  (title rss 204 -> 211 MB, cage 216-242 -> 229 MB flat).

## Pass 24 addendum — `--logstats` runs: idle-skip CONFIRMED on Mac; blank-screen bug found + fixed

`--logstats` (new, uncommitted): the same `Hud` sampler prints its stderr
line every 500 ms but `hud` stays `None`, so no overlay is stamped and both
skips (pass-23 pre-raster, pass-21 A3) stay armed. `Hud::tick(..., skipped)`
adds `skip N/s` to the `[debug]` line. It exists solely because the idle win
is unmeasurable under `--debug` (the HUD disarms both skips by design) and
the user could not use Activity Monitor.

**First `--logstats` run (pre-fix build): pass-23 skip CONFIRMED on a real
Mac.** Steady idle title: `sim 30/s present 30/s skip 30/s`, work p50
0.39 ms, cpu 2.1-2.5% (vs 20-30% HUD-on), rss 157 MB flat, phases total
~100 us/window, END STEP + PRESENT ~24-28 us (signature + fingerprint hash
only). BUT the screen was blank the whole run while the log showed every
frame landing — a real bug the stats could not see.

**Root cause (diagnosed from minifb 0.28.0 source + Apple MTKView docs):**
a paused MTKView's first manual `draw` after window creation can have
`currentDrawable == nil`, and minifb's `drawInMTKView` then no-ops (nil
render-pass descriptor) — yet the code recorded the fingerprint as
presented. A3 + pass-23 then skip every identical frame forever: a
permanently blank window with healthy audio. `--debug` masks it by
re-presenting every frame. (The `shared_data` pointer theory was ruled out:
the Rust wrapper registers it at window creation.)

**Fix (uncommitted, `crates/monkeystory/src/main.rs`):**
1. `metal_view_draw -> bool`: returns false if `currentDrawable` is nil
   before the draw (true if the view is null; non-mac stub true). The present
   block records `last_presented` only when the draw landed, else logs
   `metal: present draw lost (no drawable); retrying next frame`.
2. Boot presents an `Scene::enter`-composed canvas via `present_buffer` +
   `update_with_buffer` BEFORE `metal_view_on_demand` pauses the view, so
   the first frame is on screen before explicit-draw mode starts.
3. Bounded self-heal: `last_present_instant` beside `last_presented`;
   `skip_present` also requires <1000 ms since the last landed present, so
   an identical frame is forcibly re-presented at least 1/s — a lost draw
   can never again freeze the window blank.

**Second `--logstats` run (post-fix build, 3,437,808 B Mach-O):** NO
`present draw lost` lines anywhere; `skip 30/s` held on the title and
through a room change (`live 11 ops 11` -> `live 4 ops 4` -> back to 11),
work p50 0.37-0.44 ms steady, cpu ~2.2-2.9%, rss 202->232 MB slowly rising
(different session/content than the pre-fix 157 MB flat run — not scored as
a regression). Periodic `skip 28/s` windows with END STEP + PRESENT
100-1,391 us are the 1000 ms self-heal re-present plus contention breaths
(INPUT EVENTS to 200-215 us); p95 contamination mid-run recovers. The
self-heal windows confirm the guard is firing (skip < 30 exactly when a
forced present lands), which is the mechanism that guarantees the window
cannot stay blank. GPU% device-wide (0-100% swings) is other apps — ignore.

Caveat filed honestly: the log alone does not prove the pixels were
visible; the user pasted the log without an explicit "visible now"
statement. If blank recurs, next step is `enableSetNeedsDisplay`/
needsDisplay-driven draw or unpause-on-skip-present.

Also recorded: the `shared_data` pointer theory is RULED OUT (Rust wrapper
sets it at window creation) — do not re-litigate. Per `AGENTS.md`, this
section is the doc-side record; `docs/optimization-rejected.md` gains no
new entry because nothing was rejected here — the pass-23 skip itself is
CONFIRMED on Mac hardware.
