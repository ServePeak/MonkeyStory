# Handoff: web research for further CPU / GPU / RAM optimisations

**Purpose.** This document is a self-contained brief for a deep-research pass
over the public web (docs, papers, crate documentation, engineering write-ups).
Paste it — or the prompt at the end — into a research tool and ask it to find
*remaining* optimisations for the system described below. It is written so the
researcher needs no other context: what the program is, how it renders, what
has already been done (passes 1–21), what has already been measured and
**rejected** (do not re-propose these), what the hard constraints are, and the
specific questions to research.

**How to use the results.** Every candidate that comes back must be scored
against §3 (constraints) and §7 (rejected list) before it is believed. A
suggestion that ignores those sections will very likely repeat an experiment
this project already ran and measured. Research output is input to a `pass`,
not a decision: nothing ships without a local benchmark and the parity gates
in §8.

---

## 1. What this program is

**MonkeyStory** is a 2D pixel-art action game originally shipped as a single
Windows executable, `MonkeyStoryv400.exe` (51,931,684 B), built with the
**GameMaker 8.1 runner** (a Delphi 7 PE32 binary; drawing via Direct3D 8,
audio via DirectDraw/`winmm`). This repository is a **from-scratch Rust
reimplementation that runs the game's own data and GML verbatim** — no game
logic is rewritten by hand. The runner's semantics, GML builtins, drag-and-drop
(DnD) actions, and the container format were reverse-engineered from the exe
(`decompile/` holds the analysis; the C program under `twin/` is a parity
oracle, not shipped code).

Key facts about the *game itself* (these drive everything below):

- **2D sprite-based pixel game. Sprites are individual images, not sprite
  sheets / atlases.** 907 sprite slots, 3,274 sub-images (frames). Backgrounds
  are individual images too (154 real slots). There is no texture atlas to
  optimise; do not propose atlas packing as a rendering strategy.
- **Simulation runs at a strict 30 Hz** (room `speed` = 30). There is **no
  interpolation to display rate** — see §3.
- Rooms are **tile-based** (e.g. Monkey Cage: 1300×550 room, 640×550 view port,
  ~615 live instances, ~1,800 tiles). The title room is 640×480.
- The busiest room ("the cage") is the standard benchmark room throughout the
  docs: 615 instances, of which a naive all-pairs collision test would be
  ~189,000 box tests/frame.
- `banana` projectiles exist in several variants (normal, Piercing, Freezing,
  Lucky); a known gameplay-correctness rule (a banana dies on the first enemy
  it hits unless its handler explicitly says otherwise) is implemented in the
  collision phase — optimisation work must never change collision *outcomes*.

### Stack

| Layer | Choice |
|---|---|
| Language | Rust 2021, Cargo workspace (9 crates) |
| Desktop shell | `minifb 0.28` window on macOS (Metal `MTKView` inside), `parking_lot` mutexes |
| Mobile shell | `winit 0.30` + `softbuffer 0.4` (writes straight into the mapped window buffer) |
| Audio (desktop) | `rodio 0.19` (wav/mp3), behind `gmsnd/real` feature; no-audio recording backend otherwise |
| Audio (mobile) | `symphonia 0.5` decode + AAudio/TTS path under `cfg(android)` |
| GPU (tests only) | `wgpu 23` — a **parity reference renderer**, not the shipping path (§2.3) |
| Parallelism | `rayon 1.12` persistent pool (`gmgfx`, `mkboot`) — heavily gated, see §4.7 |
| Compression | `miniz_oxide 0.8` (zlib), level 9 for stored blobs |
| Errors | `thiserror 2` |

### Crate map

| Crate | Role |
|---|---|
| `gmdata` | Decode the exe container (stream/records), sprites, backgrounds, masks, rooms, objects, fonts, sounds |
| `mkdata` | Analysis probes over decoded data (not shipped paths) |
| `gmvm` | GML lexer/parser/AST, interpreter (`Interp`, `Scope`), builtin registry |
| `gmrt` | Runtime: `World`, instances, events/dispatch, collision, alarms, frame phases, draw list, GML builtins |
| `gmgfx` | Software rasteriser: `Canvas` (BGRA), `blit`/`blit_part`/`blit_tiled`, text, `FrameRenderer` (op replay), present conversion, wgpu parity renderer |
| `gmsnd` | Sound table (`Arc<[u8]>` shared bytes), music cache, backends (rodio / recording / Android decode cache) |
| `mkboot` | Assemble `Game` from exe *or* extracted tree; textures/backgrounds/fonts tables; `world_with` room builder; tree writer/loader; payload dedup + compaction |
| `monkeystory` | Desktop shell (`main.rs` ~1,800 lines, `messages.rs` modal host, `meta.rs`, `sweep.rs`) |
| `monkeystory-mobile` | Mobile shell (winit + softbuffer + AAudio) |

Docs that carry the full record (the researcher should be pointed at these if
it has repo access): `docs/performance.md` (inventory of shipped
optimisations), `docs/optimization-results.md` (measurements per pass),
`docs/optimization-backlog.md` (open items A1–G with evidence),
`docs/gamedata-tree.md` (extraction format).

---

## 2. How a frame works today (the shipping paths)

### 2.1 Simulation (30 Hz, sequential, deterministic)

One `World` per room. Each step runs, in fixed order: input edges → alarms →
pre-step/step/end-step events (object-grouped) → motion/integration →
collision phase → boundary events → animation advance → draw-event dispatch.
Events are resolved through a shared per-`(object, group, kind)` action-list
cache and executed by the GML interpreter or as drag-and-drop actions.
Destroyed instances stay as tombstones until end-of-frame (`purge_dead`).

**The simulation is strictly sequential.** Parallelising it would change event
ordering and break 30 Hz parity (§3). Parallel work is allowed only where it
is pure/disjoint (§4.7).

### 2.2 Rendering (CPU software rasteriser — this is the "GPU work" to reduce)

There is **no GPU scene renderer in the shipping app**. The frame is composed
on the CPU into a BGRA `Canvas`, converted to a 0RGB `u32` buffer, and handed
to the window:

