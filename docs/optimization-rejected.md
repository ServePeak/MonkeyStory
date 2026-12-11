# Optimisation ledger: everything tried, rejected, regressive, or nonsense

**Canonical record.** Every optimisation idea that was measured and rejected,
measured and kept only as a probe non-goal, or is wrong for this codebase by
construction — with the number that killed it. **`docs/web-research-handoff.md`
must cite this file instead of re-stating these verdicts, and every new
handoff must link here.** If a proposal below sounds new, it is not: find its
entry, read the number, and either rebut the measurement with new hardware
evidence or drop the idea.

Scope note: this ledger covers **rejections**. What shipped lives in
`docs/performance.md` (inventory) and `docs/optimization-results.md`
(per-pass evidence). `docs/optimization-backlog.md` still holds open items
(A1/A5/A2-with-presenter/C9/D10/bytecode/blobs.pack/jemalloc/LTO-PGO…) and
short sketches of shipped items; §G there ("Considered, not recommended") is
the pre-ledger ancestor of this file — this file supersedes it and adds every
measured rejection from passes 19–23 plus the deep-research report. Numbers
are VM release (Linux x86, throttled cgroup, load avg 26–32) unless labelled
Mac/Windows; VM absolutes are ratios under load, never Mac ms.

Verdicts: **REJECTED** = measured worse / no-gain, do not re-propose without
new evidence. **REFUTED** = the premise is false for this game (e.g. hardware
blend rounding). **NO-GO** = probe found nothing to gain (ceiling ≈ 0).
**DEFERRED** = real but blocked on hardware/device evidence not yet available.
**NONSENSE** = wrong for this codebase by construction (breaks parity,
determinism, or measures something that does not exist).

---

## 1. Presentation / present path

| Idea | Verdict | Evidence (the number that killed it) |
|---|---|---|
| A2 dirty-row *conversion* (convert only changed rows) | REJECTED (CPU) | `bench_rows` shipped cage, 300 fr: 267.9/550 rows (48.7%) differ every frame; scan+partial-convert 529.2 µs vs 475.1 µs convert-all = **+11.4%**. Any resubmission starts from 48.7%, not a sparse-HUD assumption. |
| A2 dirty-rect *upload* without a custom presenter | REJECTED | minifb 0.28 has no region API (`update_with_buffer` whole-buffer; `drawInMTKView` full `replaceRegion`). Only viable inside A5's presenter; even then only host-side bytes are saved on a 48.7%-changed frame. |
| A3-style skip-present *and* fingerprint on the same frame twice | NONSENSE (composition) | Pass 23 pre-raster skip elides the raster; A3 elides the upload. Both may engage on idle title — that is composition, not duplication. Do not "dedupe" them; the fingerprint is the only thing that proves the canvas is unchanged. |
| Word-mask BGRA→0RGB conversion (`b\|g<<8\|r<<16` mask trick) | REJECTED ×3 | Pass 20: 501.0 µs byte vs 557.5 µs u32-mask (640×480), 1080.5 vs 1047.5 (1300×550) — wash/loss. Pass 21 rerun: 352.3 vs 379.8 µs (640×480), 1148.9 vs 1355.1 (1300×550) — slower. Byte planes are bandwidth-bound; settled permanently. |
| u64-pair conversion | REJECTED | Pass 20: 599.7/1235.7 µs vs 501.0/1080.5 µs byte-wise. Slower twice. |
| u128 fill widening (`Canvas::fill_gm_colour` 128-bit stores) | REJECTED ×2 | Pass 20: 113.7 µs current vs 141.0/161.9 µs widened (640×480); 381.1 vs 564.9/475.9 µs (1300×550). Pass 21: 271.4 vs 356.6 µs at cage size. Bandwidth-bound. |
| Lowering any ≥1M-pixel parallel gate | REJECTED (refuted on Mac) | Pass 19 Mac regression: cold-pool wakeup cost at 640×480/550 makes banded paths slower than serial at room sizes. Gates stay ≥1M px (ops also ≥64). Raising the gate is the only allowed direction, and only with Mac evidence. |
| Per-frame `std::thread::scope` spawn (thread-per-frame) | REJECTED | Fresh-scope replay measured 0.30× (title) / 0.58× (cage) vs serial. Persistent rayon pool is the only threading mechanism; per-frame spawns never ship. |
| 16-bit (565) surface upload | REJECTED | Needs converter + custom presenter to save bandwidth this resolution does not spend. Revisit only if full-screen high-DPI without A1. |
| RGBA/565 upload as a bandwidth play (A6 first bullet) | REJECTED | Same as above: adds a conversion unless the canvas is already 565; 640×480×30 Hz ≈ 35 MB/s is not the bottleneck. |
| Caching whole frames as a strategy | SUPERSEDED | Memory for pixels already on screen; superseded by A3 skip-present (pass 21) + pre-raster skip (pass 23) + A5 presenter when it exists. |
| Set `presentsWithTransaction`/`framebufferOnly` (A6) | SHIPPED pass 23, unverified | cfg(macos), implemented with selector guard + log line; cannot typecheck on Linux. First Mac build is the check. Not a rejection — listed so nobody "rediscovers" it. |

