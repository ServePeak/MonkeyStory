# Optimisation backlog: GPU work and RAM

Changes that are **not** in the code yet, with the evidence for each and the
effect to expect. For what is already done, see `docs/performance.md`. This file
records proposals only: it changes no code.

IDs are stable so this file can be referenced from commits. `Effect` is the
expected outcome, `Effort` is S (< half a day), M (a day), L (multi-day), and
`Risk` is about parity, not implementation difficulty — every drawing change here
must still pass the frame fingerprints and `gpu_parity`.

## Order of work

1. **C1, C2, C3** — safe, measurable memory cuts (~120 MB plus the raw stream
   and per-world audio).
2. **D12, D1, D2, D3, D4** — copy/allocate churn; lowest risk to visuals.
3. **B1, B3, B8** — rasteriser fast paths; parity is already pinned by tests.
4. **A3** — skip presenting an unchanged frame.
5. **A1, A2, A5** — the presenter project (own Metal surface or a vendored
   minifb). Largest GPU win, largest effort.

---

## A. Presentation / GPU work

Current state: the software canvas is uploaded whole once per produced frame
(640×480×4 = 1.17 MB) and the paused `MTKView` blits it. At 30 Hz that is
~35 MB/s of upload, plus one full-surface `replaceRegion` and one blit per frame.

| ID | Change | Effect | Effort | Risk |
|---|---|---|---|---|
| A1 | GPU scene renderer | upload goes to zero, CPU blit gone | L | high |
| A2 | Dirty-rectangle upload | upload proportional to changed rows | L | medium |
| A3 | Skip present when unchanged | 0 uploads on static screens | S | low |
| A4 | One surface buffer, no conversion copy | −1.17 MB RAM, −1.17 MB/frame copy | M | medium |
| A5 | One resizable window for the process | no MTKView/display-link churn per room | M | medium |
| A6 | Layer flags and buffer details | small, bundles with A5 | S | low |
| A7 | Mobile: render straight into the window buffer | −1.17 MB copy/frame on mobile | M | low |

### A1. Draw the scene on the GPU instead of uploading a canvas
Evidence: `crates/gmgfx/src/wgpu_renderer.rs` already renders a quad with the
rasteriser's exact integer blend (shader comment: hardware blending rounds at the
unorm8 store, so the shader blends against a copy of the target and writes the
CPU's byte). `tests/gpu_parity.rs` compares it pixel-for-pixel against the CPU
path.

What is missing is making it the runtime: upload the sprite atlas and background
textures **once**, then draw the frame's `Op` list as instanced quads straight
into the drawable. That removes, per frame: the CPU blit loop, the BGRA→0RGB
conversion, the 1.17 MB upload and the full-surface `replaceRegion`.

Make the target the `MTKView` drawable (or a wgpu surface) instead of a texture,
and the read-back disappears too. Keep `FrameRenderer` as the reference oracle so
parity remains testable.

The blend must stay the CPU's integer source-over (`(s*a + d*ia) / 255`, flooring
divide). Doing it in the fragment shader against a sampled copy of the target is
what `wgpu_renderer` proves works; a fixed-function `ALPHA_BLENDING` would drift.

### A2. Upload only the damaged region
The rasteriser knows which rectangles it wrote: `FrameRenderer::op` can union the
destination boxes it touched, and the room clear marks the whole surface. A
per-frame damage list would let the presenter upload row spans instead of 480
rows.

This needs an API minifb 0.28 does not have: `update_with_buffer` copies the
whole buffer and `drawInMTKView` calls `replaceRegion` for the full surface. Two
routes: vendor minifb and add a region entry point, or write the presenter (A5)
and use `replaceRegion` per damaged rect.

Worth it for the frame-rate-independent cases: a 640×480 room where the HUD and
the player change means a few thousand pixels per frame, not 307k.

### A3. Do not present a frame identical to the one on screen
Evidence: the main loop presents every simulation step unconditionally
(`main.rs`, end of the loop), and `metal_view_draw` draws once per present.

A cheap fingerprint already exists (`Canvas::fingerprint`, FNV over the buffer).
Hashing 1.17 MB of CPU time per frame against skipping a 1.17 MB upload plus a
GPU blit is worth measuring (F) before choosing the hash; a per-row hash is the
stronger variant, and a row changed test also feeds A2. Skip
`update_with_buffer` + `metal_view_draw` when nothing changed.