- **Desktop:** `minifb` `update_with_buffer` + one explicit `metal_view_draw`.
  The inner `MTKView` is **paused** (found via `respondsToSelector:
  setPaused:`) so its display link does not re-upload/re-blit the unchanged
  buffer at 60/120 Hz; the port draws once per produced frame. Fallback env
  `MONKEYSTORY_METAL_DISPLAY_LINK=1` leaves the link running (capped at 60 fps).
  Cursor is hidden at window level (the game draws its own, object 125).
- **Mobile:** conversion writes directly into `softbuffer`'s mapped buffer,
  one `present()` per frame.
- **Whole surface is uploaded every presented frame** (640×480×4 = 1.17 MB;
  at 30 Hz ≈ 35 MB/s). minifb 0.28 has no partial-upload API. "GPU usage" in
  this project therefore means *bytes uploaded + command buffers + blits
  reaching the window server*, not shader work — research on presentation
  should be framed that way unless it is proposing the A1 GPU renderer.

Draw pipeline details that matter for optimisation research:

- `gmrt` builds a `DrawList` of ops (sprite, tile, text, line, ellipse,
  sprite-part, …); `FrameRenderer::ops` replays them. Per-pixel blending is
  **local** (each op's output pixels depend only on source + current canvas
  pixel), which is what makes banded parallel replay byte-identical.
- Blending is the runner's **integer source-over with flooring divide**,
  `(s*a + d*(255−a)) / 255`, plus an additive mode that saturates regardless
  of source alpha. Opaque (`a=255`) pixels under Normal blend are a plain
  store; fully transparent pixels under Normal are skipped **but their RGB is
  data** — additive blending reads it (§5.3).
- Almost all draws are unrotated, scale 1.0, white tint, nearest-neighbour.
  Scaled/tinted/rotated draws are rare (HP/MP/EXP bars, stretched sprites).
- Tiles are the hottest draw call. Background layers use `blit_tiled` (one
  clipped pass with wrapped source coords instead of one blit per tile).
- Text is bitmap-font glyph blitting from font atlases (coverage bytes).

### 2.3 The wgpu renderer is a parity oracle, not a product path

`crates/gmgfx/src/wgpu_renderer.rs` renders the same frame on GPU so tests can
compare it pixel-for-pixel with the CPU path (`tests/gpu_parity.rs`). It
deliberately: prefers a low-power adapter, uses a nearest sampler, draws one
instanced `draw(0..6)` per quad, and does the blend **in-shader against a copy
of the target** (`prev`), because hardware `ALPHA_BLENDING` rounds at the
unorm8 store and would drift from the CPU's flooring integer maths. It reads
back per quad by construction. **Do not optimise this file for speed**; its
role is correctness evidence for a future A1 (§6).

### 2.4 Data loading: exe path and extracted tree

Everything the build relies on has been extracted from the exe into a clean
generated folder `gamedata/` (gitignored, derived, regenerable):

```
gamedata/
  index.bin       manifest (magic MSGDTA01): slot counts/presence/names, room order, constants
  records.bin     instructions only, zlib-9: scripts, fonts, objects, rooms,
                  sprite/background/sound headers referencing blobs by hash;
                  collision masks packed 1 bit/pixel inline
  blobs/<hh>/<hash64>.z   distinct pixel/audio payloads, zlib-9, content-addressed
```

2,308 distinct blobs serve 3,274 sprite frames + 154 backgrounds + 46 sounds +
font atlases. Tree = 44,984,998 B (86.6% of the 51,931,684 B exe). Loading the
tree reconstructs a `Game` **identical** to the exe decode (slots, bytes,
sharing) — pinned by `extract_tree --verify`. Shells and
`packaging/build_app.sh` prefer the tree and fall back to the exe. **Lossless
only**: decoded `Game` must be byte-identical; see §5.3 for the one tempting
lossy-adjacent idea that was rejected on exactly this ground.

### 2.5 In-RAM pixel storage (pass 18)

Decoded bitmaps are **not** held as raw RGBA. `gmdata::sprite::PixelStorage`
has three forms, all expanding back to the exact exe bytes:

- **Compact** — deterministic recoding, accepted only if smaller (+64 B slack):
  crop all-zero border pixels (only `[0,0,0,0]` may crop), then 8-bit palette
  index if ≤256 exact RGBA colours, else RGBA. Duplicates share one
  `Arc<CompactPixels>` (sharing is by payload, not by frame).
- **Lazy** (tree path only) — blob held zlib-compressed (`OnceLock`), inflated
  straight to compact form on first touch (draw, mask read, anything).
- **Raw** — fonts (coverage data, not RGBA), payloads that don't recode
  smaller, corrupt lazy blobs (expand empty, never panic the draw loop).

Deadlock lesson (already fixed, do not reintroduce): lazy expansion must call
the non-reentrant `gmdata::sprite::expand_lazy`; `Texture::resolved_storage()`
calling `resolve_storage()` inside its own `get_or_init` deadlocked boot.

### 2.6 Audio

Sounds are `Option<Arc<[u8]>>` on the record and shared into
`gmsnd::table::Entry { bytes: Arc<[u8]> }` via `Cursor<Arc<[u8]>>` — starting
an effect copies nothing. After the first scene enters, `Game::shed_payloads()`
drops `Game`'s own payload references (desktops + mobile). Distinct sounds:
44, 34.0 MB — of which ~31.8 MB is 16 MP3s (**already lossy**; no lossless
codec win exists there). GameMaker *overlays* repeated sounds (voice lists are
pruned of finished voices, never capped — capping would change audible
behaviour). Android keeps a `DecodeCache` of decoded/resampled effects
(repeated play: 817.8 µs/749,810 B → 32.8 ns/0 B).

---

## 3. Hard constraints (any proposal must satisfy all of these)

1. **Strict 30 Hz simulation parity.** Same inputs → same instance states,
   same collision outcomes, same event order. No interpolation, no fixed-
   timestep changes, no parallelising the sequential phases (motion, events,
   collision) where order is observable.