Related shipped items that make old proposals moot: duplicate clear-fill
removal (pass 20, `frame_presented` guard); A3 skip-present (pass 21);
pre-raster skip (pass 23 — signature over final op lists, see
`optimization-results.md` pass 23).

## 2. Rasteriser kernels

| Idea | Verdict | Evidence |
|---|---|---|
| Widened ALU forms generally (u128/u64-pair stores, mask tricks) | REJECTED | All kernel widenings measured slower at 640×480 and 1300×550 across passes 20–21 (see §1 rows). The planes are memory-bandwidth-bound; wider ALU cannot help. Do not re-propose a widened form without a bandwidth argument. |
| `blit_part` run-length extension beyond dense-Normal | REJECTED as unmeasured | Pass 20: dense opaque path already copies; extension beyond aligned grids needs its own measured bench. Pass 21 shipped the aligned-grid run-copy (15.98→7.81 ms opaque grid, fingerprints identical); unaligned/offset grids were noise-dominated (4.85 ms base; 3.98 clean-run, 5.74 noisy-run) — claim aligned tiles only. |
| f64 tint paths (`trunc(c*t/255.0)`) | REPLACED (pass 22) | Verified identical to integer `//255` for all 65,536 pairs; replaced by exact `div255`. Not faster-claimed; simplification only. |
| Blinn-style rounding divide-by-255 (`(x+128+((x+128)>>8))>>8` etc.) | REFUTED | Python exhaustive: 32,385/65,026 mismatches vs flooring divide. The CPU blend floors `(s*a + d*ia)/255`; any rounding variant drifts bytes. Only `(x+1+(x>>8))>>8` is exact (0..65534; sentinel 65535 differs but is unreachable: products ≤ 25×255=65025). |
| Hardware fixed-function `ALPHA_BLENDING` (wgpu/Metal) | REFUTED | Hardware unorm8 blending rounds at the store; sampled divergence from the CPU flooring path ≈49.8% (report 48.67%). The wgpu parity renderer blends in-shader against a sampled target copy and writes the CPU byte. A1 must use that technique or equivalent — proven by `gpu_parity`. |
| premultiplied-alpha GPU pipeline | REFUTED | Same rounding proof: premultiplication changes store semantics vs the CPU's integer source-over. |
| Dual-source blending | REFUTED/not applicable | Requires the same store-rounding the CPU path cannot match; no GPU path may change bytes. |
| Image interpolation / smoothing-to-60Hz raster tricks | NONSENSE | Strict 30 Hz parity; any smoothing that changes sampled bytes or timing breaks the port's contract. |
| Per-draw LZ4/QOI/Zstd decode of resident textures | REJECTED | Decode-per-draw/per-upload costs more than the RAM saves at this corpus size; `Arc` sharing (C1) + pass-18 compact/lazy storage already took the win. |
| Resampling scaled blits with incremental float steps (B9 reassociation) | MEASURED-SMALL, shipped guarded | B9 shipped with a per-sprite index-parity test; falsely claiming "free reassociation" is the error this row prevents. Keep exact formula where the test disagrees. |