Static cases that exist in this game: the title screen at rest, an open menu over
a still room, a message box (the modal loop already avoids this, §1.3 of
`docs/performance.md`), and any room where the game is waiting on input.

Caveat: a skipped present must still pump events (`window.update()`), or input
stalls. Also note what "unchanged" means here: the game draws its own cursor
every frame (object 125) and most rooms have an animating instance, so identical
frames may be rarer than the title screen suggests. The measurement in F decides
whether this pays; it costs nothing to instrument before committing to it.

### A4. Keep one surface-format buffer
Today: the canvas is BGRA `Vec<u8>`, `present_buffer`/the loop convert it to a
0RGB `Vec<u32>` (`Shared::buffer`), and the window takes that. Two full-surface
buffers exist, and 307k pixels are converted per frame.

Options, cheapest first:
1. Keep `Shared::buffer` but convert only rows A2 reports as damaged.
2. Make the render target itself `Vec<u32>` so the blitter writes the surface
   format directly; `Canvas::pixels` becomes a byte view for PPM/PNG and the
   tests. Removes the conversion entirely and one 1.17 MB buffer.
3. If A1 lands, the question disappears.

### A5. One window for the whole run
Evidence: `resize_window` builds a new `Window` (and therefore a new `MTKView`
and display link) whenever a room's port differs, then orders the new window out,
uploads a preview, orders it in, and drops the old one. That is the flash
workaround, the X11 display-connection hazard, and per-room GPU object churn.

A resizable window (`setFrame`/drawable size on the MTKView, `drawableSize` on
resize) removes the whole path. Requires owning the window: either vendored
minifb or a small `winit` + Metal presenter. Trade: `winit` already builds on
Linux/Android in `monkeystory-mobile`, so it is a known dependency.

### A6. Smaller presentation costs (bundle with A5)

* Upload RGBA/565 instead of 32-bit: halves bandwidth at 640×480, but adds a
  conversion unless the canvas is already 565 — only worth it with a custom
  presenter.
* Set `presentsWithTransaction = NO` and `framebufferOnly = YES` on the layer;
  the view is draw-on-demand, so neither needs transaction synchronisation.
* Present directly from the mapped drawable texture rather than a staging buffer
  (minifb already copies into a texture; a custom presenter can skip the copy).

### A7. Mobile: render into the softbuffer's own memory
The mobile shell converts the canvas into the buffer it gets from
`softbuffer::Surface::buffer_mut()` before `present()` — a full-surface copy per
frame. `softbuffer` hands out `&mut [u32]`, so the scene could be composed into a
`Canvas`-shaped view over that memory (or a persistent `Vec<u32>` that is swapped
in) instead of composing into BGRA and converting.

This is the mobile half of A4, and it does not need a new presenter: it needs the
render target to be the surface format. The desktop and mobile shells would then
share one "canvas in surface format" type.

---

## B. Rasteriser cost (what gates a 60 Hz present)

The 30 Hz simulation is presented once per step; the frame must still finish
inside 16 ms when a room is busy (the cage has 615 instances and 189k potential
collision pairs before the grid cut).

| ID | Change | Effect | Effort | Risk |
|---|---|---|---|---|
| B1 | Row-copy fast path for opaque runs | large on tile-heavy rooms | M | low |
| B2 | Hoist bounds checks out of pixel loops | 10–30% of blit time | M | low |
| B3 | Sub-rect blit without materialising a texture | removes an alloc+copy per bar per frame | S | low |
| B4 | Word-wide canvas fill | room clear ~4× faster | S | low |
| B5 | Indexed texture tables | cheap lookup per draw | S | low |
| B6 | Trim per-op text allocations | small | S | low |
| B7 | Draw tile runs in one pass | fewer per-tile set-ups in tiled rooms | M | low |
| B8 | Glyph blits without per-pixel helper calls | text-heavy frames | S | low |

### B1. Copy opaque runs instead of blending pixel by pixel
`draw::blit` walks every destination pixel, calls `tex.pixel` (bounds + length
check) and `put_pixel` (branch on alpha, then `Canvas::set` with another bounds
check). Room tiles are background pixels and typically have no transparent
pixels inside the tile rectangle; a scan of the source row for an alpha-0/255
run and a `copy_from_slice` of the run, falling back to per-pixel blending only
for partial alpha, would cut the tile cost by roughly the per-pixel check count.