2. **Byte-identical drawing.** Every drawing change must keep frame
   fingerprints identical and the `gpu_parity` suite green. This includes the
   exact integer blend (flooring `/255`) and exact texel sampling at the
   scales the game uses. Approximations that are "close" (hardware blending,
   fast-divide-by-255 that differs on some inputs, reassociated float sampling
   that picks a different texel) are **wrong** unless proven identical for
   every reachable input.
3. **Lossless data handling.** The extracted tree / decoded `Game` must be
   byte-identical to the exe decode. In-RAM recodings must expand back to the
   exact bytes.
4. **No ≥1M-pixel parallel gate may be lowered** without new Mac evidence
   (pass-19 regression, §4.7). Serial wins only at normal room sizes.
5. **Measurement honesty.** VM numbers are ratios under heavy load, never Mac
   milliseconds. No figure from overlapping/noisy A/B. Unmeasurable items are
   labelled unmeasured, never guessed. (The dev VM is cgroup-throttled to 6
   cores at load 26–32; absolute ms there are meaningless, shapes/ratios are
   not.)
6. **Never commit/push unless asked.** Optimisation passes land as their own
   reviewable commit; research recommendations should be sized (S/M/L) and
   risk-rated, not presented as decided.

---

## 4. What has already been done (do not re-propose; extend or rebut with data)

Passes 1–21, in order. Full detail: `docs/performance.md` +
`docs/optimization-results.md`. Headline trail: peak RSS 703.7 MB → 528.1 MB
(asset sharing) → 297.9 MB (passes 3–15) → 298→220 MB headless peak after
audio sharing + payload shedding (pass 16); cage frame 15.6 ms → 6.9 ms
(interleaved A/B vs base `3d01dbf`); per-frame allocation 361,216 B → 23,454 B
(synthetic 600-instance harness; **10,474 B/frame gate** held since, 80 B/frame
at steady state). Pass 21 (tile run-copy + skip-present) is implemented but
**uncommitted** on top of `485e311` at the time of writing.

### 4.1 Presentation (pass-era §1 of performance.md)

- Paused `MTKView`, one upload + one draw per produced frame; display-link
  fallback capped at 60 fps (§2.2). *(Half the uploads/blits at 30 Hz on a
  60 Hz display; picture identical.)*
- Modal message loop pumps input (`window.update()` + 1 ms sleep) instead of
  re-staging the surface in a spin; repaint only when text changes. (Was the
  single largest presenting cost on the interactive path.)
- No window rebuild for same-size room changes; rebuilds build-before-drop,
  order-out → upload → order-in (no gray flash, no X11 connection hazard).
- One conversion pass per present into a reused buffer (no per-frame
  allocation); mobile writes into the mapped surface buffer.
- Window-level cursor hidden.
- **Pass 20:** duplicate full-canvas clear fill removed (`World::frame_presented`
  guard; warped-before-present frames fill once, Animation-End warps after
  present keep the composed picture).
- **Pass 21 (A3):** skip conversion+upload entirely when the canvas is
  byte-identical to the last uploaded frame at the same size (desktop only,
  HUD off, cleared on room change). Measured on real rooms (VM, 300 settled
  frames): title 99.7% unchanged (saves conversion + 1.23 MB upload + blit),
  cage 0% unchanged (pays one ~0.38 ms fingerprint, ~3% of its ~11 ms Mac
  present, and never skips — the cage scrolls/animates every frame).

### 4.2 RAM: sharing instead of copying (the largest wins)

- Textures/backgrounds/sounds/masks/fonts are `Arc`-shared end to end;
  building the texture map is a refcount bump (13.1 MB of synthetic pixels
  materialised with 0.03 MB allocated).
- `Game.rooms` is `Vec<Option<Arc<Room>>>` (room change: 89,944 B/15 µs → 0 B/18 ns).
- `ObjectDef::events` is `SharedEvents` (`Arc<Vec<Event>>`, copy-on-write);
  room build 14,147,982 B/20.75 ms → 57,838 B/0.094 ms.
- Load walks records borrowed from the payload (`stream::walk`); load peak
  over a 118 MB payload: 118,202,920 B → 197,008 B. Shells drop the parsed
  `Stream` after load.
- Collision table built once (`OnceLock<Arc<..>>`), shared by every world.
- Scripts compiled once per game and shared into worlds; facing-pair index
  built once on `Game`.
- Sound bytes shared `Game` → table → decoder (`Cursor<Arc<[u8]>>`); payloads
  shed after first scene. **Measured: headless peak RSS 298 → 220 MB.**
- Extraction dedup: 972 duplicate sprite-frame groups (32.1 MB) and 2 sound
  groups (2.9 MB) stored/loaded once; duplicates share one `Arc` on **both**
  load paths.

### 4.3 Simulation churn (allocation gates in §8)

- Event dispatch: one resolved action list per `(object, group, kind)` shared
  by `Rc` (10.279 µs/6,428 B → 0.058 µs/11 B per dispatch).
- Collision: uniform 128px grid + bitset dedup + caller-owned scratch reused
  across the room's boxes; pair filter is a bitset table so non-colliding
  object pairs never reach mask tests. Frame boxes computed once
  (`Rc<Vec<(id, Box2)>>`), invalidated in place on any move.
- Indexes maintained, never scanned: `id_index` (id→slot), `object_ids`
  (per-object ids in creation order), ancestor buckets (`tree_ids`).
- VM: sorted builtin table + binary search; parsed GML cached per source
  string (`program_for`/`code_cache`); parsed-expression cache; one-entry
  memos for code/expr texts; pooled `Scope` blocks as `Vec<(Rc<str>, Value)>`
  (script call 1.558 µs/1,349 B → 0.660 µs/789 B); `argumentN` keys interned;
  `Rc<str>` literals; name-sorted `Vars` vector per instance with borrowed
  lookups (read 99.6 ns/4 B → 55.8 ns/0 B).
- Frame scratch reused everywhere: present layers, draw-plan ranges/sort
  buffer, collision scratch, alarm object lists, input tables (sorted-edge
  merge, not sets), `window_roots` buffers. Input tables in `frame()` are
  **deliberately cloned** (not `take`d) — `take` breaks the mouse-release
  edge; do not "fix" this without re-deriving that edge case.