Shipped rasteriser wins (for context, so their neighbourhoods are not
re-opened blindly): opaque-run copies in `blit`/`blit_part` (B1/B2/pass 21),
word-wide `fill_gm_colour` (B4), dense-row fast path (pass 14), glyph loop
(B8), scaled-blit column table (B9), `blit_part_ext` scale-1 delegation +
exact `div255` (pass 22).

## 3. Simulation / VM / collision

| Idea | Verdict | Evidence |
|---|---|---|
| Threading the simulation | NONSENSE | Strict sequential 30 Hz determinism is the port's contract. Only pure/disjoint work parallelises (load-time compaction/inflate, band replay ≥1M px). |
| Interpolate simulation to 60 Hz / render interpolation | NONSENSE | Breaks strict parity. Fingerprints compare per-step frames. |
| D10 full variable-name interning (numeric ids everywhere) | DEFERRED, probe says caches already cover it | Pass 21: caches already cover parse/clone churn; step cost is real GML execution. Pass 23 var-access probe re-confirms: D23 sorted-vec gives read 117.5→69.0 ns (58.7%), write 117.8→63.9 ns (54.3%) — the residual is string-keyed scope lookups, L-effort, needs Mac telemetry first. Do not propose interning as a quick win. |
| Bytecode VM stage 2 (compile GML to bytecode) | DEFERRED | L-effort; blocked on Mac step-disassembly (step is 30.6–30.8% of cage frame but is execution, not lookup). Revisit only with a Mac profile showing dispatch overhead. |
| Inert-object grid skip (Rank 3 companion) | REJECTED (implemented, measured, removed) | 655/957 objects inert but only **3 of 580 cage boxes** inert — near-empty effect. `has_partner` full scan ≈3,995 µs/call-set; first version rebuilt the set per phase (~4 ms/phase). Cached-set version: phase probe 1,112.2 (with) vs 1,322.7 µs (without) — inside VM noise. Skip removed; `CollisionTable::inert_objects()` cache kept as spec only. Probe: `bench_collision_skip.rs`. |
| Word-parallel mask overlap (Rank 3) | SHIPPED adapted + equivalence-proven, no cage claim | Flat bit-stream (NO row padding — the report's row-padded assumption was wrong). `overlaps_bits` fast path only when whole scan rect is inside both arrays; else scalar walk (out-of-edge semantics preserved). bench_phases patched 2,000.4/1,275.2 µs vs baseline 1,112.3/1,360.1 µs — ±40% VM swings, inside noise. No speedup claimed; gain is analytic (64 px/word-AND). |
| Radix sort / SAP grid replacement / depth-bucket draw plan (full) | REJECTED as full-algorithm; cheap version shipped | Report Tier-4 refuted radix/SAP at this scale. Pass 23 shipped the cheap version: encoded-key sort (sort share is real — DRAW 26.1% of cage frame — but the sort itself is ~55–82 µs of 742 items; see §7). A bucketed plan that changes tie-breaking is a parity risk, not an optimisation. |
| `take`-ing input tables in `frame()` instead of cloning | NONSENSE (breaks behaviour) | Deliberate clones: `take` breaks the mouse-release edge detection. The clone is load-bearing. See `performance.md` §3/§4 and pass 3 notes. |
| Caching draw-event answers across frames in `draw_instance` | REJECTED (stale, reverted pass 14) | Answer depends on mutable instance state between frames; cached value went stale. Reverted. Do not re-propose event-answer memoisation without an invalidation proof. |
| Replacing the stable draw-plan sort with anything order-changing | REJECTED | Draw order is parity. Pass 23's encoded key is exact-integerised former comparator (order-equivalence asserted in `probe_sort_key.rs`, 742 items PASS). Any new ordering must prove identical order on the cage corpus first. |
| Parallelising small-room sim phases | REJECTED | Same evidence as §1 gates: cold-pool wakeup at 640×480 room sizes. |

## 4. RAM / storage / codecs

| Idea | Verdict | Evidence |
|---|---|---|
| Palette16 storage variant (256→16-colour frames) | NO-GO (pass 23, 0 B) | `probe_raw_remainder.rs`: post-pass-18 remainder buckets = Raw RGBA 0 B, Compact RGBA rows 0 B, Compact palette 0 B, Lazy unresolved 2,260 payloads (11.35 MB compressed). Tree boot is fully lazy → remainder is empty. The pass-22 "32.4 MB ceiling" was a whole-corpus number including already-compacted fixtures — double-counted. Net on remainder = **0 B**, gate was >10 MB. |
| 8×8 / 4×4 block-dedup storage variants (Rank 13) | NO-GO on same evidence + design cost | Pass-22 whole-corpus ceilings: 8×8 saving 62.2 MB, 4×4 saving 71.6 MB — but those are ceilings over already-compacted data, not the remainder. Per-draw decode of a blocked frame needs a decompressed-row cache in the blitter hot path (unbuilt, unmeasured). Do not cite the 62/71 MB ceilings as available savings. |
| PNG-filtered on-disk pixel storage | REJECTED | Measured 24% worse than raw zlib-9 on this corpus (sprites are individual frames, not spritemaps; filter bytes ≠ savings here). |
| Palette-on-disk as a size play | REJECTED (tiny) | Saves only 366,613 B total on disk. Not worth format churn. |
| Transparent-pixel RGB zeroing for compression | REFUTED (not lossless) | 59.4% of sprite pixels are alpha-0 (8,930,826 px) — but additive blending reads stored RGB under alpha-0, so decoded `Game` would differ byte-wise. Only all-zero `[0,0,0,0]` borders may crop. In-RAM variants carry the burden of proving no additive/read path observes the difference. |
| Resident-texture PNG/BC compression | REJECTED | Per-draw/per-upload decode exceeds RAM saved; `Arc` sharing + compact/lazy already took it. |
| LRU texture eviction on top of fill-on-demand | REJECTED | Fill-on-demand (pass 18 lazy) is the part that pays and it exists; rebuild from shared `Arc`s is cheap (refcount bump). Eviction would only re-copy on revisit. (Backlog §G ancestor; re-confirmed pass 18.) |
| C10 lazy texture materialisation (interior-mutability maps) | DROPPED after measurement | With C1 `Arc` sharing, building all textures costs headers only: 3,274 slots × 4 frames = 412,608 B / 924.6 µs vs 7,296 B / 28.2 µs for 60 slots — saves ~405 KB / ~0.9 ms of boot, does not pay for interior mutability in the draw path. The 121.6 MB it targeted was C1's. |
| Lazy tree sounds (defer sound payloads to first play) | REJECTED (pass 21) | Ceiling ~1 MB resident: MP3 blobs are ~33 MB compressed vs 34.0 MB raw. Mostly load-inflate CPU moved around, plus `Entry.bytes` churn. |
| Moving `Game.objects[*].events` into shared cache at assemble time | REJECTED (pass 21) | Low-single-digit MB saving against broad breakage: tree writer + many tests read `ObjectDef.events` directly. |
| Deleting `Game`'s sprite pixels after texture build | REJECTED | Breaks `mkdata` probes and decode-parity tests that read `game.sprites`. `Arc` sharing keeps both views valid. |
| Cap voices per sound name | NONSENSE (changes game) | GameMaker overlays repeated sounds; a cap changes audible behaviour. A gameplay change, not an optimisation. |
| Per-draw/per-upload decompression of any form (LZ4/QOI/Zstd/PNG) | REJECTED | Report Tier-4 + pass-17/18 evidence: decode cost in hot paths exceeds savings at this data size. Load-time decode to compact/lazy is the shipped shape. |
| `blobs.pack` single-file blob store + `F_RDADVISE` | DEFERRED (Mac profile needed) | Real candidate (2,308 files, 44.36 MB compressed; read-compressed-only 304.3 ms VM) but needs a Mac boot phase profile before format churn. Not rejected on evidence — blocked on evidence. |
| zlib-rs decoder swap (Rank 2) | REJECTED on VM, Mac retest allowed | Full corpus 2,308 blobs (44,360,768 B → 156,397,663 B), outputs bit-identical: miniz_oxide 0.8 was FASTER all 3 trials (203.2/183.4/136.5 MB/s vs flate2 read_to_end 176.1/111.1/69.3, read_exact 122.0/108.3/87.9). Report's WASM-derived 1.8–3× claim does not hold on x86 VM. Could differ on Apple Silicon NEON — retest on Mac before swapping; fetch used a scratch crate (not kept). |
| Boot-time parallel blob pre-inflation (rayon preload) | NO-GO as a boot change (pass 23) | Rayon inflate is ~4× serial (395.1 vs 1,566.3 ms VM) — but the eager leg does not exist at tree boot: sprites/backgrounds are `Lazy`, sounds inflate inside `records.bin` (14.9 ms leg; sound re-inflate 6.1 ms). Parallelising a leg that is not run saves nothing. `probe_boot_phases.rs`. |
| Whole-corpus ceilings cited as savings | METHOD ERROR (pass 22→23 lesson) | Any "ceiling" must be measured on the *post-pass-18 remainder*, not the whole corpus including already-compacted fixtures. Palette16's 32.4 MB and block-dedup's 62.2/71.6 MB ceilings are permanently retired numbers; cite remainders only. |

## 5. Audio / power / platform

| Idea | Verdict | Evidence |
|---|---|---|
| C9 mobile music streaming (decode-on-demand ring buffer) | DEFERRED (no device) | Real ~10 MB/min saving (AAudio path decodes whole track at 44.1 kHz mono f32). Desktop rodio already streams. Needs a real Android device to verify loop points + callback behaviour. Smaller step (D19 cached decode) already shipped. |
| jemalloc / mimalloc global allocator swap | DEFERRED (Mac measure first) | No Mac measurement exists; VM numbers cannot justify an allocator change that affects every allocation site. Measure on Mac first. |
| LTO + PGO profile changes (Rank 1) | DEFERRED (Mac-native A/B) | Report claims 5–20%; VM build-time cost unjustified and profiles are not portable across OSes. Requires Mac-native A/B. Never land a `[profile.release]` change from VM evidence. |
| Capping/pre-mixing the AAudio voice list as a RAM item | NONSENSE (category error) | `audio_mixer::mix` is CPU (`pos % len` per sample per voice), allocates nothing, frees nothing. A chunked-copy CPU fix is legitimate but it is not a RAM item and must not be filed as one. |
| Mobile `ControlFlow::Poll` spin | FIXED pass 22 (not a rejection) | Replaced with `WaitUntil(next_frame)`. Listed so the "burns CPU between frames" observation is never re-filed. |
| NSActivityLatencyCritical-style API (Rank 5) | PARTIAL: QoS shipped, activity API not | `pthread_set_qos_class_self_np(QOS_USER_INTERACTIVE)` shipped (cfg macos, unverified here — first Mac build checks it). The activity-assertion half was not implemented; no evidence it helps a setInterval-paced 30 Hz loop. Do not re-propose without a power measurement. |

## 6. Wrong-by-construction / measures nothing

| Idea | Why it is nonsense here |
|---|---|
| "Optimise the C twin (`twin/`)" | The twin is the parity oracle mirroring the original binary's memory semantics (`mem.c` simulated address space). Making it faster destroys the comparison's meaning without touching what the app runs. |
| "Fix the wgpu parity harness's per-quad allocations" | `GpuRenderer::draw_quad` allocs per call deliberately: sole caller is `tests/gpu_parity.rs`, independence keeps the test honest. Not on the runtime path. A1 replaces its role. |
| "Lower the ≥1M gates a bit" (ratchets) | The gates exist because of a measured Mac regression. Every lowering proposal must bring Mac numbers at the specific room sizes (640×480, 640×550, 1300×550), not VM ratios. |
| VM absolute ms quoted as Mac ms | Method error, repeated across passes. VM = throttled, loaded x86; report ratios/shapes only. Mac `--debug` absolutes are themselves contention-inflated (background apps) — compare shapes, not absolutes, per user guidance. |
| "The exe is the boot path benchmark" (on this box) | No exe exists on the VM (`find / -xdev` empty). Tree (`./gamedata`) is the boot path here. Fixture suites needing `MONKEYSTORY_EXE` stay BLOCKED-labelled — never passed on tree evidence. |
| Summing per-item microbench wins into a frame claim | Method error. Composed effects need an end-to-end A/B (pass-20 binding). E.g. sort-key saving (~10–25 µs) is ~0.3–0.6% of the cage frame — report it as such. |
| Touching LTO/jemalloc/A1/A5/A2/C9/D10/bytecode/`blobs.pack` as drive-by edits | Standing constraint (passes 19–23): each needs its own Mac/device evidence pass. Bundling them into unrelated changes voids their measurements. |

## 7. Pass-indexed rejection log (with probe/trace pointers)

Shipped items are indexed in `optimization-results.md`; this is the rejection
index, in pass order, so a future handoff can see *when* each door closed.

- **Pre-pass-1 (§G backlog, still valid):** 60 Hz interpolation; unconditional
  rasteriser threading; 16-bit surface; deleting Game sprite pixels; voice
  caps; resident PNG/BC; LRU eviction over C10; whole-frame caching; twin
  optimisation; wgpu-harness reuse; AAudio voice-list as RAM; collision-table
  triangle packing (tens of KB, complicates `allows` — skip permanently).
- **Pass 20:** u128 fill widenings (113.7 vs 141.0/161.9 µs; 381.1 vs
  564.9/475.9 µs); u32-mask conversion (501.0 vs 557.5; 1080.5 vs 1047.5 µs —
  wash/loss); u64-pair conversion (599.7/1235.7 µs — slower). Probe kept:
  `bench_kernels.rs` (byte-identical checks). `blit_part` run extension beyond
  dense-Normal rejected as unmeasured.
- **Pass 19 (threading retune):** per-frame `thread::scope` (0.30×/0.58×);
  any ≥1M gate lowering (Mac regression). Load-time parallel compaction kept
  (different regime: one-shot, ≥1M px textures at boot).
- **Pass 21 (five rejected with numbers):** word-mask conversion rerun
  (352.3 vs 379.8 µs @640×480; 1148.9 vs 1355.1 @1300×550); u128 fill
  (356.6 vs 271.4 µs @cage); lazy tree sounds (~1 MB ceiling); assemble-time
  events move (low-single-digit MB, broad breakage); D10 full interning
  (caches cover it; step is execution). Shipped instead: `blit_part` opaque
  runs (aligned grids only claimed), A3 skip-present (desktop only).
- **Pass 22 (deep-research verification, ranks 1–16):** Rank 2 zlib-rs swap
  REJECTED on VM corpus (miniz faster 3/3 trials; scratch crate, not kept);
  Rank 4 xxh3 half REJECTED (1,060.1 vs FNV-word 937.3 µs @640×550 — xxh3
  slower); Rank 3 grid skip REJECTED-then-REMOVED (3/580 inert boxes;
  `bench_collision_skip.rs`); Rank 13 Palette16/block-dedup ceilings
  (32.4/62.2/71.6 MB) measured on whole corpus — **superseded by pass-23
  remainder NO-GO, do not cite**; Rank 14 HW blend/premult/dual-source
  REFUTED (≈49.8% sampled divergence); Tier-4 items (lowering gates, A2 on
  rows, cold mmap+`MADV_WILLNEED` on Darwin, per-draw LZ4/QOI/Zstd, Blinn
  rounding, radix sort/SAP) REFUTED. Shipped: exact `div255`, mask
  word-parallel (no claim), WaitUntil + QoS.
- **2026-12-11 (post-pass-23, map-switch flash):** portal-AOT successor warm-up SHIPPED (§1b) — boundary: successors only, `OnceLock` warm only, no sim mutation; runtime flash unverified on the VM (no GUI), no ms claimed. Windows console-first-launch + Alt-poll fixes and the single-size 32×32 original icon (ICO/ICNS) shipped alongside; PE-verified (RT_ICON sha `71eb1f35…` == original), not GUI-run.
- **Pass 23 (probe-first):** var-access new work NO-GO (D23 done:
  58.7%/54.3%); Palette16 NO-GO (remainder 0 B; `probe_raw_remainder.rs`);
  boot preload-threads NO-GO (leg absent; `probe_boot_phases.rs`); sort-key
  GO-modest (probe_sort_key: 0.68× first run, 0.82–0.87× re-runs, one 1.08×
  outlier — keep labelled); pre-raster skip GO title-only
  (`probe_skip_hash.rs`: title armed 3,539.1→52.4 µs, 299/300 skipped;
  cage 0/300; hash 7.3–12.4 µs ≪10% of saved raster). Two latent bugs found
  by the new test (signature recorded before `ops` → first-frame self-skip;
  fixed by recording at `end()`) — retained as the `draw_order.rs` skip test.

## 1b. Map-switch gray flash / portal-AOT preload (2026-12-11, not a pass)

| Idea | Verdict | Evidence |
|---|---|---|
| Portal-AOT warm-up: resolve destination-room lazy textures on a background thread after entering a room (`preload_room_textures`/`preload_targets` in `crates/monkeystory/src/main.rs`); hide the new/resized Windows window until its first picture is presented | SHIPPED, runtime unverified | Portal links are literal `room_goto` code / placed-object `Action.code` in the room-creation bytecode, so each room's successors are knowable without running the sim; warming only fills the shared `OnceLock`s behind `Texture::resolved_storage()` — no `World`/RNG mutation, drawing byte-identical by construction (fingerprints/`gpu_parity` unaffected). **No ms number is claimed**: the VM has no GUI/Wine-driver/Metal to time a window flash, and pass-23's "boot preload-threads NO-GO" row (§4) already covers the *boot* leg that does not exist — this is the different, per-transition leg. Do not re-propose eager whole-game decode; this warms only successors of the current room. Residuals, stated on purpose: the hide-until-presented stub is a no-op on Linux/X11 (window visible at creation), Wayland `get_position()` is a `(0,0)` stub, and the flash fix is compile/PE-verified only (Windows exe subsystem 2 + `.rsrc` RT_ICON byte-identical to the original PE; Mac Mach-O) until run on real Windows/Mac hardware. |
| Reopening the flash as raw ms on the VM | METHOD ERROR | No GUI on the build VM; any "flash gone in N ms" figure would be invented. Hardware check, not a VM number, closes this row. |

---

## 8. Aug 2026-12-11: idle-skip present must still pump events (cursor follow-up)

A3/pass-23 skip the present on an idle title screen — but minifb refreshes
its cached mouse position and dispatches `WM_SETCURSOR` only inside
`update_with_buffer`/`update`. Skipping both froze the in-game cursor for
up to the 1 s self-heal interval, then it jumped to the real position;
the OS cursor over the title bar used the same stale sample. Fix:
`win.update()` on the skip path (PeekMessage pump only, no buffer upload)
plus a live `GetCursorPos`+`ScreenToClient` read on Windows for the
inside/outside test. Skip economics unchanged (no conversion, no upload);
runtime GUI behaviour unverified on the VM (compile + PE/Mach-O verified,
pending user retest on Windows). Lesson: any future present-skip must keep
an event pump in the skipped iteration.

---

## 8b. 2026-12-11: web port (wasm32) — shipped shell, threads deferred

Spec: `docs/superpowers/specs/2026-12-11-web-port-design.md`; plan:
`docs/superpowers/plans/2026-12-11-web-port.md`. The existing core
(gmrt/gmgfx/mkboot/gmsnd) compiles to `wasm32-unknown-unknown` with
**zero** changes on the spike — the feared feature-gating of wgpu was
not needed (wgpu is unused by the web shell; rayon stubs compile).
New crate `crates/monkeystory-web` mirrors the mobile Scene lifecycle
(enter/handover/step, Bug-5 first-picture compose, synchronous message
overlay, cap-3 rAF accumulator, retained mouse) and presents the CPU
BGRA canvas swizzled to RGBA `putImageData` — no WebGL/wgpu (ledger
refutes HW-blend parity), no threads.

Core seams (small, tested): `mkboot::tree::load_tree_from` (reader
closure; fs delegates; new `tree_mem` test proves byte-identical
rooms/sprites), `gmrt::save::{to_bytes,from_bytes}` + wasm in-memory
file map mirrored to IndexedDB by the page, `Backend::unlock` default
no-op (WebAudio gesture resume), `gmsnd::music` wasm branch (backend
resolves tracks by name — no filesystem write), `gmrt::timing` wasm
no-op (`Instant::now` panics on wasm32 — found by the headless Node
boot test, which also caught `env::temp_dir` in `persistent_data_dir`).

Measured: wasm release build exit 0 (2m22s), bindgen 0.2.129 exit 0,
HTTP serve of all four artefacts 200; Node headless boot with the real
45 MB pack steps 180 frames, 640×480 surface, sampled-nonzero picture
1137/1228. **Not measured:** real-browser runtime (audio devices,
IndexedDB, rAF under load) — no browser on the VM. No ms figures are
claimed for the web build; threads (SharedArrayBuffer+COOP/COEP) are
deferred pending a browser profile, per the design's "polish only if
measured" rule. wasm-bindgen-cli source build fails to link `ring` on
this VM; the prebuilt 0.2.129 musl tarball was used (documented in
`web/README.md`).

---

## 8c. 2026-12-11: Windows ShowCursor counter leaks across window rebuilds

Bug 3 follow-up 2: the title-bar OS cursor showed on the title screen but
vanished over the title bar after pressing Play. Root cause: minifb's
Windows `set_cursor_visibility` is a bare `ShowCursor(bool)` on the
process-global counter, `Drop` never balances it, and this shell calls
`set_cursor_visibility(false)` unconditionally at every window creation
(boot + each `resize_window` rebuild). Boot −1, Play's room change −2;
the poll's single `ShowCursor(TRUE)` reaches −1 < 0, so the title bar
stayed hidden while the tracked state said shown. The title worked only
because one hide balanced one show.

Fix: on Windows, `set_os_cursor_visible` drives `SetCursor` per HWND
(null cursor hidden, IDC_ARROW shown) — no counter to leak. Non-Windows
falls through to minifb (macOS/Linux visibility is a bool, not a
counter). Verified: Windows release build exit 0 (PE machine/subsystem
re-checked), apple-darwin check exit 0; runtime GUI behaviour pending
user retest. Lesson: never mix unconditional counter calls with tracked
state; on Windows use per-handle `SetCursor`.

---

## 9. How to use this file in a handoff

1. Link this file from `docs/web-research-handoff.md` §5/§7 (rejections) —
   do not copy verdicts; point here. §G of `optimization-backlog.md` is the
   ancestor sketch; this file is the measured record.
2. A new proposal matching any row above needs *new hardware evidence*
   (Mac/device measurement that contradicts the cited number), stated up
   front. "The report says 2×" is not evidence (§4 zlib-rs row).
3. Ceilings must be measured on the post-pass-18 remainder (`Lazy`/
   unresolved buckets), never the whole corpus (§4 last row).
4. Every landed rejection from a future pass appends a row here in the same
   commit as the result doc — probe-first (§7 shape), verbatim numbers,
   probe file named.