Parity: identical output, because an opaque source pixel is written, not blended
(`put_pixel` already takes that branch).

### B2. Hoist clipping and bounds
`clip::visible` already bounds the loops, so inside them every `(dx, dy)` is on
the canvas and every source index is wanted. Compute the destination row slice
once per row (`&mut dst.pixels[row_start..row_end]`), and index the texture with
a precomputed row offset, dropping two bounds checks per pixel.

### B3. `SpritePart` should not build a texture per draw
`FrameRenderer::op`'s `Op::SpritePart` allocates a `Vec<u8>` for a cropped copy
(`crop`) every time it runs. The HP/MP/EXP bars and the ghost sprites use it
every frame. `blit_part` already knows how to read a sub-rectangle out of the
source; `SpritePart` should call the same path with scale/tint instead of
`crop` + `blit_tinted`. Removes one allocation and one pixel copy per part draw.

### B4. Fill the canvas with words
`Canvas::fill_gm_colour` writes four bytes per pixel in a loop over
`chunks_exact_mut(4)`. Assembling the BGRA value as a `u32` and filling a
`Vec<u32>` view (or `chunks_exact_mut(4)` with a single 4-byte pattern copy) lets
the compiler emit a word-wide store; the clear is 307k pixels per frame.

### B5. Texture tables as vectors, not `BTreeMap`
`FrameRenderer::textures: BTreeMap<i32, Vec<Texture>>` and
`backgrounds: BTreeMap<u32, Texture>` are looked up once per draw op (hundreds
per frame). Sprite/background slots are dense small integers: `Vec<Option<..>>`
indexed by slot is a bounds-check and a pointer, not a tree walk. Same for
`World::sprites`.

### B6. Per-op text allocations
`renderer::op` allocates a `Vec<&str>` for the lines of every text op
(`text_lines`), and the aligned path measures then draws (two passes, correct but
two advances walks). Splitting lazily with an iterator, or caching the split for
a repeated string, removes an allocation per text op. Small; measure first.

### B7. Draw runs of identical tiles in one pass
A tiled background layer calls `blit` once per tile (`layers`' `rows × cols`
loop), and every room tile is its own `Op::Tile` draw. Each call re-does what is
identical across the run: the finite check, the scale/round, the clip rectangle,
the `GfxFlags` read and the per-pixel bounds checks. A tiled layer is one texture
at integer positions, so it can be drawn as a single loop over rows with one
column offset per tile, or as one destination-width strip per row when the tile
covers it completely.

Same for room tiles: group consecutive `Op::Tile` draws that share `bg` and `sy`
and blit them as one row run. A 60×30 tile room is 1,800 individual blits per
frame today; the pixel work is the same, the set-up is not.

### B8. Glyph blits go through `blend_pixel` per pixel
`crates/gmgfx/src/text.rs` — `draw_text_opt`.

For every glyph pixel the loop recomputes what is constant for the glyph:
`pen.round() as i64 + bearing + px`, `y.round() as i64 + py`, and the alpha
scale `colour[3] * coverage / 255`. It then calls `Canvas::blend_pixel`, which
re-checks `in_bounds` and the alpha branches, and reads the atlas through
`atlas.pixels.get(i).copied().unwrap_or(0)` — a bounds check that the preceding
`sx >= aw || sy >= ah` test has already made unnecessary. Text is on screen
every frame (HUD, menus, the message board) and a glyph is a few dozen pixels,
so this is a helper call and an integer divide per glyph pixel.

Fix: round the pen and `y` once per glyph, clamp the glyph rectangle to the
atlas once, then write rows: coverage 255 with an opaque colour is a four-byte
`copy_from_slice` (no multiply, no blend), and partial coverage scales the alpha
inline instead of going through the general helper.

Parity: the same bytes land on the canvas; only redundant checks and per-pixel
rounding disappear.

---

## C. Resident RAM

| ID | Change | Effect | Effort | Risk |
|---|---|---|---|---|
| C1 | Share sprite pixels between game and textures | −121.6 MB (measured) | S–M | low |
| C2 | Drop the retained raw stream | decompressed data section freed | S | low |
| C3 | Share one sound table | per-world audio copies gone | S | low |
| C4 | Share object definitions | no per-world event-tree clone | M | medium |
| C5 | Share sprite masks | no per-world mask clone | M | low |
| C6 | Share fonts | removes atlas clones per scene/host | S | low |
| C7 | Pack masks to one bit per pixel | up to 8× smaller mask storage | M | low |
| C8 | Share the per-world string tables | no name-map clones per room | S | low |