- Environment flags (`GFX_*`, debug switches) read once behind `OnceLock`,
  never per pixel (was five `env::var_os` lookups per blitted pixel).

### 4.4 Rasteriser fast paths (all byte-identical, fingerprint-pinned)

- Opaque-run/row `copy_from_slice` in `blit`, `blit_part` (dense Normal path;
  **pass 21** extended to runs: opaque tile grid 15.98 → 7.81 ms and
  mixed-alpha 18.53 → 10.73 ms on the VM probe, fingerprints identical —
  aligned grids are the consistent win, offset-part shape is noise-dominated).
  Run extension stops at the `max_x` clamp (saturation would change texels).
- `blit_tiled` single-pass tiling (−40–47%); `blit_part_ext` sub-rect draws
  without materialising a cropped texture; `SpritePart` bounds-guarded before
  allocating (attacker-shaped negative sizes rejected/clamped).
- Word-wide (16-byte) `fill_gm_colour`; scaled blits resolve the x texel map
  once per destination column into a reused table (2×: 10.04 → 6.99 ns/px);
  clipping first (Liang–Barsky) so infinite/huge coordinates cost ≤ canvas.
- Text: lazy line splitting (op allocation 64 → 0 B), `Cow` conversion in
  place, pen rounded once per glyph.
- Mask storage: 1 bit/pixel (`MaskPixels`, `Arc<[u64]>`), 2.9 MB resident for
  2,551 distinct masks; ~8× fewer cache lines per probe.

### 4.5 Pixel storage + extraction (passes 17–18, §2.4–2.5)

Measured distinct resident payload (`resident_probe`, fresh processes, VM):
sprites 89.6 MB raw → **43.6 MB** compact (20.6 MB palette/cropped + 23.0 MB
frames that stay raw); backgrounds 32.8 → **30.1 MB** (most exceed 256 colours;
the 640×480 title frame stays raw); sounds 34.0 MB eager; masks 2.9 MB.
Distinct pictures+sounds+masks: **110.6 MB** (exe eager) vs **48.3 MB** (tree,
pre-touch; sprites 6.9 + backgrounds 4.4 compressed). Fresh-process VmRSS:
tree-lazy load+world **80 MB** (debug); exe path 191 MB flat (release) — the
exe figure is the load-time transient peak (raw decode beside recodings), not
the resident set; quote the 110.6 MB sum for resident comparisons.

Codec probe results (**do not redo**): PNG filtering was 24% *worse* than raw
zlib-9 on this data; palette recoding saves only 366,613 B on disk (its win is
RAM, via pass-18 compact form); MP3s are already lossy. Conclusion recorded:
no on-disk codec change.

### 4.6 Audio

- Desktop: zero-copy play from shared `Arc` bytes; music cache re-extracts if
  the file vanished (stale cache would otherwise play silence).
- Android: `DecodeCache` (effects decoded+resampled once, voices share the
  buffer); voice lists pruned, never capped.
- Voice pruning (`VoicePool::add` retains only still-playing voices) bounds
  the overlay-list growth without changing what is heard.

### 4.7 Threading (pass 19) — the rules, and why

Parallelised (rayon persistent pool): BGRA→0RGB present conversion,
background/clear bands, draw-op replay by row band, load-time compaction.
**Everything gated**: per-frame paths engage only at ≥1M pixels (ops also
≥64 ops), clear fill ≥4M px, bands ≤8 × ≥64 rows, 64-row present chunks.
`Line`/outline-`Ellipse` ops stay serial (their walks are canvas-dependent);
filled ellipses stay parallel (geometry-only sampling). Band replay is
byte-identical because blending is per-pixel local.

Why the gates are this high (measured, both directions):

- Spawning threads per frame (`std::thread::scope`) measured **0.30×** at
  640×480 — spawn cost exceeds the walk. Rejected.
- The persistent pool looked fine on the VM (1.03–1.92× at 640×480) because
  back-to-back probe iterations kept it hot. **On the Mac it regressed**:
  with a 16K-pixel threshold every title/cage frame paid 4–6 pool wake/joins
  and `END STEP + PRESENT` went ~3–5 ms → 10–27 ms (title), later rooms to
  12–20 sim/s. A 30 Hz frame goes cold between presents. Retuned to ≥1M px;
  post-retune Mac log: title present ~3.3 ms recovered, cage serial ~11 ms
  (715K px < gate), no leak.
- Load-time compaction stays parallel (per *distinct* payload, results
  installed into every sharing bitmap afterwards).

**Research implication:** any threading proposal must model *cold-pool wakeup
at 33 ms cadence*, not steady-state throughput. Thread-per-frame, spin-wait
pools, and lowered thresholds are all pre-refuted at these surface sizes.

### 4.8 Current measured shape (where the remaining time/RAM is)

VM release, `bench_phases` on the real cage (Recording renderer — draw events
counted, no pixels touched; ratios only): 5.51 ms/frame total = step 1,644 µs
(30.8%) · draw-event dispatch 1,342 µs (25.1%) · collision 1,034 µs (19.4%) ·
motion+boundary 717 µs (13.4%) · begin-step 203 µs · input 193 µs · alarms
56 µs · end+present (Recording-only) 154 µs. **The step cost is real GML
execution, not parse/clone churn** (parse and action-list caches verified
already-present; no churn left to remove there). Mac field shape (with HUD):
title `END STEP + PRESENT` ~3.3 ms; cage ~11 ms serial. `bench_synth` gate:
10,474 B/frame (steady state 80 B/frame).

RAM shape (tree pre-touch, §4.5): sounds 34.0 MB eager is now the largest
single block; sprites 6.9 MB lazy / 43.6 MB compact-touched; backgrounds
4.4/30.1 MB; masks 2.9 MB. Original exe measured by the user on Windows:
**489 MB** RSS. Mac port pre-optimisation was ~570–598 MB; target is at/below
the original's 489 MB with the shapes above already achieved on the VM —
Mac re-measurement of the current tree is still outstanding (§9).

---

## 5. Things that look right but are wrong here (read before recommending)

