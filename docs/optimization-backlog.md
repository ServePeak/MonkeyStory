# Optimisation backlog: GPU work and RAM

Changes that are **not** in the code yet, with the evidence for each and the
effect to expect. For what is already done, see `docs/performance.md`. This file
records proposals only: it changes no code.

IDs are stable so this file can be referenced from commits. `Effect` is the
expected outcome, `Effort` is S (< half a day), M (a day), L (multi-day), and
`Risk` is about parity, not implementation difficulty — every drawing change here
must still pass the frame fingerprints and `gpu_parity`.

## Implemented in the first pass

The items below are now in the code, so they are no longer proposals. Their
sections stay for the evidence and the parity notes; the remaining sections are
still open work.

* **B1, B2, B3, B4, B8** — opaque-run/row copies in `blit` and `blit_part`,
  sub-rect draws without a cropped texture (`blit_part_ext`), word-wide
  `fill_gm_colour`, and a glyph loop that rounds the pen once per glyph.
* **C1** — `Bitmap.pixels` and `Texture.pixels` are `Arc<[u8]>`; building the
  texture map is a refcount bump. A synthetic harness measured 13.1 MB of
  sprite pixels materialised with **0.03 MB** allocated (texture headers only).
* **C8** — the resource map, sprite/sound slot→name maps and resolved
  constants are `Shared<..>` handles on `Game`; a room build drops from
  **243,463 B / 262.881 µs to 0 B / 0.056 µs** (a world-local insert still
  copies on write).
* **E3** — `mkboot::Game.rooms` is `Vec<Option<Arc<Room>>>`, the mobile scene
  holds the `Arc` and draws the room's layers from it, and the desktop frame
  loop borrows them: a room change no longer copies the record at all.
  A cage-shaped room (1,800 tiles, 615 instances, two layers, eight views)
  went from **89,944 B / 15.1–16.9 µs** per copy to **0 B / 18–24 ns**; the
  desktop's per-frame 84 B layer clone is gone too.
* **E4** — `gmdata::stream::walk` hands every record to a callback as bytes
  borrowed from the payload, and `mkboot::load_game` decodes it there instead
  of first copying every record into a `Stream`: the load peak over a
  117,968,538 B payload fell from **118,202,920 B to 197,008 B** (99.8%).
  `parse` is the same walk plus collection, and `gmdata/tests/stream_walk.rs`
  pins them to identical records, offsets and header.
* **C4** — `ObjectDef::events` is `SharedEvents` (`Arc<Vec<Event>>` with
  copy-on-write `DerefMut`), cached once by `Game::object_events`; a room build
  drops from **14,147,982 B / 20.75 ms to 57,838 B / 0.094 ms**.
* **B6** — `text_lines` is lazy and `text_line_count` does the alignment scan
  arithmetically, so a text op allocates **64 → 0 B** (4,871 → 4,744 ns/op);
  the text builtins then hand their already-owned string to
  `runner_text_owned`, which converts it in place instead of allocating a
  second copy: `"Score: 1240 GP"` went from **127–141 ns / 28 B to 39–61 ns /
  14 B** per call, with the escaped-`#` form unchanged in bytes.
* **E2** — a room change hands the outgoing canvas to
  `FrameRenderer::capture_into`, which resizes it in place instead of building a
  new renderer and another zeroed surface: **1,228,880 → 0 B** allocated per
  640×480 change, ~73 ms → 0.05 ms in the harness. Both shells do this now; the
  mobile one restores a correctly sized canvas if the handover fails, and its
  path is unmeasured here (no window/device).
* **D15** — the message host keeps one `Canvas` and draws the panel texture,
  border, text and buttons straight into it, copying only the box rectangle into
  the window buffer; wrapping measures with `text::text_width` and font selection
  compares borrowed names. A 356×217 box over a 640×480 frame fell from
  **1,847,221 B / 2,232.5 µs to 405 B / 564.2 µs** per draw, pixels identical.