### C1. One copy of the sprite pixels
Measured: the texture map is 121.6 MB (3,274 sub-images) and `mkboot::textures`
builds it by cloning each frame's pixels out of `game.sprites`
(`texture_from_sprite`). The parsed game keeps its copy for the process lifetime,
so the whole sprite set exists twice.

Fix (preferred): make the pixel storage refcounted — `Bitmap.pixels` and
`Texture.pixels` as `Arc<[u8]>` (or a `Bytes`-like newtype) — so building the
texture map is a refcount bump. Alternative, smaller diff: drop the game's frame
pixels once the texture map is built, if nothing else reads them (check
`mkdata` probes and tests that inspect `game.sprites[..].frames[..].pixels`).

Expected RSS: 528 MB → ~407 MB on the shipped data, keeping the 30 Hz frame
path unchanged.

### C2. Do not keep the raw stream alive
`mkboot::load` returns `(Game, Stream)`; both shells bind `_stream` and hold it
for the whole run (`monkeystory/src/main.rs`, `monkeystory-mobile/src/lib.rs`).
`Stream` owns a copy of every record's payload bytes (`Record::stored`), while
`Game` owns decoded copies of what it needs, so the stream is dead weight after
load. Change `load` to return `Game` (or have the shells drop the stream
immediately) and keep a `load_with_stream` for tests and probes that inspect the
container. Size is unmeasured; it is the whole decompressed data section.

### C3. One sound table, shared
`world_with` clones the game's `Sound` records (each with its embedded audio
`Vec<u8>`) and `Table::from_sounds` copies those bytes again into the world. Every
room change rebuilds it while the previous world's table is alive, so the peak is
three copies. Build the `Arc<Table>` once on `Game` (lazily, like
`collision_table`) and `Arc::clone` it into each world.

### C4. Share the object definitions
`world_with` builds a fresh `ObjectDef` per object per world, and
`ObjectDef::from_record` clones the record's whole event tree
(`events: rec.events.clone()` — every action and its strings) plus the object
name. 957 objects × events per room change, and each live world holds a copy.

Put `Arc<[ObjectDef]>`/`Rc<[ObjectDef]>` on `Game`, built once. The one mutation
in `world_with` (`d.sprite = o.f04`) is a per-object field that can be set at
build time instead, so the shared table needs no copy-on-write.

### C5. Share the sprite masks
`SpriteInfo.masks` is a per-world clone of `MaskData`, including
`pixels: Vec<u8>` (one byte per mask pixel). Transparency makes one mask per
sub-image, so this can be several MB per world and it is rebuilt on every room
change. `MaskData.pixels: Arc<[u8]>` (or share the whole `SpriteInfo` behind an
`Arc`) removes the copies. Mask reads are already byte reads; the type change is
mechanical.

### C6. Share fonts
`mkboot::fonts` clones each font and its atlas into a map; the desktop shell
stores that in `Arc`, the mobile shell clones the map into each scene's renderer.
`Arc<Font>` in the map (and `Arc::clone` into the renderer) stops the per-scene
atlas copy. Small in absolute terms (tens of KB per font), but it is a clone of
image data per room change.

### C7. Bit-pack the masks
`MaskData` keeps one byte per pixel; collision only asks "is this pixel solid".
Packing to one bit per pixel is 8× smaller, and the precise mask test becomes a
shift-and-mask on the row word. Worth doing only after C5 shows the mask total:
measure the sum of `width*height` over all masks first.

### C8. Per-world string tables
`world_with` builds, for every room, its own `resources` map (every resource name
in the game), `sprite_names`, `sound_names` and `constants`. The strings are
identical in every world and are never mutated after boot. Share them behind an
`Arc` on the game (or one `Arc<ResourceNames>`), and a room change stops cloning
a few thousand strings. Small next to C1–C5, but it is the same fix applied to
the last per-world tables.

---

## D. Per-frame allocation churn