> **Canonical rejection ledger: `docs/optimization-rejected.md`.** Every rejected/regressive/nonsense idea with its measured number lives there (passes 19–23 + deep-research verification + this section's ancestors). Read it before proposing anything; cite it instead of re-stating verdicts. New rejections from future passes are appended there. The subsections below remain as the narrative explanations.


### 5.1 "Just use GPU blending / a standard alpha blend"

Hardware unorm8 blending rounds at the store; the CPU path floors
`(s*a + d*ia)/255`. A fixed-function `ALPHA_BLENDING` drifts bytes. The wgpu
parity renderer proves the workaround (sample a copy of the target, blend in
shader with integer maths, write the CPU's byte) — any GPU-renderer proposal
(A1, §6) must preserve exact bytes this way or equivalent, and prove it with
`gpu_parity`. Same warning for "fast divide by 255" tricks: acceptable only
with a proof over all 256×256 input pairs (and the tint/alpha-scale products
that precede it).

### 5.2 "Thread the rasteriser / lower the parallel thresholds"

Refuted by measurement (§4.7). At 640×480 a 30 Hz frame is cold-pool-bound;
the VM's hot-pool ratios do not transfer to the Mac. The one door left open
is research on *wakeup-cost-aware* scheduling (see Q7) — measured on Mac,
gated ≥1M px until then.

### 5.3 "Zero the RGB under alpha=0 to compress better"

59.4% of sprite pixels have alpha 0 (8,930,826 px), so zeroing their RGB
shrinks payloads — but it is **not byte-lossless**: additive blending reads
the stored RGB under transparent pixels, so the decoded `Game` would differ.
Rejected for extraction. (In-RAM-only variants would need a proof that no
additive/read path can observe the difference — the burden of proof is on
the proposal; note sprites are drawn with both Normal and Add blends.)

### 5.4 "Partial/dirty uploads will save the present"

Measured on the real cage (`bench_rows`, 300 frames): **267.9 of 550 rows
(48.7%) differ every frame** (scrolling room, repainted tiles, moving HUD).
Dirty-row conversion costs 529.2 µs vs 475.1 µs full (**+11.4% CPU**). A2
only pays if the *upload* itself can be skipped/partial — which needs a
custom presenter (A5) since minifb has no region API. Any damage-tracking
proposal must start from the 48.7% number, not from a sparse-HUD assumption.
Relatedly, word-mask BGRA→0RGB conversion was measured wash-to-loss twice
(392.1 vs 445.4 µs one run, 416.7 vs 414.1 µs the next; kernels harness:
352.3 µs byte-wise vs 379.8 µs u32-mask at 640×480) — the byte planes are
bandwidth-bound. u128 fill widening was slower (271.4 vs 356.6 µs at cage
size). Both kernels are settled; do not re-propose widened ALU forms without
a bandwidth argument.

### 5.5 Smaller pre-refuted items (each measured)

- Lazy tree sounds: sounds are 34.0 MB eager, but the tree stores them
  zlib-9 (~33 MB for the MP3s), so lazy storage saves only ~1 MB resident —
  mostly load-inflate CPU — against `Entry.bytes` API churn. Deferred.
- Moving `Game.objects[*].events` into the shared cache at assemble time:
  low-single-digit MB against broad breakage (tree writer + many tests read
  `ObjectDef.events`). Deferred.
- Per-frame `std::thread::scope`: 0.30× (title) / 0.58× (cage). Rejected.
- Compressing resident textures (PNG/BC per-draw/per-upload decode): decode
  cost exceeds the RAM saved at this data size; `Arc` sharing + pass-18
  compact form already took the win.
- LRU texture eviction on top of lazy/compact storage: rebuild is cheap
  (shared `Arc`s); fill-on-demand is the part that pays, and it exists.
- Caching whole frames: superseded by A3 skip-present + (future) A5 presenter.
- 16-bit surface: needs a custom presenter plus a conversion to save
  bandwidth this resolution does not spend.
- Deleting `Game`'s sprite pixels after building textures: would break
  `mkdata` probes and decode-parity tests that read `game.sprites`.

---

## 6. Open backlog (the legitimate frontier — research here)

From `docs/optimization-backlog.md`; effort S/M/L, risk = parity risk.

| ID | Item | Expected effect | Effort | Risk |
|---|---|---|---|---|
| A1 | GPU scene renderer: upload atlas once, draw the `Op` list as instanced quads into the drawable; removes CPU blit loop, BGRA→0RGB conversion, 1.17 MB upload, `replaceRegion` | Upload → 0, CPU blit gone | L | high |
| A2 | Dirty-rectangle upload (only viable **with** A5's presenter; see §5.4) | Upload ∝ damaged rows (≤51% traffic cut in cage) | L | medium |
| A4-opt2 | 0RGB-native render target (`Vec<u32>` canvas) so blitters write surface format directly; removes the conversion pass and one 1.17 MB buffer | −1 conversion/frame, −1.17 MB RAM | M | medium |
| A5 | One resizable window/presenter for the process (vendored minifb or `winit`+Metal/wgpu surface; `winit` already builds here) | Kills per-room MTKView/display-link churn, enables A2/A6 | M | medium |
| A6 | Presenter micro-costs: `presentsWithTransaction=NO`, `framebufferOnly=YES`, present from mapped drawable, RGBA/565 upload | Small; bundle with A5 | S | low |
| A7 | Mobile: compose directly in surface format over softbuffer's `&mut [u32]` (mobile already writes into the mapped buffer; remaining win is removing the BGRA canvas + conversion, i.e. A4-opt2 shared) | −1 copy/frame mobile | M | low |
| C9 | Mobile: stream music (decoder thread → ring buffer) instead of decode-whole-track resident (~10.6 MB/min of BGM) | ~10 MB/min freed | M | low |
| D10 | Full variable-name interning to numeric ids (runner layout: <10000 builtin, ≥10000 user, ≥100000 global), incl. D23 remainder (id-keyed instance vars) | VM hot path stops string hashing/comparing | L | medium |
| — | `blit_part_ext` dense path (untinted branch still per-pixel `tex.pixel()`; unprobed this round) | Tile/bar-shaped draws | S | low |
| — | Text partial-coverage per-pixel blend (B8 remainder) | Text-heavy frames | S | low |

A1 specifics already established: the blend must stay the CPU's flooring
integer source-over, done in-shader against a sampled copy of the target (the
`wgpu_renderer` proof); keep `FrameRenderer` as the reference oracle; make the
target the drawable so read-back disappears. A1 is the largest single GPU win
available and the largest risk — research should focus on how others have
shipped *byte-exact* 2D sprite batching on Metal/wgpu (instancing limits,
atlas-free multi-texture draws vs one-atlas upload, partial redraw of the
prev-target copy per quad vs full-target copy, `MTKView` drawable as wgpu
surface texture, synchronization on macOS draw-on-demand).

**Research questions for the web pass** (cite sources; separate "proven
elsewhere" from "plausible"):

- **Q1 (A1, highest value).** Byte-exact GPU alpha blending at 2D-sprite scale:
  how do production Rust/wgpu or Metal 2D engines (e.g. retrospectives on
  `wgpu` batching, Bevy sprite rendering, `ferroust`/`ggez`/`quad-snd` lineage)
  handle integer-exact source-over? Costs/benefits of: (a) blend-against-prev-
  target-copy per quad, (b) one full prev-target copy per frame + direct writes,
  (c) render-to-texture then single blit, (d) premultiplied pipeline with exact
  rounding corrections. What breaks on macOS/Metal specifically?
- **Q2 (A5/A6/A2).** Owning the presenter: `winit` + `wgpu` surface on macOS —
  resize/draw-on-demand semantics vs minifb's paused `MTKView`; `replaceRegion`
  partial updates from `IOSurface`/drawable textures; `presentsWithTransaction`
  and `framebufferOnly` effects measured by others; `CADisplayLink` avoidance
  for paused/on-demand views; ProMotion 120 Hz pitfalls.
- **Q3 (rasteriser CPU).** Exact-integer alpha blending without division:
  SWAR/NEON/AVX2 formulations that are *provably* identical to flooring
  `/255` for all inputs (including scale-by-tint products), published proofs
  or exhaustive-test methodologies; portable-SIMD (`std::simd`/nightly status,
  `wide` crate) vs compiler autovectorisation of `chunks_exact` loops; lookup-
  table approaches (per-alpha-row tables, 64K-entry premultiply tables) and
  their cache behaviour at 307K px/frame. Bandwidth-bound loops (§5.4) need a
  traffic argument, not an ALU argument.
- **Q4 (A4/A7).** Surface-format-native canvases: writing BGRA blits into a
  0RGB `u32` target (byte-order tricks, `u32::from_le_bytes` views), zero-copy
  softbuffer composition, and whether `Vec<u32>` canvases hurt the palette-row
  expansion path. Any published numbers for minifb/softbuffer present costs?
- **Q5 (VM/interpreter).** Compiling GML to bytecode/a register VM vs the
  current tree-walking interpreter with memoised parses: what do other
  embeddable-language Rust VMs gain from (a) name interning to `u32` ids,
  (b) threaded-code dispatch, (c) scope pooling — and what are the save-format
  / diagnostics obligations (the name table must be process-wide and stable;
  `game_save` output is compared byte-for-byte, `show_debug_message` needs
  names back)? Effort L risk medium is the standing assessment — research
  should confirm or shrink it.
- **Q6 (RAM/lossless).** Further *strictly lossless* in-RAM pixel recodings
  beyond pass 18 (border-crop + ≤256-colour palette): row RLE, per-frame delta
  vs a sibling frame, dictionary-across-frames (duplicates already share;
  near-duplicates don't), zstd with a frames dictionary, indexed+plane-split
  encodings. Constraints: expansion must be exact (§5.3 — RGB under alpha=0
  is data), decode-on-touch cost lands in the draw loop, and on-disk format
  changes require tree regeneration + `extract_tree --verify`. Image-codec
  research must respect the earlier probe: PNG filtering lost to raw zlib-9
  by 24% on this data; palette-on-disk saves only 366,613 B.
- **Q7 (threading).** Scheduling models for *cold* 33 ms-cadence bursts:
  thread-parking/spin-down policies in rayon/folly-style pools, depth-first
  work-stealing with idle sleep, dedicated present-band threads with
  futex/condvar handoff — published wakeup latencies on Apple Silicon, and
  whether any scheme beats "serial below X px" for 1.17 MB tasks. Must beat
  the pass-19 Mac regression numbers, not VM ratios.
- **Q8 (audio).** Streaming decode for looping MP3 BGM in Rust (`symphonia`
  streaming sources, ring-buffer refill from a decoder thread), loop-point
  exactness, and memory accounting vs the current decode-cache (mobile) /
  rodio incremental decode (desktop). Sounds conclusion to respect: lazy
  *storage* of tree MP3s saves ~1 MB (§5.5) — streaming *decode* is the C9
  question, a different one.
- **Q9 (load/boot).** Parallel decode/inflate pipelines for container-of-blobs
  formats; `mmap` + `madvise` (WILLNEED/DONTNEED, `MAP_POPULATE` trade-offs)
  for lazily-inflated blobs and RSS accounting illusions (file cache vs
  resident); whether demand-inflation thresholds should differ for rarely-
  touched rooms. Boot is load-bound (~2 s Mac shape) and was unchanged by
  optimisation rounds; gains here must be measured end-to-end.
- **Q10 (compiler/profile).** Release-profile levers with published effect
  sizes on allocation-heavy Rust: LTO/codegen-units, PGO (requires a
  representative workload — the cage `--headless` run), `target-cpu` risks for
  a redistributable binary, panic=abort implications for a game loop, custom
  allocators (mimalloc/jemalloc) measured honestly (steady-state allocation
  is already 80 B/frame; allocator research must target load/room-change
  bursts, not the frame loop).
- **Q11 (collision/masks).** Word-parallel precise-mask tests on 1-bit rows
  (shift-and-mask across two sprite row-words), sweep-and-prune vs the current
  128px uniform grid at ~615 instances, and bitset pair-tables — only where a
  published win beats the measured shape (collision is 19.4% of cage frame;
  step+DRAW dispatch is bigger).
- **Q12 (present skipping).** Incremental fingerprinting during rasterisation
  (hash rows as they are written instead of a separate 0.38 ms pass), per-row
  hashes feeding damage lists, and hash-choice literature (FxHash/ahash-class
  speeds at 1.17 MB). Note cage frames are 0% unchanged — fingerprint cost is
  pure overhead there; research must price the *always-changed* case.

Also in scope, lower priority: the mobile tick's `ControlFlow::Poll` busy-spin
between frames (power/battery, not CPU/GPU/RAM per se — flag it, don't
prioritise it); font-atlas coverage pre-scaling; `blit_part_ext` dense path
and text partial-coverage (both listed in §6, small and parity-safe).

---

## 7. Rejected list (explicit — "considered, do not re-propose without new evidence")

> Full measured ledger (including passes 21–23 rejections not in this snapshot): `docs/optimization-rejected.md` §7. This snapshot is retained for the research prompt's self-containedness; the ledger wins on any conflict.


Quantified in §4–§5; collected here for the researcher's checklist:

- Interpolate rendering to 60 Hz (breaks strict parity).
- Threading the rasteriser unconditionally / lowering any ≥1M-pixel gate;
  per-frame `std::thread::scope` (0.30×/0.58× measured).
- Word-mask/u64-pair present conversion (wash-to-loss, twice measured);
  u128 fill widening (slower at cage size).
- Dirty-row-only conversion as a CPU saving (+11.4%); damage upload without
  a custom presenter (minifb has no region API; cage rows 48.7% changed).
- Fixed-function/hard
...[truncated 1109 chars]ware `ALPHA_BLENDING` for the scene blend (unorm8 rounding drifts from the
  CPU's flooring integer maths).
- Transparent-pixel RGB zeroing for compression (not byte-lossless; additive
  blending reads RGB under alpha=0).
- PNG-filtered on-disk pixel storage (24% worse than raw zlib-9 here);
  palette-on-disk as a size play (saves only 366,613 B).
- Lazy tree sounds as a RAM play (~1 MB ceiling; mostly load-inflate CPU).
- Resident-texture PNG/BC compression with per-draw decode; LRU eviction on
  top of fill-on-demand + shared `Arc`s.
- Whole-frame caching as a strategy (superseded by skip-present/A3).
- 16-bit surface upload without a custom presenter.
- Deleting `Game`'s sprite pixels post-texture-build (breaks probes/tests).
- Interpolating/60 Hz rendering; capping audio voices by name (GameMaker
  overlays; a cap changes audible behaviour).
- Optimising `twin/` (the C parity oracle mirrors the original binary's
  memory semantics by design) or the wgpu parity harness's per-quad readback
  (deliberate test independence; not on the runtime path).
- "Fixing" the deliberate input-table clones in `frame()` by `take`-ing them
  (breaks the mouse-release edge — see §4.3).

---

## 8. How anything proposed gets verified here (gates)

The project's standing rules — research recommendations should say how each
idea would survive these, not just that it is fast elsewhere:

- **Frame fingerprints / `gpu_parity`** must stay byte-identical (gmgfx suites:
  draw, clipping, gpu_parity, text_align, fonts, tiled, draw_order, oracle,
  scene, smoke).
- **`extract_tree --verify`** deep-equality between tree-loaded and exe-loaded
  `Game` (every sprite frame's bytes, every mask pixel, every action, sound
  header/audio byte) for any format/storage change.
- **Decode parity** (`decode_parity` 5/5) and the gmrt suites (frame 31,
  collision 25, world 25, events 17) must stay green; debug-output alloc
  gates: `bench_synth` 10,474 B/frame, `bench_events` 11 B/dispatch, gmvm
  `bench_frames` 789 B/call.
- **Benchmark shape:** release builds; interleaved A/B for wall-clock claims;
  VM numbers labelled as ratios (throttled host); Mac numbers only from a Mac
  run (`packaging/MonkeyStory.app/Contents/MacOS/monkeystory --debug`), and
  `--debug` absolutes are contention-inflated when other background work runs
  — compare shapes/relative movement. Wine numbers, if any, must be labelled
  Wine/llvmpipe-inflated, never native Windows.
- Test suites that touch real-game fixtures need `MONKEYSTORY_EXE` pointing
  at a real exe in the same shell (exported), or fixture tests panic at the
  loader (pre-existing environment requirement, not a code bug).

Current state to tell the researcher: HEAD is the pass-20 commit (`485e311`,
not pushed); pass 21 (tile run-copy `draw.rs` + A3 skip-present `main.rs` +
docs + two kept probe examples `bench_blit_part.rs`/`bench_unchanged.rs`) is
implemented and gate-green but **uncommitted**, awaiting review and a Mac
rebuild/re-measure. Full-suite fixture tests on the dev VM are spot-checked,
not complete (VM throttling); a full Mac-side suite run is outstanding.

---

## 9. Open unknowns the research may address (no local data exists)

- **Mac-side current cost split.** Pass 19/20/21 Mac figures are single-log
  shapes under unknown background load. A clean Mac baseline (title idle
  present with HUD off; cage `END STEP + PRESENT` vs the pass-20 ~11 ms and
  title ~3.3 ms) is the reference any A1/A5 proposal will be judged against.
  Research citing vendor/Apple-Silicon present-cost numbers is welcome here.
- **Android tree-in-APK path** on a real device (unverified); C9 streaming
  music memory on-device.
- **iOS link** (needs Xcode's iPhoneOS SDK; `cargo check` passes).
- Whether `present()` partitioning or the step/draw dispatch has a known
  better algorithm shape (sort-free draw-plan ordering, radix/threshold
  hybrids) at 615 instances × ~2,000 ops — step is 30.8% and draw dispatch
  25.1% of cage frame (§4.8), collision 19.4%.

---

## 10. Paste-ready research prompt

> Research further CPU, GPU-presentation, and RAM optimisations for a Rust
> 2D pixel-game reimplementation with these properties — then rank findings
> by expected effect divided by parity risk, citing sources for every claim:
>
> **Program.** A 1:1 parity port (Rust, Cargo workspace) of a GameMaker 8.1
> game (`MonkeyStoryv400.exe`, 52 MB). The engine semantics are
> reimplemented; the game's own GML/DnD actions and data are executed/loaded
> verbatim. Simulation is a **strict 30 Hz, sequential, deterministic**
> step — no interpolation, no render-rate decoupling is permitted.
> **Sprites are individual images, not atlases** (907 sprite slots, 3,274
> frames, ~90 MB raw RGBA; backgrounds 152 images, ~33 MB). Rooms are
> tile-based; the benchmark room has ~615 instances, ~1,800 tiles, a
> 640×550 view.
>
> **Rendering today.** CPU software rasteriser (BGRA canvas), integer
> source-over blending with flooring `/255` (additive mode saturates), then
> BGRA→0RGB conversion (1.17 MB/frame at 640×480) and a whole-surface upload
> to a **paused** `MTKView` via minifb 0.28 (one upload + one draw per
> produced frame; mobile uses softbuffer mapped memory). There is a wgpu
> **parity-oracle** renderer (tests only) that blends in-shader against a
> copy of the target to stay byte-exact — fixed-function alpha blending
> drifts and is unacceptable. Per-frame parallelism exists but is gated to
> ≥1M-pixel surfaces: lowering thresholds regressed the real Mac build
> (cold thread-pool wakeup at 33 ms cadence); serial wins only at normal
> sizes. Any threading idea must price cold-pool wakeup on Apple Silicon.
>
> **Data.** The exe's payloads are extracted to a clean tree
> (`index.bin` + zlib-9 `records.bin` + content-addressed zlib-9 blobs,
> 86.6% of exe size; duplicate frames/sounds stored once). In RAM, bitmaps
> use a strictly-lossless compact form (all-zero-border crop + optional
> 8-bit palette ≤256 colours) and lazy compressed storage on the tree path.
> 59.4% of sprite pixels have alpha=0 and their RGB is **data** (additive
> blending reads it) — zeroing it is not byte-lossless and was rejected.
> Sounds: 44 distinct, ~34 MB, mostly 16 already-lossy MP3s.
>
> **Already done (do not re-propose; rebut only with new measurements):**
> paused-MTKView single-draw presenting; modal-loop input pumping instead
> of surface re-staging; ~35 MB/s whole-surface upload at 30 Hz; A3
> skip-present for unchanged frames (title 99.7% unchanged, busy room 0%);
> duplicate clear-fill removal; `Arc`-sharing of all decoded assets
> (peak RSS 704 MB → ~220 MB headless; original exe 489 MB on Windows);
> borrowed-walk load (load peak −99.8%); dedup of identical payloads;
> 1-bit collision masks (2.9 MB); opaque-run row copies in blitters;
> single-pass tiled backgrounds; word-wide fills; column-table scaled
> sampling; shared per-(object,event) action lists (dispatch 6,428 B →
> 11 B); 128px-grid collision with bitset dedup; pooled interpreter scopes;
> memoised GML parses; zero-copy sound playback; band-parallel present
> only above 1M px. **Measured and rejected:** dirty-row-only conversion
> (+11.4%; 48.7% of busy-room rows change every frame), word-mask/u128
> kernel widenings (bandwidth-bound; wash-to-loss), PNG filtering on disk
> (24% worse than zlib-9), lazy tree sounds (~1 MB saving), threading below
> 1M px, hardware alpha blending, 16-bit surfaces without a custom
> presenter, whole-frame caching.
>
> **Hard constraints.** (1) Byte-identical frames — every drawing change
> must keep pixel fingerprints equal to the CPU reference; "close" blending
> or sampling is wrong. (2) Lossless data — decoded assets byte-identical
> to the exe. (3) No ≥1M-pixel parallel gate lowered without Mac evidence.
> (4) Honest measurement — label VM/dev numbers as ratios, never absolute
> ms from an overloaded host.
>
> **Open frontier to research.** (A1) A GPU scene renderer: upload textures
> once, draw the op list as instanced quads into the drawable, byte-exact
> integer blending in-shader (prev-target copy vs per-frame copy vs
> render-to-texture; Metal/wgpu specifics; `MTKView` drawable as surface).
> (A5/A6/A2) Owning the presenter (`winit`+wgpu surface vs vendored minifb):
> draw-on-demand semantics, partial `replaceRegion` uploads, ProMotion
> pitfalls, `presentsWithTransaction`/`framebufferOnly`. (A4/A7) A
> surface-format-native (0RGB `u32`) canvas removing the conversion pass.
> (Q3) Provably-exact division-free `/255` blending (SWAR/NEON/AVX2 proofs,
> LUTs) and portable-SIMD status in Rust — with a bandwidth (not ALU)
> argument. (D10) Full variable-name interning for a tree-walking GML
> interpreter: published gains, save-format/diagnostic obligations.
> (Q6) Further strictly-lossless in-RAM pixel recodings (row RLE, sibling-
> frame deltas, cross-frame dictionaries, zstd+dict) with exact expansion
> and draw-loop decode costs. (Q7) Cold-pool scheduling at 33 ms cadence
> on Apple Silicon that beats "serial below 1M px". (Q8) Streaming MP3
> decode for looping BGM (symphonia) with exact loop points. (Q9/Q10)
> mmap/madvise for lazy blobs; PGO/LTO/allocator levers for load and
> room-change bursts (steady-state per-frame allocation is already
> ~80 B). (Q11/Q12) Word-parallel mask tests vs a 128px grid; incremental
> frame fingerprinting priced on the always-changed case.
>
> **Output format.** For each candidate: (i) technique and source(s) with
> URLs, (ii) why it fits or fails the constraints above, (iii) expected
> effect size at 640×480/30 Hz/615 instances with the arithmetic shown,
> (iv) effort (S/M/L) and parity risk, (v) the exact local experiment that
> would confirm or refute it (harness, rooms, gate). Explicitly flag any
> idea that collides with the rejected list. Separate "proven in
> production elsewhere" from "plausible"; no invented figures.