* **B5** — `FrameRenderer.textures`/`backgrounds` and the message host's
  backgrounds are `SpriteTable`/`BackgroundTable`, slot-indexed vectors instead of
  `BTreeMap`s: **127.4 → 1.8 ns** per lookup over 3,274 sprite and 300 background
  slots (a random-access microbenchmark, so an upper bound on a frame's saving),
  every slot answering identically.
* **B7** — a tiled background layer is drawn by `blit_tiled`, one clipped pass
  whose source column and row wrap inside the tile, instead of one `blit` per
  tile: a 21×16 layer of 32×32 tiles (336 draws) went from **975–1,295 µs to
  553–688 µs** per frame (40–47% faster) with byte-identical output, pinned by
  `gmgfx/tests/tiled.rs`. A non-unit view scale keeps the per-tile calls.
* **B9** — scaled draws resolve the x texel mapping once per destination
  column into a reused table instead of dividing per pixel: 2× went from
  10.04 to 6.99 ns/px (30.4% faster), 1.37× 20.7%, 3×1.5 16.2%, with
  byte-identical output. The same table serves `blit_part_ext`'s scaled and
  tinted paths.
* **C7** — masks are `MaskPixels`, one bit per pixel and shared between the
  sprite record and every world: 300 masks of 64×64 fell from 1,228,800 B to
  153,600 B (87.5% fewer bytes). A random pixel probe costs 3.71 ns against
  the old byte array's 3.44 ns (7.7% slower); the bit test reads eight times
  fewer cache lines.
* **C2** — the desktop and mobile shells drop the parsed `Stream` after load.
* **C5** — `gmdata::sprite::Mask.pixels` and `MaskData.pixels` are
  `Arc<[u8]>`, so a room change shares masks instead of copying them: a
  300-mask, 64×64 sprite clone went from 2,820.9 µs and 1,250,400 B to
  9.429 µs and 19,200 B (99.7% / 98.5%).
* **D2, D3, D4, D5, D9, D12, D13, D16, D18, D20, D21, D24, D25, D28** — reused
  present layers; one reused `Input` in the desktop loop; a borrowed font for
  the mobile overlay; precomputed alarm object lists; single-pass pre-step, motion and
  `face_sprites` plus a slot-indexed animation advance; chunked present
  conversion; borrowed sound entries (and, since D12, a decoder over the
  table's own bytes); borrowed message style; direct index lookups in the
  frame passes; tombstoned `purge_dead`; a parsed-expression cache; `Rc<str>`
  string literals; in-place `object_grouped`; and allocation-free single-target
  conditions.

* **D12** — `gmsnd::table::Entry.bytes` is an `Arc<[u8]>` and the rodio backend
  decodes a `Cursor<Arc<[u8]>>`, so starting an effect copies nothing: the
  game's 5,818 B Jump went **129 → 16 ns** and **5,818 → 0 B** per play, and a
  1,284,306 B BGM **82.2 µs → 16 ns**.
* **D19** — the Android backend keeps decoded, resampled effects in a
  `DecodeCache` (`audio_decode.rs`, host-tested) and its single music channel's
  samples in one slot, with voices sharing the buffer: a repeated effect play
  went from **817.8 µs / 749,810 B** to **32.8 ns / 0 B**, and a 60 s track is
  decoded once (58.6 ms, 10.58 MB resident per minute). The AAudio wiring is
  `cfg(android)` and has no device in this container.
* **C10 (dropped after measurement)** — with C1 sharing the pixels, building
  every sprite texture costs headers only: 3,274 slots × 4 frames is
  **412,608 B / 924.6 µs**, against **7,296 B / 28.2 µs** for the 60 slots a
  room reaches, so a lazy table would save ~405 KB and ~0.9 ms of boot. The
  121.6 MB the item targeted was C1's; this remainder does not pay for interior
  mutability in the draw path.
* **D0** — one resolved action list per `(object, group, kind)`, shared by
  `Rc` instead of deep-cloned for every dispatched instance: 10.279 µs and
  6,428 B per dispatch became 0.058 µs and 11 B (99.4% / 99.8%).
* **D23 (partial)** — `Instance.vars` is a name-sorted `Vars` vector instead
  of a `BTreeMap`: on 5,000 instances × 12 variables the build is 90.8% of the
  map's time, a clone drops from 7,011 µs / 7,775,000 B to 4,009 µs /
  2,855,000 B (57.2% / 63.3%). A bare-name access no longer builds the
  `name[index]` key either: `instance_get` looks the name up borrowed and
  `Vars::set` overwrites in place, so a read fell from 99.6 ns / 4 B to
  55.8 ns / 0 B and a write from 105.6 ns / 4 B to 58.5 ns / 0 B.
  Iteration order is unchanged (sorted by name). Interned numeric ids and dense
  per-object slots remain open.
* **D7** — scope blocks and the `argument0..16` frame are
  `Vec<(Rc<str>, Value)>` instead of one `BTreeMap` per frame: a script call
  with five argument/local reads went from 1.558 µs and 1,349 B to 0.660 µs
  and 789 B (57.6% / 41.5%).
* **D17** — ancestor object buckets (`tree_ids`/`tree_slots`) replace the
  scan-and-parent-walk in `of_object`: a parent-of-all lookup went from
  3.593 µs and 4,096 B to 0.121 µs and 2,400 B (96.6% / 41.4%), and a direct
  object lookup to 0.032 µs and 300 B (99.1% / 92.7%). A `dead_records` flag
  lets the no-death frame clone the bucket instead of filtering it.
* **D1, D27** — collision-phase scratch (box copy, cell grid, local-slot maps,
  pending sets, one `moved` buffer) and Draw-plan scratch (five range vectors,
  `ui_roots`, sort buffer), plus one reused id buffer for every object-grouped
  dispatch phase and a ping-pong of the present layer buffers. Allocation per
  frame fell from 361,216 B to **76,822 B**; replacing the stable draw-plan
  sort (a 28,800 B merge buffer every frame), reusing the animation-advance
  vector and the alarm id buffer took it to **23,454 B** (93.5% in total).
  Frame time is 0.89–0.92 ms in the synthetic 600-instance harness.
* **C3, C6, D6, D8, D14, D22, D26, E1, E6** — an `Arc` sound table and font
  atlases shared by every world; reused `window_roots` buffers; box-cache
  capacity reuse; sorted-edge merging instead of `BTreeSet` copies for input
  (27.6 µs/340 B → 11.0 µs/76 B for four keys in debug); interned `argumentN`
  call keys; boundary-event scratch (361,216 → 357,120 B/frame); and scripts
  plus facing pairs cached on `Game`.

Per-item status and the numbers this container can produce are in
`docs/optimization-results.md`. Not measurable in this container: shipped-data
RSS (no `MonkeyStoryv400.exe`) and GPU upload/blit time (no Metal device).

## Order of work

1. **C1, C2, C3, C9** — safe, measurable memory cuts (~120 MB plus the raw
   stream, per-world audio and the mobile music buffer).
2. **C10** — stop materialising textures no room can reach; cheapest after C1
   because a cache miss becomes a refcount bump instead of a copy.
3. **D12, D14, D15, D16, D17, D18, D19, D1, D2, D3, D4** — copy/allocate/scan
   churn; lowest risk to visuals.
4. **B1, B3, B8** — rasteriser fast paths; parity is already pinned by tests.
5. **A3** — skip presenting an unchanged frame.
6. **A1, A2, A5** — the presenter project (own Metal surface or a vendored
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

Measured (`bench_rows`, the shipped Monkey Cage, 300 frames): that assumption
is wrong for this game. **267.9 of 550 rows (48.7%)** differ from the previous
frame — the room scrolls, the tiles repaint, and the HUD band moves — so the
surface traffic a damage list would skip is **1,408,000 → 685,747 B** per
present, and the CPU half of the idea is a loss: scanning rows (`memcmp` per
row) plus converting only the dirty ones costs **529.2 µs against 475.1 µs** for
converting everything, **+11.4%**. A2 therefore only pays if the upload itself
can be skipped (which needs the presenter from A5), and then only for the
host-side bytes.

### A3. Do not present a frame identical to the one on screen
Evidence: the main loop presents every simulation step unconditionally
(`main.rs`, end of the loop), and `metal_view_draw` draws once per present.

A cheap fingerprint already exists (`Canvas::fingerprint`); it hashed bytes at
561 MB/s (2.19 ms per 640×480 canvas) and now hashes 64-bit words at
3,889 MB/s (316 µs), with the tail still hashed byte-wise so a change in the
last pixels is detected.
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
buffers exist, and 307k pixels are converted per frame. `present_buffer` also
returns a fresh `Vec<u32>` on every call (`main.rs`), so a present is a
full-surface allocation as well as a conversion.

Options, cheapest first:
1. Keep `Shared::buffer` but convert only rows A2 reports as damaged.
2. Make the render target itself `Vec<u32>` so the blitter writes the surface
   format directly; `Canvas::pixels` becomes a byte view for PPM/PNG and the
   tests. Removes the conversion entirely and one 1.17 MB buffer.
3. If A1 lands, the question disappears.

Measured on this container: option 1 **does not pay** — 48.7% of a real frame's
rows change, so the row scan plus the partial conversion is **+11.4%** CPU
(`bench_rows`); and the conversion loop itself is already at memory bandwidth,
so it cannot be tuned either — a word-wise form (mask the canvas word
`b|g<<8|r<<16|a<<24` to its low three bytes) measured **254.4 µs against
231.0 µs** for the byte-wise loop in the same run (`bench_present`). Only option
2 (a 0RGB-native render target, which is what A7 needs on mobile) removes the
pass, and it remains open: it changes every canvas write and needs fingerprint
parity to prove nothing moved.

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
| B9 | Scaled blits recompute the sample coordinate per pixel | small: only non-unit-scale draws | S | low |

### B1. Copy opaque runs instead of blending pixel by pixel
`draw::blit` walks every destination pixel, calls `tex.pixel` (bounds + length
check) and `put_pixel` (branch on alpha, then `Canvas::set` with another bounds
check). Room tiles are background pixels and typically have no transparent
pixels inside the tile rectangle; a scan of the source row for an alpha-0/255
run and a `copy_from_slice` of the run, falling back to per-pixel blending only
for partial alpha, would cut the tile cost by roughly the per-pixel check count.

Parity: identical output, because an opaque source pixel under `Blend::Normal`
is written, not blended (`put_pixel` already takes that branch). The run copy
must stay off `Blend::Add`, which saturates against the destination whatever the
source alpha is.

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

The op itself also owns a `String`: `draw_text`/`action_draw_text` pass the GML
string through `runner_text`, which allocates a copy so it can turn an unescaped
`#` into a newline, and `action_draw_variable` builds its text with `to_string`
or `format_gm_number`. Returning a `Cow<str>` from `runner_text` (the common case
has no `#` and no `\#`, so it can borrow) and letting the op hold an `Rc<str>` or
an interned id removes that allocation and the copy the `Vec<&str>` then reads.
Small next to B8, but it is one allocation per on-screen text line per frame.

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

### B9. The scaled blit divides per pixel
`crates/gmgfx/src/draw.rs` — the non-nearest branch of `blit`:

```rust
let u = ((dx - x0) as f64 + 0.5) / w as f64 * tex.width as f64 - 0.5;
let v = ((dy - y0) as f64 + 0.5) / h as f64 * tex.height as f64 - 0.5;
let x0t = (u.floor() as i64).clamp(0, tex.width as i64 - 1) as u32;
```

Both coordinates are affine in the loop counters: a step in `dx` adds
`tex.width / w`, a step in `dy` adds `tex.height / h`. So each pixel currently
pays an int-to-float convert, a divide, a multiply, a subtract and a `floor` for
a value that is the previous one plus a constant — and `v` is constant across the
whole inner loop, recomputed for every `dx`.

Fix: hoist `v` to the row, keep the two steps as `du`/`dv` computed once per
call, and add instead of dividing. The `clamp` can go the same way: inside
`dx_start..dx_end` the source column only leaves `0..tex.width - 1` at the
clipped ends, which can be handled once by widening the sampled span, not per
pixel.

Parity: this is the one spot in the blitter where the arithmetic cannot be
reassociated for free — the incremental form is not bit-identical to the
per-pixel formula in the last ulp. At the scales the game draws (a fraction of a
unit to a few units per pixel) the drift is orders of magnitude below half a
texel, so the sampled index is unchanged, but prove it: a test that walks every
sprite and subimage at the scale/alpha combinations the game actually uses
(`draw_sprite_stretched`, the HP/MP/EXP bars, `image_xscale`/`image_yscale`) and
compares the incremental index against the current formula. Keep the exact
formula for any draw that disagrees.

Effect is small and should be measured first: room tiles, background layers and
almost every instance draw are at `xscale == 1.0 && yscale == 1.0` and take the
nearest branch. Only the stretched and scaled draws reach this code.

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
| C9 | Mobile: stream music instead of decoding it whole | ~10 MB per minute of BGM freed | M | low |
| C10 | Build sprite/background textures on first use | most of the 121.6 MB never materialised | M | medium |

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

### C9. Mobile: a music track is decoded whole and kept in RAM
`crates/monkeystory-mobile/src/aaudio.rs` — `play_music`:

```rust
let Ok(bytes) = std::fs::read(path) else { return false };
let Some(decoded) = decode(&bytes) else { return false };
let pcm = resample(&decoded.pcm, decoded.sample_rate, STREAM_RATE);
```

The file is read back into memory even though those exact bytes are already in
the sound table (the player wrote the file from `Entry.bytes`), then decoded to
mono `f32` and resampled again. The stream is opened once at 44.1 kHz for every
voice, so a 22.05 kHz track becomes 44.1 kHz mono `f32`: 44100 × 4 bytes × 60 s,
about **10.6 MB per minute of music**, held for as long as the track plays — and
the BGM loops for the whole session. A two-minute track is ~21 MB, on top of the
transient file buffer and the resample output.

The desktop backend does not have this problem: rodio decodes incrementally on
its own thread, so only the decoder's window is resident. The mobile shell
should do the same — a decoder thread reading from the table's bytes and filling
a ring buffer the AAudio callback drains — or, as the smaller step, decode once
at the stream rate and share that one buffer (D19's cache) instead of rebuilding
it per play.

Effect: one buffer of a few hundred KB instead of the whole track, per track.
Risk: low for parity, since the samples reaching the callback are the same ones
the current code produces; the care point is the loop point of a looping track
(the current code loops on the full `Vec`, a ring buffer loops on its window).

### C10. Materialise textures on first use, not all of them at boot
`mkboot::textures` walks every sprite slot and clones every sub-image into a
`Texture` (`texture_from_sprite`); `mkboot::backgrounds` does the same for every
background bitmap. Both shells call them once at start and keep the maps for the
run (`monkeystory/src/main.rs` line 833, `monkeystory-mobile/src/lib.rs` line
502). C1 measured the sprite side at 121.6 MB across 3,274 sub-images.

A room reaches a few dozen of those slots — the ones its instances and object
definitions name, plus whatever its GML assigns — and one or two backgrounds for
its tiles and layers, so most of that set is materialised and never sampled. The
lookup already tolerates absence (a slot with no texture draws nothing), so the
work is to make absence temporary.

Fix: keep the maps slot-keyed but fill them on demand — `BTreeMap<i32,
Arc<Vec<Texture>>>` whose miss path builds that slot's frames and inserts them,
with the same shape for backgrounds. That needs interior mutability somewhere the
renderer can reach (`Mutex`/`OnceCell` per entry, or a shim that hands out a
rebuilt `Arc` on insert). C1 is the enabler: once frame pixels are refcounted, a
miss costs one allocation and no pixel copy, so the first room that draws an
unseen sprite pays for it and nothing else does.

Parity: the pixels built on a miss are the ones boot would have built, so a draw
is byte-identical; the only rule is that a lookup may fill a slot, never change
what a filled slot answers.

Effect: resident textures shrink towards what the visited rooms use, instead of
the whole 121.6 MB sprite set. The background half is unmeasured in this tree (no
shipped executable here) — sum `width*height*4` over `game.backgrounds` to size
it. Effort M. Risk: low for the rendering path, medium for the plumbing, since
the renderer currently borrows an immutable `Arc` table.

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
| D14 | Move the input tables instead of copying them | ~20 small allocations/frame gone | S | low |
| D15 | Reuse the message host's surfaces | ~1.4 MB transient per box draw, and per keystroke, gone | S | low |
| D16 | Stop scanning the instance vector per id | a few hundred thousand comparisons/frame gone | S | low |
| D17 | Precompute each object's descendant ids | a full instance sweep per applies-to action gone | M | low |
| D18 | Remove dead ids instead of rebuilding the index | a ~600-entry rebuild on any frame with a death | S | low |
| D19 | Cache decoded samples on the mobile audio backend | a decode+resample per sound play gone | S | low |
| D20 | Cache compiled parameter expressions | a parse per action parameter per dispatch gone | S | low |
| D21 | String literals allocate on every evaluation | one `Rc<str>` copy per literal per run | S | low |
| D22 | Script calls build seventeen formatted keys | a `BTreeMap` and 17 heap strings per call | S | low |
| D23 | Per-instance variables as id-keyed slots | a duplicated key `String` and tree node per variable per instance | M | low |
| D24 | Mobile overlay borrows the font instead of cloning it | 8 allocations and an atlas copy every frame | S | low |
| D25 | `object_grouped` sorts into two fresh buffers per dispatch | a sort and three allocations per event dispatch | S | low |
| D26 | Boundary events rebuild a filtered id list per view per frame | two live scans and two allocations per visible view | S | low |
| D27 | Draw-plan scratch: ranges, `ui_roots` and the sort buffer | five range vectors, a HashMap and a sort buffer per frame | M | low |
| D28 | Conditions heap-allocate their target list | one allocation per condition per instance per frame | S | low |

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
`alarms::phase` makes one pass per alarm slot — twelve per frame; each pass
builds the registered-object list by scanning every object and walking its parent
chain (`has_alarm_event`), then `ids_of_object(object).to_vec()` per object. Precompute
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

Borrowing alone does not remove every copy on the desktop backend: `play_effect`
and `play_music` both hand rodio a `Cursor`, and `Cursor::new(bytes.to_vec())`
owns its bytes because the decoder outlives the call. If `Entry.bytes` becomes
`Arc<[u8]>` (C3), `Cursor<Arc<[u8]>>` is an owning, `Send` source with no copy —
so the sample is read from the table rather than duplicated into the decoder.

### D13. Message builtins clone the style
Every `show_message*` / `get_string` / `get_integer` arm calls
`world.messages.set_style(&world.message_style.clone())`. `Style` carries the
font name/size/colour tuples (with `String`s), and the clone exists only because
`messages` and `message_style` are both fields of `World`. A split borrow — or a
`set_style` that takes the fields separately — removes it. Small, but it is on
the path of every message the game shows, including the death panel.

### D14. `frame()` copies the input tables in and out
`crates/gmrt/src/frame.rs` hands the shell's `Input` over with
`world.set_input(input.clone())`, then clones four tables again for the event
passes (`held`, `pressed_keys`, `released_keys`, `mouse`), clones
`mouse_pressed` and `mouse_released` a few lines later, and clones `mouse_over`
twice around `instances_at` (`previous`, then `now`).

`World::set_input` (`world.rs`) compounds it: it builds eight `BTreeSet`s
(`previous`, `now`, `released`, `pressed`, `previous_mouse`, `now_mouse`,
`mouse_pressed`, `mouse_released`), turns four of them into sorted `Vec`s, and
clones `released` once more for `self.released`. Every one of these holds a
handful of key codes and mouse buttons; the allocations exist only because
`frame()` cannot borrow the world's input table and mutate the world at the same
time.

Fix: derive the four edge lists in place from two already-sorted slices (a merge,
not a set), and drop the extra `released` clone. In `frame()`, move the `Input`
into the world — `set_input(input)` — and read the tables back through one
borrow, or take the four lists with `std::mem::take` and restore them after the
passes. Make `mouse_over` a reused set: `clear()` then `extend` from `hits`.

Parity: the same sorted key and button tables result, so `keyboard_check_*`,
`mouse_lastbutton` and the enter/leave edges are unchanged.

### D15. The message host rebuilds three surfaces per box
`crates/monkeystory/src/messages.rs` — `draw_box`.

* `panel: Vec<u32>` (`box_w * box_h`) is filled with the flat colour, then
  overwritten from the game's `message_background` texture pixel by pixel through
  `Texture::pixel` (which bounds-checks twice per pixel, although the loop already
  clamps).
* A `Canvas::new(box_w, box_h)` is allocated and the panel is converted into it
  byte by byte, so the text can be drawn through `gmgfx`.
* The result is converted back into `panel`, and then a second
  `Canvas::new(w, h)` is allocated for the **whole window** (1.17 MB at 640×480):
  the entire frame buffer is copied in, the buttons are drawn, and the entire
  buffer is copied back out.
* `wrap_text` allocates a `Canvas::new(1, 1)` and formats a candidate `String`
  for every word, measuring each candidate by walking its glyphs.

This runs when a box opens and again on every keystroke while a prompt is being
typed (the `if edited` branch of the modal loop), so a `get_string` prompt pays
roughly 1.4 MB of transient allocation and two full-surface conversions per
character.

Fix: keep one `Canvas` sized to the box on the `WindowHost`, `resize` it when the
box changes, clear it in place, blend the background texture straight into it
instead of into an intermediate `panel`, and draw the buttons into the same
canvas. Copy only the box rectangle into the window buffer. Measure wrapping by
accumulating glyph advances (the walk `draw_text` already does) instead of
drawing each candidate into a 1×1 canvas, and compare font names as `&str` in
`select_font`/`font_name` rather than cloning each candidate.

Parity: the bytes written to the window buffer are identical; only the
intermediate surfaces and the candidate measuring disappear.

### D16. The frame finds every instance by scanning the whole vector
`crates/gmrt/src/frame.rs` — the pre-step, the motion pass and the animation pass
each run the same shape:

```rust
let ids: Vec<i32> = world.live().map(|i| i.id).collect();
for id in ids {
    if let Some(inst) = world.instances.iter_mut().find(|i| i.id == id) { ... }
}
```

`face_sprites` does it too, with `iter().find` and then a second
`iter_mut().find` when it flips a sprite, and `events::dispatch_inner`'s
`allow_dead` branch scans the vector when `get_ref` misses.

`World` already keeps `id_index: HashMap<i32, usize>`, inserted on create and
rebuilt by `purge_dead`, and `get`/`get_mut`/`get_ref` go through it — so each of
these is a linear scan for an answer the world can produce with one hash lookup.
With the cage's 615 instances, four passes of `ids × instances` is a few hundred
thousand id comparisons per frame before any game logic runs.

Fix: the pre-step, motion and animation passes do not need ids at all — walk
`world.instances.iter_mut()` and skip `!alive`, which removes the `ids`
allocation and the scan together. `face_sprites` must read `facing_pairs` and
`hspeed` before writing `sprite_index`: take the wanted sprite in an immutable
pass (or collect `(slot, wanted)` pairs) and apply it in one `iter_mut()` walk,
never a per-id search. `dispatch_inner`'s dead fallback should query `id_index`.

Parity: the same instances in the same order — `instances` is in slot order,
which is the creation order `live()` already yields — and the same writes. The
one care point is a pass that destroys instances: hold no index across a
mutation, and these passes only read positions.

### D17. Every applies-to action sweeps the whole instance list
`crates/gmrt/src/world/objects.rs` — `of_object`:

```rust
let mut out = Vec::new();
for inst in self.live() {
    if self.object_matches(inst.object, object as i32) { out.push(inst.id); }
}
out
```

It resolves GM's applies-to selector, so it runs once per action that names an
object (the three applies-to branches in `events.rs`) and for the object queries
the game makes every frame: `instance_number`, `instance_exists`/count,
`action_if_object`'s `object_colliding_with`, and `with(object)`. `object_matches`
walks the object's parent chain per instance, so each call costs
`live instances × chain depth` plus a fresh `Vec`.

The world already keeps `object_ids: Vec<Vec<i32>>`, the exact-object lists that
`ids_of_object` returns, and `CollisionTable::from_defs` (`collision_table.rs`)
already builds a `descendants` table for its collision classes — the same
parent-expanded view this needs. What is missing is exposing that expansion to
the runtime: build a `descendants: Vec<Vec<i32>>` once per world (and append on
create), in slot order. `of_object` then returns a borrowed slice filtered by
`alive` — no allocation, no walk.

`with("Name")` has the same shape one step earlier: `Value::Str(s)` does
`self.objects.iter().position(|d| d.name == **s)`, a linear string compare over
the 957 object definitions per call, before `of_object` runs. An
`object_by_name: HashMap<String, usize>` built with the definitions removes it.

Parity: the same ids in creation order (slot order is creation order); the one
care point is filtering destroyed instances at use, as `object_ids`' callers
already do, rather than baking liveness into the cached list.

### D18. `purge_dead` rebuilds the id index on any frame with a death
`crates/gmrt/src/world/instances.rs`:

```rust
if self.instances.iter().any(|i| !i.alive) {
    self.invalidate_box_cache();
    self.instances.retain(|i| i.alive);
    self.rebuild_id_index();
}
```

`frame_with_background` calls this at the top of every frame (`frame.rs`). In a
combat room something dies on most frames, so the common path is: scan every
instance, shift the vector down by `retain`, clear the `id_index` and re-insert
every surviving id (≈600 hash inserts in the cage), and drop the box cache (D8).
The scan and the compaction are the runner's own order — dead records leave
before the step — but the index rebuild is not: the dead ids are known from the
same pass.

Fix: remove the dead ids from `id_index` directly and leave their slots as
tombstones until a compaction threshold (a quarter dead, or a room change),
then compact and rebuild once. `live()`, `count()`, `capture` and the draw order
all already filter on `alive`, and `ids_of_object` callers re-check liveness, so
tombstones are the model the rest of the world already uses; the index only
needs the entries of live instances removed. Two options if tombstones are
unwelcome: rebuild only when the dead fraction is high, or collect the dead
slots in the `retain` pass and shift index entries by the count of removals
below them.

Parity: none — the index and the compaction are derived state, and `live()`
still yields live instances in creation order.

### D19. The mobile backend decodes a sound on every play
`crates/monkeystory-mobile/src/aaudio.rs` — `play_effect`:

```rust
fn play_effect(&mut self, name: &str, bytes: &[u8], looping: bool) {
    if let Some(decoded) = decode(bytes) {
        let pcm = resample(&decoded.pcm, decoded.sample_rate, STREAM_RATE);
        self.add(name, pcm, looping);
    }
}
```

Every `sound_play` of the same name repeats the whole job: `decode` copies the
bytes into a `Cursor` (`bytes.to_vec()`), probes the container, builds a codec,
allocates an `AudioBuffer` per packet and grows a `Vec<f32>` for the entire
sample, and `resample` then allocates a second `Vec<f32>` at the device rate. A
weapon firing eight times a second does all of it eight times a second, on the
thread that also runs the simulation, and every concurrent voice keeps its own
full PCM copy — ten overlapping hits of one effect are ten copies of the same
buffer.

Fix: cache the result per name on the backend (`BTreeMap<String, Arc<[f32]>>`,
decoded and resampled once on first play) and let `Voice` hold
`pcm: Arc<[f32]>` with its position. Later plays are a refcount bump and a push;
overlapping voices share one buffer instead of copying it. `decode` can also stop
own-copying its input — a `Cursor<Arc<[u8]>>` over the table's bytes satisfies
symphonia's `MediaSource` without `to_vec()`.

This is the mobile counterpart of D12 (which copies the sample on the desktop
path) and it is the reason C9's decode is worth caching rather than merely
streaming: the effects are short, so retain them, and the music is long, so
stream it.

Parity: the same samples at the same rate; only the repeated decode disappears.

### D20. Action parameters are re-parsed on every dispatch
`crates/gmrt/src/world/eval.rs` — `eval_expression`:

```rust
pub fn eval_expression(&mut self, source: &str) -> Result<Value, Error> {
    let expr = gmvm::parser::parse_expression(source)?;
```

No cache: every call lexes and parses the text into a fresh AST. Most of the
game's behaviour reaches it through `events::eval_param`, which sends any text
parameter that is neither a literal nor an `<object>.<field>` reference through
this path — so `action_move_to(Monkey.x+25, Monkey.y+33)`, a Set Variable's
value, and every operand of an `action_if_variable` build new nodes each time
the event runs. Room 1's Step events dispatch hundreds of actions per frame and
the parameter text is fixed at load, so the same text is parsed to the same tree
over and over for the whole run.

`World::program_for` already shows the fix: code actions' parsed *statements* are
cached in `code_cache` under their source text, so a code action parses once. The
expression path needs the same map (`HashMap<String, Rc<Expr>>`, keyed by the
trimmed text, cleared never) and `interp.eval` handed the `Rc::deref`.

`action_args` also allocates a fresh `Vec<Value>` per dispatched action and a
fresh `Rc<str>` per string parameter (`t.into()` copies the bytes), the same text
every time. A reusable argument buffer on the world, cleared per action, and an
interned handle for `Value::Str` would remove that traffic; the parse cache is
the part that pays.

`gmvm::interp::eval` has the same shape on the VM path: every `Expr::Call` fills
a fresh `Vec<Value>` with `Vec::with_capacity(args.len())` before dispatching to
the host, and each of the three subscript paths does the same for its index
expressions. That is one allocation per builtin call, on the path every GML code
action and every script body runs through. A stack in `Interp` — a `Vec<Value>`
with a base index per call, so a nested call's arguments live above its caller's
— removes them without changing what the host receives.

Parity: none — the cache key is the exact source text, and a malformed parameter
still raises the same typed error, on first use, as it does now.

### D21. String literal evaluation copies its bytes
`crates/gmvm/src/ast.rs` holds a literal as `Expr::Str(String)`, and
`crates/gmvm/src/interp.rs` evaluates it with

```rust
Expr::Str(s) => Ok(Value::Str(s.as_str().into())),
```

`Value` is already `Str(Rc<str>)` so that copies of a *value* are cheap, but this
line builds a new `Rc<str>` from the AST's `String` on every evaluation — a fresh
allocation and byte copy, every time the expression runs. A `draw_text(x, y,
string(score) = "0" ? ...)`, a string comparison in a Step script, or a string
constant passed to an action re-copies the same literal each frame, for the whole
run. There are only a few hundred distinct literals in the game's scripts.

Make the AST hold the value it will produce: parse to `Expr::Str(Rc<str>)` once
(the parser owns the text at that point, so the conversion is one allocation per
literal, not per evaluation) and let `eval` return `Value::Str(Rc::clone(s))`.
That is a refcount bump and nothing else. `Value::add`'s concatenation still
allocates, which is required by the semantics; it already reserves the exact
capacity.

Parity: none — the same bytes, produced once instead of per evaluation.

### D22. Script calls allocate a keyword frame each time
`crates/gmvm/src/interp.rs` — `call_script`:

```rust
let mut frame = std::collections::BTreeMap::new();
for i in 0..ARGUMENT_SLOTS {
    frame.insert(format!("argument{i}"), args.get(i).cloned().unwrap_or(Value::Real(0.0)));
}
frame.insert("argument_count".into(), Value::Real(args.len() as f64));
```

Every script call — including calls from Step and Draw events, which run per
instance per frame — allocates a `BTreeMap`, formats **sixteen** `argumentN` keys
(0–15) plus `argument_count`, and drops all of it on return (17 insertions — 17
formatted strings and 17 string compares — per call, plus tree nodes). `World::run_instance_code_with_args`
(`crates/gmrt/src/world/eval.rs`) repeats the same construction for `execute_string`.

Bind the registers as data rather than as named entries: with D10's interned
names an `argumentN` reference is an id < `ARGUMENT_SLOTS + 1`, so the frame is a
`[Value; 16]` plus a count, and `argumentN` reads an array slot with no lookup at
all. Without interning, precompute the seventeen keys once (a `const` array of
`&'static str` or one `Rc<str>` each) and reuse a popped frame instead of building
one — the current code throws away the map, so its capacity is lost on every call.
D7's reusable interpreter is where the frame pool naturally lives.

Parity: none — the same values under the same names; `argumentN` past
`argument_count` still reads 0.

### D23. Instance variables are a `BTreeMap` per instance
`crates/gmrt/src/instance.rs` — `pub vars: BTreeMap<String, Value>`, and
`crates/gmrt/src/builtins.rs` (`instance_change` path):

```rust
fresh.vars = old.vars.clone();
```

Every instance carries its own ordered map for user variables (the runner's ids
≥ 10000). Each entry owns its key `String` — so an enemy holding `hp`, `fakehp`,
`target_id`, `state` and so on keeps its own heap copy of each of those names,
which are the *same bytes* in every clone of that object — plus a `BTreeMap` node
(a few dozen bytes each) to hold it, plus the 24-byte map header on every
instance even before a variable is set. With ~600 live instances and room
objects carrying a dozen user variables apiece, this is the place the port stores
the same short strings hundreds of times over. `instance_change` deep-copies the
whole tree node by node.

The interned ids from D10 are what make this cheap: key by id (`u16`, one
process-wide name table) so the text exists once, and store entries in a
`Vec<(u16, Value)>` sorted by id — an insert shifts a handful of 24-byte entries,
no node allocation, and a clone becomes `extend_from_slice` instead of a tree
walk. Where an object's variables are known to be dense, a per-object slot table
with `Vec<Value>` plus a set-slot bitmap removes the search entirely. Do this
after D10, since it depends on the ids; the two together are what stop the VM
hashing and duplicating names.

Measure with the live count and summed `vars.len()` per room (a `bench_frames`
line is enough) rather than guessing at the win.

Parity: none for behaviour; the only visible difference is iteration order, so if
`game_save` output is compared byte for byte, sort by name when writing.

### D24. Mobile clones the font atlas every frame for the message overlay
`crates/monkeystory-mobile/src/lib.rs` (the tick, just before the present):

```rust
let font = scene.renderer.fonts.get(&0).cloned();
self.host.overlay(&mut scene.renderer.canvas, font.as_ref());
```

`gmdata::font::Font` owns its six glyph tables (six `Vec<u32>` of 256 entries)
and its atlas bitmap, so that `.cloned()` deep-copies all of them once per
simulated frame — at 30 Hz, eight Vec allocations and an atlas-sized `memcpy`
every step — and it does it whether or not a message box is open, because
`overlay` returns as soon as `state.current` is `None`, which is almost always.
The desktop host does not do this (it keeps the fonts in an `Arc`), so the
mobile path is also the one with the narrower margin: slower memory and a
battery.

Two fixes, either of which is enough: borrow instead of cloning (`overlay` takes
`Option<&Font>`, and the canvas and fonts are disjoint fields of
`FrameRenderer`), or give the renderer's font map the `Arc` treatment C6 asks
for and clone the handle. The first is a one-line change with no ownership
restructure.

Parity: none — the overlay draws the same glyphs from the same tables.

Measure: the copy is visible as a per-frame allocation burst; a frame counter
over `overlay` calls where `current` is `None` shows it is wasted in every
one of them.

### D25. `object_grouped` sorts into two fresh buffers per dispatch
`crates/gmrt/src/frame.rs`:

```rust
fn object_grouped(world: &World, ids: Vec<i32>) -> Vec<i32> {
    let mut keyed: Vec<(usize, usize, i32)> = ids.into_iter()
        .filter_map(|id| world.object_and_slot(id).map(|(o, s)| (o, s, id)))
        .collect();
    keyed.sort_by_key(|(object, slot, _)| (*object, *slot));
    keyed.into_iter().map(|(_, _, id)| id).collect()
}
```

Three allocations and a sort for an ordering the world can already hand out.
It is called from `step_family_to` (which first does `ids.to_vec()`, a fourth
allocation), from `boundary_events` up to three times per visible view per
frame (D26), and from the keyboard/mouse dispatchers.

`World::object_ids` is a `Vec<Vec<i32>>` in creation order, pushed on create —
exactly (object, slot) ascending, which is the order this sort produces. The
cheap fix keeps the comparator and the semantics: hold the `keyed` buffer on
`World`, `clear()` it, fill and `sort_unstable_by_key`, then return the ids
from it. The full fix drops the sort the way `object_phase` already does: walk
`object_ids[object]` object-ascending, testing membership of the dispatch set
with a bitset over slots (the trick `collision::phase` uses), and the input
`ids` slice is never copied at all.

Parity: none — same ids, same order. If the bitset route is taken, liveness
must still be re-checked at use as the current callers do, because the buffer
is filled before the first dispatch.

### D26. Boundary events rebuild a filtered id list per view per frame
`crates/gmrt/src/frame.rs` — `boundary_events`, per visible view:

```rust
let outside: Vec<i32> = world.live()
    .filter(|inst| inst.x < x0 || inst.x > x1 || inst.y < y0 || inst.y > y1)
    .map(|inst| inst.id)
    .collect();
// ... dispatch (7, 40 + i) ...
let touching: Vec<i32> = world.live()
    .filter(|inst| match world.bbox_of(inst.id) { ... })
    .map(|inst| inst.id)
    .collect();
```

Two full scans of the instance vector and two `Vec`s per visible view, every
frame, on top of the `views` pair vector collected once per frame. The second
scan calls `bbox_of` per instance, which is D8's per-frame box map lookup, so
the cost is a hash lookup per instance per view rather than a rectangle read.

Fix: keep one scratch `Vec` per view on `World` and `clear()` it at the top of
each test instead of allocating; the boxes come from D8's cache either way.
Collapsing both tests into a single pass would be two more scans saved, but it
is not free: the events dispatched for `outside` run before `touching` is
built, and they may move, destroy or create instances, so `touching` must be
measured after them. Reusing the buffers is the change that keeps that order.

Parity: none — the same ids are collected in the same pass; `object_grouped`
sorts them afterwards, so the vector order does not reach the dispatch.

### D27. The draw plan is rebuilt from scratch every frame
`crates/gmrt/src/frame.rs` — `dispatch_draw` and its `DrawPlan`:

```rust
let mut ui_roots: HashMap<u32, (i32, f64)> = HashMap::new();   // refilled from a live scan
let mut ordered: Vec<(f64, u32, f64, u8, i32, DrawItem)> = world.live()...collect();
ordered.sort_by(|a, b| ...);
let mut hud_ranges ... menu_ranges ... key_ranges ... cursor_ranges ... screen_ranges = Vec::new();
```

Every frame allocates and fills a hash map sized by the number of open windows,
collects one tuple vector over every visible instance plus every tile, sorts it
with a five-term `f64` comparator, and then allocates five more vectors for the
op ranges those classifications produce. `DrawPlan` carries them by value into
`present`, which consumes them and drops the capacity — the next frame starts
from zero again, with more ops.

The ranges and `ordered` are `DrawList` state by nature, like D2's layers: put
them on `World` (or a `DrawScratch` beside `DrawList`), `clear()` instead of
reallocating, and let `DrawPlan` hold slices into them. Two independent wins come
with it: `sort_unstable_by` is enough here (the five-term key is total — plane
depth, UI group, own depth, instance-before-tile, id — so stability buys
nothing) and `ui_roots` can be a small `Vec<(u32, (i32, f64))>` scanned linearly,
because a frame has a handful of windows and hashing costs more than that scan.

Parity: none — same classification, same sort key; only the storage lifetime
changes.

Measure: count allocations per frame and time `dispatch_draw` alone; with the
cage's instance count the sort is the larger half, the allocations the per-frame
churn.

### D28. Every condition allocates its target list
`crates/gmrt/src/events.rs` — `run_condition`:

```rust
let targets: Vec<i32> = if !a.invert {
    vec![world.self_id]
} else { ... world.of_object(object as usize) };
```

The ordinary question — `invert` false, which is every `place_meeting`,
every `action_if_variable`, every DnD condition the game uses — has exactly one
target and still pays a heap allocation for it. Conditions are the hottest action
kind here: each enemy's ground check, chase test and invincibility guard is one,
dispatched per instance per step, so this is an allocation per condition
per instance per frame.

Fix: let the single-target case allocate nothing — an `Option<i32>`, a
`[i32; 1]` and a length, or an iterator over either — and leave the applies-to
branch to D17, whose `of_object` should fill a caller-supplied buffer instead of
returning a fresh `Vec`. Do not try to reuse one scratch vector across the whole
function: the then/else body is dispatched later in the same call and can run
conditions of its own, so a shared buffer would be re-entered. Whatever holds
the targets must also leave `world.self_id` restored the way `saved_self` does
today.

Parity: none — same targets, same order, same `self_id` at the end.

---

## E. Room-change work

| ID | Change | Effect | Effort | Risk |
|---|---|---|---|---|
| E1 | Compile scripts once per game | removes N-script parse per room | S | low |
| E2 | Reuse the canvas instead of reallocating | one 1.17 MB buffer per room change | S | low |
| E3 | Share the `Room` record | tiny, bundles with C4 | S | low |
| E4 | Decode records without intermediate copies | lower load peak | M | low |
| E5 | One title boot for the sweep | ~60 double title boots gone | S | low |
| E6 | Build the facing pairs once | ~1800 name clones + suffix strings per room | S | low |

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

Implemented: the head room's Game Start ran once per room. `mkboot::boot_once`
runs it once and `booted_world_with` reuses the state, so a 78-room sweep
goes from 7.06 to 2.39 ms per room (550.7 to 186.5 ms, 362.2 ms removed).

### E6. The facing index is rebuilt per room
`mkboot` calls `world.index_facing_sprites()` on every world it builds, so each
room entry redoes a derivation from data that never changes. The pass builds a
`BTreeMap<String, Vec<i32>>` keyed by a clone of every sprite name (907 sprites
in this game), a second `Vec<(i32, String)>` cloning all 907 names again, a
`format!` for each one's opposite-side candidate, and then walks all 957 object
definitions' event trees, allocating a lowercase copy of every
`action_sprite_set` sprite name it meets.

It reads only `sprites`, `sprite_names` and `objects` — the same data C4 and C8
share — so the pairs can be built once beside `collision_table` (already a lazy
per-game cache) and shared with `Arc<HashMap<i32, (i32, i32)>>`, or held on
`Game` and `Rc::clone`d into each world. Removes ~1800 string clones, ~900 small
`format!` allocations and the whole event-tree walk per room change.

Parity: none — the map is derived state and `face_sprites` reads it unchanged.

---

## F. How to measure each item

* **Frame time and phases:** `crates/gmrt/examples/bench_frames.rs` already
  drives N frames headlessly; time it before/after a B or D change.
* **RSS:** run headless and sample `VmRSS` (recipe in `docs/performance.md`);
  for room-change peaks, sample while scripting a door.
* **Upload volume:** count bytes handed to `update_with_buffer` per second. That
  number is the whole of "GPU usage" in this port; A1 makes it zero, A2 makes it
  proportional to damage, A3 makes it zero on static frames.
* **Audio:** count decodes per second and sample RSS with a looping BGM playing;
  that is C9 (resident) and D19 (per-play work) in one number.
* **Allocation churn:** `valgrind --tool=massif` or a jemalloc/mimalloc profiling
  build if the container supports it; otherwise count with a temporary
  `GlobalAlloc` wrapper in a scratch binary, not in the shipping crates.
* **Parity gate:** every A/B change must keep the frame fingerprints and
  `tests/gpu_parity.rs` green; for A1, the parity test is the acceptance
  criterion, not an afterthought.

---

## G. Considered, not recommended

> **Superseded by `docs/optimization-rejected.md`** — the canonical ledger of every rejected/
> regressive/nonsense optimisation attempt with measured numbers (passes 19–23 included).
> This section is retained as the pre-ledger sketch; the ledger wins on any conflict.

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
* **Evict textures by room (LRU) on top of C10.** C10 already avoids building
  what no room reaches; an eviction policy would only re-copy on revisit while
  the shared pixels make each rebuild cheap. Fill-on-demand is the part that
  pays, so it is the part worth doing.
* **Cache whole frames.** Memory for pixels already on screen, superseded by A2
  (upload only what changed).
* **Reuse the parity harness's textures.** `GpuRenderer::draw_quad` creates a
  target, a sheet and a previous-target texture, a uniform buffer, a bind group
  and a readback buffer on every call, uploads the whole target and reads it
  all back. That is deliberate: the only caller is `tests/gpu_parity.rs`, which
  renders a few dozen quads to prove the shader's byte-exact blend, so the
  per-call allocation keeps the test independent of device state. A1 replaces
  this file's role entirely; until then the harness is not on the runtime path
  and needs no work.
* **Optimise the C twin (`twin/`).** It is the oracle the port is checked
  against: its allocations (`mem.c`'s simulated address space, the per-record
  `malloc`s in `loader.c`, the engine seams under `twin/src/queue/`) exist to
  mirror the original binary's memory, not to run fast. Changing them would cost
  the comparison its meaning without touching what the app uses, so none of the
  items above apply to it.
* **Cap or pre-mix the AAudio voice list.** `audio_mixer::mix` is CPU, not RAM:
  it does a `pos % len` per sample per voice in the realtime callback. Worth a
  chunked copy instead of the modulo, but it allocates nothing and frees
  nothing, so it is not an item here.
* **Pack the collision table into a triangle.** `CollisionTable` stores `n * n`
  bits although the pair table is symmetric, so half of it is never read: a few
  tens of KB at the game's object count, built once per run. Real but small, and
  not worth complicating the `allows` index arithmetic while it is off the frame
  path.

One related observation that is *outside* these two axes and therefore not an
item above: the mobile tick sets `ControlFlow::Poll` and returns early when the
next frame is not due, so it burns CPU between frames. That is a power/battery
issue, not GPU work or RAM, and fixing it (a timer-driven wakeup) belongs in its
own change.