| ID | Change | Effect | Effort | Risk |
|---|---|---|---|---|
| D0 | Stop cloning actions on every dispatch | large on event-heavy rooms | M | low |
| D1 | Reuse collision-phase scratch | removes the biggest per-frame alloc set | M | low |
| D2 | Reuse `present()`'s six layer vectors | 6 allocations/frame gone | S | low |
| D3 | Precompute alarm object lists | 12 object-table sweeps/frame gone | S | low |
| D4 | Snapshot ids once per frame | per-family `to_vec()` clones gone | S | low |
| D5 | Reuse `Input` in both shells | per-frame input vectors gone | S | low |
| D6 | Scratch vector for `window_roots` | 2 allocations/frame gone | S | low |
| D7 | Reuse one interpreter/scope | per-action `Interp`+`Scope` gone | M | medium |
| D8 | Reuse box cache storage | Vec+HashMap per frame gone | S | low |
| D9 | Chunked present conversion | fewer bounds checks per frame | S | low |
| D10 | Intern variable names to ids | VM hot path stops string lookups | L | medium |
| D11 | Box lookups by index | removes a scan per distance call | S | low |
| D12 | Stop copying audio on play | no sample copy per sound call | S | low |
| D13 | Stop cloning the message style | no clone per message call | S | low |

### D0. Events clone their action tree on every dispatch
`events::action_lists` returns `Vec<Vec<Action>>`: for each matching event it
copies every action (and the action's strings) before dispatching. This runs per
instance per event per frame — the single largest avoidable copy in the runtime.

Return borrowed slices instead (`&[&[Action]]` from the object table) and give
the dispatcher the object table separately from the mutable world state, or
pre-collect each event's actions into an `Rc<[Action]>` once at load. Either way
dispatch stops copying the game's script data every time an instance runs an
event.

### D1. Collision phase scratch
`collision::phase` allocates each frame: the box vector (`(*world.boxes()).clone()`),
the grid `HashMap`, `local_slot`, `slot_of`, `dirty`, `pending`, `processed`, the
`pairs` output, and `cells_of` allocates a `Vec` **per box** (twice: once for the
build, once per refresh). Keep a `CollisionScratch` on `World` (or the
phase) and `clear()` rather than drop: `HashMap::clear` keeps capacity, so the
grid's buckets survive across frames. Replace `cells_of` with inline cell loops or
a fixed-size stack array (`ArrayVec`-style) since a 128px-celled box touches a
handful of cells.

### D2. `present()` layer vectors
The world/screen/strip/menu/keys/cursor vectors are rebuilt per frame. They are
`DrawList` layers by nature: move them into `DrawList` (or a `Layers` struct on
`World`), `clear()` each frame, and the partition loop moves ops into them with
their capacity already warm.

### D3. Alarm phase should not rescan the object table
`alarms::phase` runs 12 times per frame; each pass builds the registered-object
list by scanning every object and walking its parent chain
(`has_alarm_event`), then `ids_of_object(object).to_vec()` per object. Precompute
`alarm_objects[12]` when the world is built (objects never change during a room),
and iterate the borrowed id slice with a copy only when an alarm mutated the list.

### D4. One id snapshot per frame
`frame()` collects `Vec<i32>` of live ids twice (motion, animation), and each step
family / event pass calls `ids.to_vec()` before dispatch. Take one snapshot per
phase and reuse it; for dispatches that destroy instances, the existing
`get`/`alive` checks already make stale ids harmless. The room-start path
collects the same list per event family (`mkboot::start_with`, `game_start`,
`end_room`) — once per room, not per frame, so it ranks below the frame loop.

### D5. Reuse `Input`
Both shells build a fresh `Input` per frame (`Input::empty()` plus pushes in
`main.rs`; `std::mem::take` of eight vectors in the mobile tick, which leaves the
shells allocating anew). Keep one `Input` and `clear()` its vectors — capacity is
the point.

### D6. `window_roots` scratch
Called once either side of End Step, allocating a `Vec<(u32, i32, f64, f64)>`
each time. Accept a `&mut Vec` and clear it, or return an iterator.

### D7. One interpreter, reused
Every code action allocates an `Interp` (a `Scope` with a `BTreeMap` for globals
and one per open block) and drops it. Blocks push a fresh `BTreeMap` each time
`exec_block` runs. Keep an interpreter in `World` (or a pool) whose block frames
are cleared and reused, and consider a small `Vec<(String, Value)>` frame with
linear lookup for blocks — they hold a handful of locals, where a `BTreeMap`
costs a node allocation per `var`.

### D8. Box cache storage
`World::boxes()` allocates a `Vec` and rebuilds `box_by_id: HashMap<i32, Box2>`
every frame, and `invalidate_box_cache` drops both, losing capacity. Hold the
`Vec` and `HashMap` (clear instead of take), and replace `box_by_id` with a
`Vec<Option<Box2>>` indexed by instance slot — `id_index` already maps id to
slot, so the hash is redundant.

### D9. The present conversion is indexed per byte
`main.rs` converts the canvas to the window buffer with `px[i * 4]`, `px[i * 4 + 1]`,
`px[i * 4 + 2]` inside `for i in 0..buffer.len()` — three bounds-checked loads and
three shifts per pixel. `present_buffer` already does it better (`zip` over
`chunks_exact(4)`), and the mobile shell uses the same indexed form. Use one
`chunks_exact(4)` walk in both, and let the loop write into a buffer whose length
is known to be `pixels.len() / 4` (or `zip`, which elides the bound entirely).

### D10. Intern variable names at parse time
`crates/gmvm/src/ast.rs` (`Expr::Var { name: String }`, `Call { name }`),
`crates/gmvm/src/scope.rs` (maps keyed by `String`),
`crates/gmvm/src/host.rs` (`instance_get(&str)`).

Every variable access carries its name as a `String` and resolves it by string
comparison: `Scope` looks it up in a `BTreeMap` (log n string compares) and,
when it is an instance variable, hands the `&str` to the host, which keys its own
map by name. The runner compiles each name to a numeric id once (< 10000 builtin,
≥ 10000 user, ≥ 100000 global — the layout `scope.rs` already documents).

Intern once per program: map each name to a `u32` at parse time, keep a
`Vec<String>` for diagnostics and save files, and make `Scope`/`Host` take the
id. Expected: the VM's hottest path stops hashing and comparing strings, and the
AST stops holding a `String` per variable mention (the parse cache is a few
hundred KB for this game). Effort L, risk medium: save files and
`show_debug_message` need the names back, so the table must be process-wide and
stable.

### D11. Box lookups by index, not linear search
`builtins.rs`'s distance/nearest family calls `world.boxes()` and then
`boxes.iter().find(|(i, _)| *i == id)` to locate the caller's own box — a linear
scan of every live instance per call, on top of the cached boxes. The `id_index`
(id → slot) described in §3.9 of `docs/performance.md` already answers this;
D8's `Vec<Option<Box2>>` indexed by slot makes it a single load.

### D12. Sound playback copies the sample every time
`crates/gmrt/src/builtins.rs` — `start_sound`.

```rust
let Some(entry) = world.sounds.get(name).cloned() else { return false };
// ... and, on the music path:
let sounds = world.sounds.clone();
```

`gmsnd::table::Entry` owns the sound's bytes (`bytes: Vec<u8>`), so `.cloned()`
duplicates the whole effect sample on every `sound_play` — a machine-gun hit
copies its WAV per shot — and the music branch clones the **entire table**, every
song and effect, to work around borrowing `world` twice.

Fix: borrow the entry (`&Entry`) and split the world borrow so `audio`, `music`
and `audio_dir` remain usable while `sounds` is borrowed, or share the table
(C3) and `Arc::clone` it. Then a play copies nothing. This is per sound call, not
per frame, but the game plays a lot of shots.

### D13. Message builtins clone the style
Every `show_message*` / `get_string` / `get_integer` arm calls
`world.messages.set_style(&world.message_style.clone())`. `Style` carries the
font name/size/colour tuples (with `String`s), and the clone exists only because
`messages` and `message_style` are both fields of `World`. A split borrow — or a
`set_style` that takes the fields separately — removes it. Small, but it is on
the path of every message the game shows, including the death panel.

---

## E. Room-change work

| ID | Change | Effect | Effort | Risk |
|---|---|---|---|---|
| E1 | Compile scripts once per game | removes N-script parse per room | S | low |
| E2 | Reuse the canvas instead of reallocating | one 1.17 MB buffer per room change | S | low |
| E3 | Share the `Room` record | tiny, bundles with C4 | S | low |
| E4 | Decode records without intermediate copies | lower load peak | M | low |
| E5 | One title boot for the sweep | ~60 double title boots gone | S | low |

### E1. Scripts are compiled per world
`world_with` parses every script into the new `World` on each room entry. The
parsed programs are identical every time: build
`Arc<HashMap<String, Rc<Vec<Stmt>>>>` once on `Game` and share it. `World` already
stores `Rc<HashMap<..>>` for the registry, so the type lines up.

### E2. Reuse the render canvas
A room change builds a new `FrameRenderer` with a new `Canvas` (a zeroed 1.17 MB
`Vec`). If the surface size is unchanged (most doors), resize in place and keep
the allocation; if it changed, `resize` the existing `Vec`.

### E3. Share the room record
`Scene::layers` clones the room's `Vec<BackgroundLayer>` and the shells clone
`room.backgrounds`. Small, but `Arc<Room>` on `Game` removes the clone and gives
C4 a place to hang object/room data.

### E4. Load: fewer copies per record
`Record::payload` inflates a zlib record (or clones a stored one), and
`Record::decode` then copies the remainder into `Decoded::payload`
(`rest.to_vec()`), after which `gmdata`'s readers copy again into the parsed
structure (sprite pixels, sound audio, font atlas). At peak the same bytes exist
as: file buffer, unshuffled payload, record `stored`, inflated record, decoded
payload, parsed field. Decoding from a borrowed window of the unshuffled payload
(returning slices instead of `Vec`s) would remove three of those layers. Load
time only; measure the peak before doing it.

### E5. Boot-only: `booted_world` builds the title world twice
`mkboot::booted_world` builds the title world, runs Game Start on it, then builds
the target world and copies the globals across. In `--sweep` that happens per
room, so every room pays two title boots. `game_globals` already returns the
globals from one title boot; cache them for the sweep (and the probe binaries)
instead of rebuilding. Boot/sweep cost only, not the shipped frame path.

---

## F. How to measure each item

* **Frame time and phases:** `crates/gmrt/examples/bench_frames.rs` already
  drives N frames headlessly; time it before/after a B or D change.
* **RSS:** run headless and sample `VmRSS` (recipe in `docs/performance.md`);
  for room-change peaks, sample while scripting a door.
* **Upload volume:** count bytes handed to `update_with_buffer` per second. That
  number is the whole of "GPU usage" in this port; A1 makes it zero, A2 makes it
  proportional to damage, A3 makes it zero on static frames.
* **Allocation churn:** `valgrind --tool=massif` or a jemalloc/mimalloc profiling
  build if the container supports it; otherwise count with a temporary
  `GlobalAlloc` wrapper in a scratch binary, not in the shipping crates.
* **Parity gate:** every A/B change must keep the frame fingerprints and
  `tests/gpu_parity.rs` green; for A1, the parity test is the acceptance
  criterion, not an afterthought.

---

## G. Considered, not recommended

Recorded so they are not proposed again without new information:

* **Interpolate rendering to 60 Hz.** The simulation is 30 Hz and interpolation
  would break the strict parity this port is built around.
* **Thread the rasteriser.** Draws are ordered by depth and the canvas is shared;
  tiles could be split into bands, but at 640×480 the win is small next to A1 and
  nondeterminism in tests costs more than it buys.
* **A 16-bit surface.** Needs the custom presenter (A5) plus a conversion, to save
  bandwidth this resolution does not spend. Revisit only if the app goes
  full-screen at high DPI without A1.
* **Delete the game's sprite pixels instead of sharing them.** C1 with `Arc`
  keeps both views of the data valid; deleting them would break the `mkdata`
  probes and the decode-parity tests that read `game.sprites`.
* **Cap voices per sound name.** GameMaker overlays a repeated sound; a cap would
  change what the player hears, which is a gameplay change, not an optimisation.
* **Compress resident textures (PNG/BC/whatever).** Decoding per draw or per
  upload would cost more than the RAM saves at this data size; `Arc` sharing
  (C1) is the same win without decompression.
* **Cache whole frames.** Memory for pixels already on screen, superseded by A2
  (upload only what changed).

One related observation that is *outside* these two axes and therefore not an
item above: the mobile tick sets `ControlFlow::Poll` and returns early when the
next frame is not due, so it burns CPU between frames. That is a power/battery
issue, not GPU work or RAM, and fixing it (a timer-driven wakeup) belongs in its
own change.
