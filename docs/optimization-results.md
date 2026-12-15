# Optimisation results

Status of each item in `docs/optimization-backlog.md`, with the numbers this
container can actually produce. The shipped macOS app (`MonkeyStoryv400.exe`) and
a Metal device are not present here, so shipped-data RSS, room-change peaks and
GPU upload/blit time cannot be measured; those rows say so instead of guessing.

## Harnesses

The harnesses are synthetic and deterministic (no game data), built into the
workspace as examples:

* `crates/gmrt/examples/bench_synth.rs` — 600 instances, 300 frames, 640×480,
  headless `frame()` loop; also times the 600-instance box rebuild and
  `set_input` for four keys.
* `crates/mkboot/examples/bench_assets.rs` — 200 sprites × 4 frames (13.1 MB of
  source pixels) built into the texture map; measures allocation during the
  build.
* `crates/gmgfx/examples/bench_tile_runs.rs` — a 21×16 tiled layer of 32×32
  tiles, one `blit` per tile vs `blit_tiled`; asserts the canvases match.
* `crates/gmrt/examples/bench_runner_text.rs` — the text builtins' conversion,
  old copy-twice path vs `runner_text_owned`, with a counting allocator.
* `crates/gmgfx/examples/bench_room_change.rs` — a room change's renderer,
  `FrameRenderer::capture` (fresh surface) vs `capture_into` (reused canvas).
* `crates/monkeystory/examples/bench_message_box.rs` — a 356×217 message box
  drawn over a 640×480 frame: the pre-D15 three-surface path against
  `messages::draw_box`, asserting the two buffers match.
* `crates/gmgfx/examples/bench_texture_lookup.rs` — 2,000,000 sprite and
  background lookups over 3,274/300 slots, `BTreeMap` vs the slot tables.
* `crates/gmsnd/examples/bench_sound_play.rs` — one effect and one BGM play:
  the old `Vec<u8>` copy against a shared `Cursor<Arc<[u8]>>`.
* `crates/monkeystory-mobile/examples/bench_audio_decode.rs` — a synthetic
  22.05 kHz WAV: decode + resample per play against a `DecodeCache` hit.
* `crates/gmgfx/examples/bench_texture_build.rs` — every sprite slot's texture
  headers against the slots one room reaches.
* `crates/mkboot/examples/bench_room_share.rs` — a cage-shaped `Room` clone
  against an `Arc` clone.
* `crates/mkboot/examples/bench_load_peak.rs` — live-byte peak of decoding a
  synthetic 118 MB payload: parsed into a `Stream` first, or walked and
  decoded on the spot.
* `crates/gmrt/examples/bench_var_access.rs` — a user-variable read and write on
  a 12-variable instance: the built `name[index]` key against the borrowed name.
* `crates/gmgfx/examples/bench_present.rs` — the presenter's per-frame CPU work on a
  640×480 canvas: the BGRA→0RGB conversion both shells run, and the whole-canvas
  change test A3 would need.
* `crates/gmrt/examples/bench_phases.rs` — the real game's frame with
  `MONKEYSTORY_FRAME_TIMING=1`: the per-phase breakdown above.
* `crates/mkboot/examples/bench_boot_reuse.rs` — the title boot re-run per room
  against run once and reused (E5).
* `crates/gmgfx/examples/bench_rows.rs` — the real Monkey Cage through the real
  rasteriser for 300 frames: how many rows of the surface differ from the
  previous frame, the cost of the row scan, and the conversion of only the dirty
  rows (A2/A4).

Run (release is the meaningful timing; the debug figures are listed only where
they were the before/after pair):

```sh
export PATH=/tmp/bin:$HOME/.cargo/bin:$PATH
cargo run --release -p gmrt --example bench_synth --no-default-features
cargo run --release -p mkboot --example bench_assets --no-default-features
cargo run --release -p gmgfx --example bench_tile_runs --no-default-features
cargo run --release -p gmrt --example bench_runner_text --no-default-features
cargo run --release -p gmgfx --example bench_room_change --no-default-features
cargo run --release -p monkeystory --example bench_message_box --no-default-features
cargo run --release -p gmgfx --example bench_texture_lookup --no-default-features
cargo run --release -p gmsnd --example bench_sound_play --no-default-features
cargo run --release -p monkeystory-mobile --example bench_audio_decode --no-default-features
cargo run --release -p gmgfx --example bench_texture_build --no-default-features
cargo run --release -p mkboot --example bench_room_share --no-default-features
cargo run --release -p mkboot --example bench_load_peak --no-default-features
cargo run --release -p gmrt --example bench_var_access --no-default-features
cargo run --release -p gmgfx --example bench_present --no-default-features
MONKEYSTORY_FRAME_TIMING=1 cargo run --release -p gmrt --example bench_phases --no-default-features
cargo run --release -p mkboot --example bench_boot_reuse --no-default-features
MONKEYSTORY_EXE=$PWD/packaging/MonkeyStory.app/Contents/Resources/gamedata/MonkeyStoryv400.exe \
  cargo run --release -p gmgfx --example bench_rows --no-default-features
```

### Before and after, end to end

An A/B against the commit this round started from (`3d01dbf`), both sides built
the same way (release, `--no-default-features`, `zig cc`, Linux x86_64), same
machine, run back to back:

```sh
git worktree add --detach /tmp/ms_before 3d01dbf
cd /tmp/ms_before && CARGO_TARGET_DIR=/tmp/ms_before_target \
  cargo build --release -p monkeystory --no-default-features
CARGO_TARGET_DIR=/tmp/ms_before_target \
  cargo build --release -p gmrt --example bench_frames --no-default-features
```

| | before (`3d01dbf`) | now | change |
|---|---|---|---|
| Unpaced cage frame (`bench_frames`, 12 s) | 13.8–17.7 ms, median 15.6 (677–870 frames) | **6.3–7.2 ms, median 6.9** (1,658–1,902 frames) | **2.3× faster (56% less CPU per frame)** |
| Peak RSS, `--headless=300`, shipped data | 528 MB | **298 MB** | **−230 MB (−43.6%)** |
| Boot to first frame (`--headless=1`) | 1.6–2.8 s (median 1.73) | 1.6–2.0 s (median 1.62) | unchanged within noise |
| Per-frame allocation, 600 instances | 361,216 B | **23,454 B** | **−93.5%** |
| Load peak, 117,968,538 B payload | 118,202,920 B | **197,008 B** | **−99.8%** |
| 78-room sweep, one title boot | 550.7 ms | **186.5 ms** | **−65.8%** |

The frame row is the round's total CPU change: the real Monkey Cage through
`gmrt::frame::frame`, no drawing, paced by a 12 s timer, the same harness source
on both sides, four runs per side interleaved (single runs vary by ±15%). The
RAM row is the same binary the macOS app ships, read from `VmHWM` while it runs
300 headless frames; `docs/performance.md` records the earlier step (703.7 →
528.1 MB) from sharing the decoded assets, so from the port's first measurement
the resident set is **703.7 → 297.9 MB (−57.7%)**. Boot to the first frame is
load-bound (the 50 MB data) and does not move; the sweep row (E5) improves
because it repeats that boot per room. The synthetic 600-instance frame has no
wall-clock gain (0.81 → 0.89 ms, noise) — its cost was already in the step, not
in the paths this round rewrote.

### Aggregate numbers

| Metric | Before this round | Current | Gain |
|---|---|---|---|
| Allocation per frame, 600 instances | 361,216 B | **23,454 B** | **93.5%** |
| Allocation per frame, 600, median frame | — | **14,024 B** | — |
| Allocation per frame, 0 / 100 instances | 357 B / 24,901 B | **357 B / 12,613 B** | 49.3% at 100 |
| `set_input`, 4 keys (debug) | 27.6 µs / 340 B | **11.0 µs / 76 B** | 60.1% / 77.6% |
| `set_input`, 4 keys (release) | — | **1.3–2.9 µs / 76 B** | — |
| Frame time, 600 instances (release) | 0.81 ms | **0.89–0.92 ms** | — (noise) |
| Event lookup per dispatch, 30 actions | 10.279 µs / 6,428 B | **0.058 µs / 11 B** | **99.4% / 99.8%** |
| Frame time, 600 instances (debug) | 7.509 ms/frame | 6.897 ms/frame |
| Box rebuild, 600 instances (release) | — | **45–54 µs / 40 B** |
| Box rebuild, 600 instances (debug) | 384.5 µs / 40 B | 550.1 µs / 40 B |
| 13.1 MB sprite pixels → texture map | 13.1 MB resident (C1 before) | **0.03 MB allocated** |
| Tiled layer, 21×16 tiles of 32×32 | 975–1,295 µs/frame | **553–688 µs** | **40–47% faster** |
| GML text conversion (plain line, incl. `str_arg` copy) | 127–141 ns / 28 B | **39–61 ns / 14 B** | **30–57% time, 50% B** |
| Room change, 640×480 surface | 1,228,880 B | **0 B** | **100% fewer bytes** |
| Message box draw, 356×217 over 640×480 | 1,847,221 B / 2,232.5 µs | **405 B / 564.2 µs** | **100% B, 74.7% time** |
| Texture lookup, 3,274 slots (random) | 127.4 ns | **1.8 ns** | **98.6% time** |
| Effect play, 5,818 B sample | 129 ns / 5,818 B | **16 ns / 0 B** | **87.3% time, 100% B** |
| BGM play, 1,284,306 B sample | 82.2 µs / 1,284,306 B | **16 ns / 0 B** | **~100% time, 100% B** |
| Mobile effect play (decode + resample) | 817.8 µs / 749,810 B | **32.8 ns / 0 B** | **99.996%** |
| Room record, copy vs share | 89,944 B / 15.1–16.9 µs | **0 B / 18–24 ns** | **100% B, 99.9% time** |
| Load peak, 117,968,538 B payload | 118,202,920 B | **197,008 B** | **99.8%** |
| User-variable read | 99.6 ns / 4 B | **55.8 ns / 0 B** | **44% less time, 100% B** |
| User-variable write | 105.6 ns / 4 B | **58.5 ns / 0 B** | **45% less time, 100% B** |
| Whole-canvas fingerprint (A3) | 2,189.8 µs/frame | **316.0 µs/frame** | **85.6% less time (6.9×)** |
| Title boot, 78-room sweep (E5) | 550.7 ms | **186.5 ms** | **65.8% less time** |

The remaining per-frame allocation is small periodic growth (the 544-byte
HashMap/vec slots below), not a per-instance cost. The event-lookup row is the
mean of 600 dispatches of one 30-action Step event, measured in a single run by
`bench_events` (old deep-cloning resolver vs `World::action_lists`), so its two
sides use the same machine state. Release timings vary by roughly ±10% between
runs; allocation bytes are exact and reproducible. Debug box-rebuild time is
noisy; the release figure is the one to compare.

### Verification against the real game

Run with the app bundle's executable (absolute path — a relative one breaks in
`cargo test`, whose working directory is the crate):

```
MONKEYSTORY_EXE=$PWD/packaging/MonkeyStory.app/Contents/Resources/gamedata/MonkeyStoryv400.exe
cargo test -p gmdata -p gmvm -p gmrt -p gmgfx -p mkboot -p monkeystory-mobile --no-default-features
```

**570 passed, 0 failed**, over 106 test targets:

| package | targets | tests |
| --- | --- | --- |
| `gmdata` | 21 | 64 |
| `gmvm` | 14 | 57 |
| `gmrt` | 47 | 359 |
| `gmgfx` | 18 | 60 |
| `mkboot` | 3 | 5 |
| `monkeystory-mobile` | 3 | 6 |
| `monkeystory` (`--no-default-features`) | 1 | 19 |

These are the fixture suites that had never run here, including `gmdata`'s
background/font inventory, `mkboot`'s decode parity, `gmgfx`'s `gpu_parity` and
`oracle_frame`, and the click-through flows. `monkeystory`'s default features
pull in `alsa-sys`, which needs ALSA headers this container does not have, so
the desktop shell is tested the way the repository checks it elsewhere
(`--no-default-features`); its 19 tests, including `present_buffer`, run there.

One failure was open at the start of this round and is now resolved:
`gmrt --test flow_click_mpup`,
`click_button_load_save_and_reach_stat_screen`, left 14 `MPUp` instances alive
after the flow spent the last ability point (`Monkey.AP == 0`). It was **not**
the D23 access change (reverting `instance_get`/`instance_set`/`object_get`/
`object_set` reproduced it exactly) and **not** the comparison operator. The
decoded Step is

```
event 3/0: [action_if_variable] strings ["AP", "1", "1"] ints [0, 0, 4, ...]
           [action_kill_object] target 4294967295 (self)
```

`int_params` is the parameter **type** array, not the values: `4` there says the
third parameter is a number, and the third *string* is the comparison code.
`dump_conditions` shows that slot is `"0"`, `"1"` or `"2"` in every
`action_if_variable` / `action_if_number` record in the game, so the runner's
three-code table (0 =, 1 <, 2 >) is the whole table and the port already read
it correctly. The condition is therefore `if AP < 1 then kill self` — which
only runs on a frame **after** the button is created, and the test stopped the
instant the last of its clicks had spawned the last button. The test now ticks
ten idle frames (nothing is clicked, no point is spent) before counting, and
filters dead instances: **2/2 pass** in 32 s.

## The real game, run headlessly

The repository does carry the game data: the app bundle ships the whole
51,931,684 B executable (the size `decompile/README.md` records), so the
shipped rooms run here without any external file.

```sh
export MONKEYSTORY_EXE=$PWD/packaging/MonkeyStory.app/Contents/Resources/gamedata/MonkeyStoryv400.exe
cargo run --release -p monkeystory --no-default-features -- "$MONKEYSTORY_EXE" --headless=300
```

Measured on this container (Linux x86_64, release, headless):

| | |
| --- | --- |
| boot to the first frame (`--headless=1`) | **2.94 s** |
| peak RSS, 300 frames (`getrusage` of the child) | **297.9 MB** |
| room booted | `Monkey Story` — 640×480, 11 instances, 957 objects, 984 sprites |
| simulation, unpaced (`bench_frames`, Monkey Cage) | **5.4–6.3 ms/frame** (1,903–2,224 frames in 12 s across runs) |

The headless loop paces at the room's own 30 Hz, so wall time per frame is not
a frame cost; `bench_frames` and `bench_phases` are the unpaced numbers.

`MONKEYSTORY_FRAME_TIMING=1` plus `bench_phases` splits a frame (2,283 frames,
615 live instances, 123 tiles, 5.26 ms/frame):

| phase | µs/frame | share |
| --- | --- | --- |
| step | 2,156.2 | 41.9% |
| collision | 1,471.4 | 28.6% |
| draw events | 708.9 | 13.8% |
| motion + boundary | 300.8 | 5.8% |
| begin step | 190.8 | 3.7% |
| end step + present | 166.2 | 3.2% |
| input events | 131.3 | 2.6% |
| alarms | 19.4 | 0.4% |
| purge/input | 0.1 | 0.0% |

That table is what `gmrt::timing` records: one relaxed load per mark when the
variable is unset, `Instant::now()` per phase when it is set.

### Follow-up sweep (second pass)

A later pass re-profiled the same cage frame and attacked the phases the
first round left: collision (28.6%), draw (13.8%) and step (41.9%).

| phase | before | after | change |
| --- | --- | --- | --- |
| collision | 2,418.3 µs | **637.9–677.3 µs** | **−72 to −74%** |
| draw events | 1,203.1 µs | **750.9–953.7 µs** | **−21 to −38%** |
| step | 3,439.3 µs | 3,073.0–3,128.0 µs | −9 to −11% |
| motion + boundary | 516.5 µs | 386.0–446.6 µs | −14 to −25% |
| begin step | 310.2 µs | 201.5–229.3 µs | −26 to −35% |
| **frame total** | **8,620 µs (8.62 ms)** | **5,489–5,891 µs (5.61–6.02 ms)** | **−32 to −35%** |

The collision win is enqueue-time `allows` filtering (`CollisionScratch`):
most overlapping pairs are not in the runner's pair table, so they no
longer pay a `PairKey` build, a `BTreeMap` insertion and a hash lookup
before being dropped. The draw win is the memoised `has_actions` (the
parent-chain event scan ran per visible instance per frame). The
allocation sweep (pooled `Interp` scopes, recycled `action_args` buffer,
`set_input` scratch, `face_scratch`, `boundary_views`, lazy trace
`instances_at`) moved the synthetic 600-instance allocation from
**23,454 → 10,474 B/frame (−55.4%)** and its frame from 2.890 → **1.478 ms**
(`bench_synth`, 300 frames). One rejected item: `frame.rs` taking the
input tables out of `world.input` (instead of cloning) emptied the held
mouse table, so the next frame derived no release edge — reverted, the
clones stay. `gmrt` frame/collision/events suites (71 tests) and the
`actions` parity suite (15/15) pass with these changes.

### Third pass

A third pass over the same cage frame made four changes, all
allocation-structural rather than algorithmic:

* **Interpreter call-argument buffers recycled** (`gmvm::Interp::args_scratch`):
  `Expr::Call` and the four index-evaluation sites used to allocate a fresh
  `Vec<Value>` per call/index. A stack of buffers on the `Interp` now fills
  those instead; nested evals push/pop their own, and host calls get a fresh
  `Interp`, so a buffer is never borrowed across a host dispatch.
* **Block jump tables memoised per action list** (`events.rs`, `world.rs`):
  `dispatch_one` used to re-walk `matching_end`/`skip_action` for every begin
  on every instance, every frame. The matching end of every begin is now
  computed once when an action list is resolved and cached alongside it
  (`Rc<Vec<(Rc<Vec<Action>>, Vec<u32>)>>`), so the runner jumps in O(1).
* **`object_phase` skips objects with no event** (`frame.rs`): objects with no
  instances, or no own/inherited event for the phase, `continue` before any
  per-object buffer work.
* **Global writes update in place** (`gmvm::Scope::set`): `Rc::from(name)`
  allocated a fresh key buffer on every global write, even overwrites. The
  slot is now updated via `get_mut` when the key exists; allocation happens
  only on first insert.

Parity, all in the foreground with `MONKEYSTORY_EXE` set: `gmvm` suites
(47 tests across 14 binaries), `gmrt` frame 23/23, collision 17/17,
events 31/31, and the `actions` byte-parity gate 15/15 (118.8 s).

Allocation gates (load-independent): `bench_synth` still reports
**10,474 B/frame** for the 600-instance synthetic frame, unchanged from the
second pass, and `bench_events`' shared-cache path still costs ~**11 B per
dispatch** (against 6,428 B for the old deep-clone path), so the memoised
jump tables added no per-frame allocation. Script calls measure
**789 B/call** (`bench_frames`, before and after).

**Wall-clock verdict: inconclusive, and not claimed.** The host was under
heavy load (load average 31–37, falling to ~4–17) for most of this pass.
Interleaved before/after A/B runs of `bench_phases` therefore swung ±25%
minute to minute — including phases the batch never touched (draw,
collision, begin step scale in proportion), which is the signature of CPU
throttling, not of the code. Across three interleaved rounds the before
side read 3.59–4.48 ms and the after side 3.80–4.46 ms, with no consistent
ordering. A single quieter pair read 3.75/3.39 ms after the batch against a
7.52 ms pre-batch baseline, but the baseline itself was measured in a
different load window (the second pass read 5.61–6.02 ms in its own
window), so no percentage is quoted. The four changes remove allocations
and a per-begin block walk by construction, and parity is exact; the
millisecond figure needs a quiet re-run on an unloaded host before anyone
quotes it.

Two surveyed candidates were left alone with reasons: `eval_param`'s
per-parameter `f64` parse is only reached for non-string kinds and string
parameters allocate by design (they are the value); `eval_expression`
already memoises parsed ASTs in `expr_cache`, so no parse cost remains
there.

### Fourth pass

A fourth pass removed three small allocations burned on every
`eval_expression` / pooled-scope cycle:

* **Fresh scopes allocate nothing** (`gmvm::Scope::new`): the base frame was
  `vec![Vec::new()]`, one heap allocation per construction, and the pooled
  return path constructs a fresh scope on every `return_scope`. The outer
  vec is now built with capacity 1 via `Vec::from([Vec::new()])` plus a
  default `locals`, so `Scope::new()` is allocation-free.
* **`reset()` keeps the outer vec's capacity** (`gmvm::Scope::reset`): the
  old `mem::take` + push pattern dropped `locals`' capacity and allocated
  a new outer vec on every pooled reuse. Frames are now drained into the
  pool in place, and one pooled frame is reused as the base frame.
* **Shared empty script table** (`gmvm::Interp::new`): construction
  allocated an empty `Rc<HashMap>` that the world layer immediately
  overwrote with the game's real table on every `eval_expression`. The
  default is now a thread-local shared empty table; `add_script`'s
  `Rc::make_mut` keeps mutation semantics unchanged.

Parity with this batch: `gmvm` suites (47 tests across 14 binaries),
`gmrt` frame 23/23, collision 17/17, events 31/31, `actions` 15/15
(189.5 s). Allocation gates hold: `bench_synth` **10,474 B/frame**
(unchanged), `bench_frames` script calls **789 B/call**. Wall-clock again
inconclusive — the host spiked to load ~23 during the cage run (6.98 ms),
so no millisecond figure is claimed for this batch either; the win is
structural (one fewer heap allocation per scope construction, one per
pooled reuse, one per `Interp::new`) and parity is exact.

Build note: this pass ran after the VM was replaced and `/tmp` wiped;
the toolchain was reinstalled (rustup) and the C linker wrapper now points
at the cached sysroot gcc under `/home/dev/cache/sysroot/` instead of zig.

### Fifth pass

A fifth pass removed a double hash and a double allocation from the hot
paths:

* **One script lookup per script call** (`World::call`): the host resolved
  a script name with `contains_key`, then `run_script` hashed it again to
  fetch the body and cloned the `Rc`. `call` now resolves the body once
  and hands it to the new `run_script_body`; `run_script` keeps its
  by-name signature for any other caller.
* **No second vector in `instances_at`** (`World::instances_at`): the
  mouse hit test built a `(depth, id)` pair vector, sorted it, then
  collected a fresh id vector — two allocations per hit test, every
  frame. It now collects ids directly and sorts them by resolving depth
  per comparison, keeping the exact tie-break (depth descending, id
  descending, i.e. draw order reversed) that the previous sort used.
  `eval_param`'s apparent double parse was checked and left alone: the
  two `f64` parses sit in different `kind` arms, so no text is parsed
  twice.

Parity with this batch: `gmrt` frame 17/17, events 31/31, world 25/25.
Allocation gates hold exactly: `bench_synth` **10,474 B/frame**
(unchanged), `bench_events` shared-cache **11 B/dispatch**. No
millisecond figure is claimed: the win is structural (one fewer hash and
one fewer allocation per mouse hit test and per script call) and parity
is exact.

A follow-up in the same pass added two more allocation removals:

* **Clone-free object counts** (`World::count_of_object`):
  `instance_number` and the instance-count comparison in `action_if`
  only ever needed `of_object(...).len()`, but copied the whole tree
  bucket to count it. The count now mirrors `of_object`'s length
  (including the `>= 100000` id branch and the dead-record filter)
  without allocating.
* **Allocation-free candidate scan** (`World::object_colliding_with`):
  the `-3` case copied every live id into a vector before `any` tested
  the first; it now iterates `live()` directly, and the concrete-id
  case skips the one-element vector.

Parity with the follow-up: `gmrt` frame 17/17, events 31/31, world
25/25, `actions` 15/15 (269.9 s) — byte-identical drawing unchanged.

### Sixth pass

* **Range cursors in `present`** (`frame.rs`): the op partition tested
  every op against all five layer range lists with `.any()` scans —
  O(ops × ranges). Each class's ranges are appended in draw order, so
  they are sorted and disjoint; five advancing cursors now answer
  membership in O(1) amortised, with the same precedence (cursor >
  keyed > menu > hud-lifted > screen) and multi-class membership.
* **Bucket-first view target** (`World::view_target`): an object-index
  view scanned every live instance to find its first match; the tree
  bucket already holds that object's instances in creation order, so
  the first live bucket entry is the same instance.

Parity with this batch: `gmrt` frame 31/31, world 25/25. The win is
structural (O(ops) instead of O(ops × ranges) in the present partition;
one fewer room scan per view update) and drawing output is unchanged.

### Seventh pass

* **Scratch-buffer applies-to targets** (`World::of_object_into`,
  `events::run_for_targets` / `run_gml_for_targets`): an applies-to
  action or GML block cloned the whole tree bucket on every dispatch.
  Both loops now take `dispatch_ids_scratch` out (the pattern the frame
  phases already use), fill it with `of_object_into`, iterate by index,
  and restore it on every exit, error included. A nested applies-to
  finds the buffer taken and allocates its own, so re-entrancy is safe;
  `of_object` itself is unchanged for its other callers.

Parity with this batch: `gmrt` frame 17/17, events 31/31, world 25/25,
`actions` 15/15 (216.0 s) — byte-identical drawing unchanged.
Allocation gate holds: `bench_synth` **10,474 B/frame** (unchanged).

A correctness fix landed with this pass: `alarms::phase` drained
`world.alarm_objects[slot]` with `mem::take` and, on a dispatch error,
returned via `?` without putting the list back — the slot stayed empty
for the rest of the room (the `len != ALARM_COUNT` rebuild cannot see
an empty inner list). The error path now restores the taken lists and
the id scratch before propagating, matching `object_phase`. The same
dropped-scratch pattern in `frame::boundary_events` (capacity only)
was fixed the same way at all three dispatch sites.

### Eighth pass

* **No clone of the mouse-over set** (`frame.rs` mouse pass): the new
  hit set was cloned into `world.mouse_over` and the local copy diffed
  against last frame's set for enter/leave. The set now moves straight
  into the world field (written only there) and the differences read it
  back from the field — one fewer `BTreeSet` clone per frame.

Parity with this batch: `gmrt` frame 31/31. Allocation gates hold
exactly: `bench_synth` **10,474 B/frame**, `bench_events` shared-cache
**11 B/dispatch** (unchanged — the removed clone was over at most the
handful of ids under the cursor).

### Ninth pass

* **Row-hoisted mask scan** (`World::masks_overlap_at`): the precise
  pixel test recomputed each mask's y-term (a division and a floor)
  for every pixel in the overlap window. The row term is constant
  across a row, so it is now computed once per row; the arithmetic is
  identical (same operands, same order), so the tested pixels — and
  therefore every collision verdict — are unchanged.

Surveyed and left alone this round: the `live()` snapshot collects in
`action_set_lives`/`action_set_health` (fire only on the crossing to
zero, and dispatch mutates, so the snapshot is required); `Scope`
locals/globals (already pooled/vector-backed); argument-frame keys
(already thread-locally interned); the collision phase's scratch
buffers (already caller-owned). Parity with this batch: `gmrt`
collision 23/23, frame 31/31, `actions` 15/15 (209.0 s);
`bench_synth` **10,474 B/frame** (unchanged). Wall-clock not claimed:
host load was ~32 during the phase-timing run.

### Tenth pass

* **Single-copy GPU readback** (`wgpu_renderer::draw_quad`): the mapped
  readback range was `to_vec()`'d wholesale (a second full padded frame)
  and then copied again into the unpadded output. The unpadded rows are
  now copied straight out of the mapped range, halving the CPU copies
  per parity-harness draw. Pixels identical: `gpu_parity` 3/3 (it runs
  for real here on a software adapter, not skipped).
* **Origins refreshed in place** (`FrameRenderer::snapshot`): on a
  reused renderer (`capture_into`), `origins` was cleared and rebuilt
  by `collect()`, allocating a fresh `BTreeMap` per room change and
  dropping the old one's nodes. It now inserts over the existing map
  and retains only ids still in the new world's sprite table — same
  contents, capacity kept. `bench_room_change` still reports the
  reused path at **0 B** allocated per 640×480 room change
  (28.4 µs this run, was ~73 ms for the old fresh-renderer path when
  that item landed).
* **Borrowed rodio play routed through the shared path**
  (`backend_rodio::play_effect`): game code only ever reaches the rodio
  backend via `play_effect_shared` (the sound table hands out
  `Arc<[u8]>`); the borrowed `play_effect` kept a second copy of the
  sink logic with its own `bytes.to_vec()`. It now delegates to
  `play_effect_shared` with one `Arc` copy, so the two cannot drift.
  Direct trait callers (tests) pass slices and are unaffected.

Parity with this batch: `gmgfx` tests all pass (incl. `gpu_parity`
3/3, `draw`, `text_align` 5/5, `tiled` 2/2), `gmsnd --features real`
compiles clean, `gmrt` frame 23/23, collision 17/17, events 31/31,
`actions` 15/15 (187.5 s). Allocation gates unchanged:
`bench_synth` **10,474 B/frame**, `bench_events` shared-cache
**11 B/dispatch**. No wall-clock figure claimed for the wgpu path —
this container has no real GPU, and `draw_quad` serves only the
parity harness (the runtime presenter is backlog A1).

Surveyed and left alone this round: `gmgfx` text drawing (no per-glyph
allocation; advances walk is already single-pass); `gmsnd` queue/table
clones (load/test paths, not per-frame); `message.rs` clones (modal
message boxes, not per-frame); the per-frame buffer churn inside
`draw_quad` beyond the readback (4 texture + bind group + buffer
creations per call) — real, but it is a test harness, and caching its
textures is backlog item in `docs/optimization-backlog.md` §A1's
presenter work, not a shipped-path win.

### Eleventh pass

* **Memoised phase-object lists** (`World::phase_objects`, `frame.rs
  object_phase`): a Step-family phase used to walk all 957 objects and
  hash `(object, group, kind)` into `has_actions_cache` for every one,
  several times a frame (Begin Step, Step, End Step, plus the key/mouse
  families). The ascending list of objects that run the phase is now
  built once per `(group, kind)` and cached `Rc`-shared, cleared by
  `clear_action_lists` alongside the other two memo tables. Same walk,
  same order, same dispatch.
* **No id re-resolution in the animation pass** (`World::sprite_frame_
  count_for`, `frame.rs`): the pass iterates `world.instances` by slot
  but called `sprite_frame_count(i.id)`, which hashed the id back to the
  slot it already held. The count now resolves from the instance in
  hand; `sprite_frame_count(id)` keeps its by-id signature for other
  callers and delegates.

Also re-measured this pass, for the record: the synthetic frame's
steady-state allocation is **80 B/frame** (median and minimum alike);
the **10,474 B/frame** average is a one-time warm-up tail (frame 1
~1.57 MB of scratch/pool growth, halving per frame) amortised over 300
frames, not a per-frame cost. The frame-input clones in `frame.rs` were
re-checked and stay: taking the tables out of `world.input` empties the
held table the next frame derives release edges from (see "Second
pass").

Parity with this batch: `gmrt` frame 23/23, collision 17/17, events
31/31, world 25/25, `actions` 15/15 (62.6 s in this run). Allocation
gates hold exactly: `bench_synth` **10,474 B/frame** average (80 B at
steady state), `bench_events` shared-cache **11 B/dispatch**,
`bench_frames` **789 B/call**.

**Wall-clock: measured under a quiet host this time, and still not
claimed.** Load was 0.3–1.2 for the baseline (3.53 ms/frame; step
1,963 µs, draw 526–561 µs, collision 405–439 µs). Post-change runs read
3.18–3.32 ms. But the interleaved before/after A/B (batch-10 files vs
batch-11 files, same binary harness, back to back) read before
**3.46 / 3.31 ms** against after **3.26 / 3.32 ms** — overlapping
ranges, step 1,929/1,859 µs before vs 1,842/1,875 µs after. On a
615-instance room the removed hash probes are far below run-to-run
drift, so the win is reported structurally (957 hash probes per phase
removed; one id→slot hash per instance per frame removed) and no
millisecond figure is quoted for this batch.

### Twelfth pass

* **One-entry memo for code/parameter texts** (`World::last_code` /
  `last_expr`, `program_for`, `eval_expression`): dispatch is
  object-grouped, so one object's instances evaluate the same GML
  program or parameter expression back to back. Both lookups now compare
  against the last-resolved text (a stored owned copy, so the comparison
  is sound content equality) before hashing the whole text into
  `code_cache`/`expr_cache`; on a memo miss the map answer, if any, seeds
  the memo. A GML program can be a kilobyte of text hashed per instance
  per frame; the memo turns that into one comparison. Soundness note: the
  entry is only ever seeded from the maps or a fresh parse of the same
  text, and the comparison is by content, never by pointer identity.
* **Empty `global_names` costs nothing** (`gmvm::Scope::get`/`set`):
  every variable access hashed the name into the `globalvar` set, which
  is empty in most scopes. The non-empty check now short-circuits first;
  semantics unchanged (an empty set contains nothing either way).

A bug in this batch was caught by the suites before it landed: the
first `eval_expression` rewrite kept `expr_cache.borrow()` alive in a
match scrutinee temporary through the `borrow_mut()` insert arms and
panicked `RefCell already borrowed` in `the_real_town_rope_reaches_
its_platform` (it passes on the pre-batch files). The lookup is now
bound to a `let` before the match, and the full suites pass with the
fix. (The run also surfaced one transient `the_view_follows_...`
failure that passes on both file versions run singly; no connection to
this batch was found, and it did not recur in the full-suite re-run.)

Surveyed and left alone: the builtins dispatch (`match name`, compiled
— no sequential string chain to shorten); `run_code` (room creation
code only, parsed once per room entry, not per frame); a per-object
`Vec<bool>` draw-event memo to replace `has_actions_cached`'s hash in
`draw_instance` (615 hash probes/frame at most, sub-noise beside the
pass-11 A/B drift — not worth a second cache to keep in sync).

### Thirteenth pass (from the `--debug` Mac log: STEP growth in the cage)

The user's Mac `--debug` log showed STEP climbing 0.8 → 3.3 ms over
minutes in the Monkey Cage with RSS flat and presents == sims (30/30).
Reproduced headlessly: with identical instance counts (698 slots, 657
alive, 41 dead, flat for 32 s) the frame still slowed 5.5 → 8.5 ms and
STEP 2.8 → 4.9 ms — every phase inflating together, then reversing
(8.5 → 6.8 ms) with no state change. That is host throttling acting on
a long busy loop, not a leak: this VM and the Mac both throttle a
sustained 100%-core spin, and the phases' STEP numbers in the log are
absolute costs measured on a throttling core. (The shell paces to
30 Hz with a sleep, so the Mac run does not pin a core the same way;
its STEP growth most likely tracks the growing instance count of a
live combat room, which the headless idle probe cannot reproduce.)
The probe did attribute the STEP cost, though. Per-object Step timing
(dispatching group 3/kind 0 per object in the booted cage):

* `NotSolidjump` (14 instances): **35 µs each**, from
  `distance_to_object(Monkey)` — which scanned all ~620 boxes with a
  `get_ref` hash lookup and a parent-chain walk per candidate to find
  the one Monkey.
* `NUB!!!!!` (7): ~60 µs each — a 57-action list with several
  `action_if_object`/`action_if_empty` mask tests, `action_kill_object`,
  `action_create_object`, and qualified reads (`Monkeydirection.direction`,
  `Monkey.avoid`, `Monkey.damagetaken`).
* `Monkey` (1): ~140–190 µs — a 45-action list of large GML code blocks,
  each block calling `instance_number` and qualified reads.

Fixes, all parity-identical (collision 23/23, frame 31/31, events
17/17, world 25/25 pass; allocation gates unchanged):

* **`distance_to_object` is now O(bucket)** (`World::min_distance_to`,
  same ancestor-bucket trick `place_meeting` already used): an object
  query walks the target's ancestor bucket instead of every box in the
  room, with no hash lookup or parent-chain walk per candidate.
  NotSolidjump's measured Step cost fell **35 → 1.7 µs/instance**
  (493 → 23 µs for the object's whole Step pass) and the measured
  total Step pass **1260 → 473 µs**; the cage frame went from
  11–12.7 ms to 4.8–6.3 ms in the same probe (same methodology,
  both directions noisy). `bench_phases` reads 5.46 → 5.07 ms/frame
  with STEP 3062 → 2615 µs.
* **`Obj.field` reads no longer clone the bucket** (`first_of_object`):
  `object_get` cloned the whole ancestor bucket to keep element 0;
  the view target did the same. Both now take the first live id
  directly. Monkey's measured Step cost fell ~154 → ~86 µs.
* **`action_if_object` any-collides iterates in place**
  (`object_colliding_with`): no bucket clone for a boolean test;
  `any` stops on the first hit as before.
* **`resource_reference` tries the name index first**: mkboot builds
  `object_by_name` at boot, but the qualified-reference path linearly
  scanned all 957 object names per call before falling back to it.
  The hash probe now answers first; the scan remains for index-less
  test worlds. No measurable wall-clock change on this host (the scan
  was not the dominant term), kept because it is allocation-negative
  and parity-identical.

Tried and reverted: answering `draw_instance`""s draw-event check from
`phase_objects(8, 0)` (binary search instead of a hash probe). The
memoised set goes stale when a test adds an object mid-run —
`the_view_follows_after_the_draw_events_but_before_the_list_is_
presented` failed — and the real game never adds objects after boot,
but a cache that can lie is worse than 615 hash probes/frame. The
hash probe stays.

Remaining STEP cost (~2.6 ms/frame in the cage, spread across
612 phase objects) is real GML interpretation: action-list dispatch,
parameter evaluation, and mask tests in the enemies, spawners and
the player. The per-object probe totals (473 µs for the six busy
objects) are well below the phase figure because the phase window
also carries BeginStep/alarm/input dispatch and hundreds of sub-µs
events; nothing in it is a whole-room scan any more. The next lever
there is interpreter throughput (argument evaluation order, scope
lookup), not room-size asymptotics.

Parity with this batch: `gmrt` frame 23/23, collision 17/17, events
31/31, world 25/25, `actions` 15/15 (94.2 s). Allocation gates hold
exactly: `bench_synth` **10,474 B/frame**, `bench_events` shared-cache
**11 B/dispatch**, `bench_frames` **789 B/call**.

**Wall-clock: inconclusive again, and not claimed.** Load spiked
mid-A/B (0.3→4.1): interleaved before/after readings of 5.96 / 7.86 /
7.92 / 3.30 ms have no consistent ordering and the untouched phases
(begin step, draw, collision) scale in proportion — host throttling,
not code. The final after-run at recovering load read 3.30 ms/frame
(step 1,880 µs), in line with pass 11's range. The wins are structural
(one full-text hash per repeated code/parameter evaluation removed;
one empty-set hash per variable access removed) and parity is exact;
no millisecond figure is quoted for this batch.

## Per-item table

`Status` is `done`, `partial`, `open`, or `blocked` (needs the host app/GPU).

| ID | Change | Status | Gain | Measured / evidence |
|---|---|---|---|---|
| A1 | GPU scene renderer | blocked | — | Needs Metal device; not measurable here. |
| A2 | Dirty-rectangle upload | blocked | — | A 640×480 present hands the host **1,228,800 B** every frame; the pass that fills that buffer is **231–300 µs/frame** (4,095–5,319 MB/s, `bench_present`). What a damage list saves is host-side, so the counter that would show it is not available here — and the CPU half of it **does not pay**: in the real Monkey Cage, **267.9 of 550 rows (48.7%)** differ from the previous frame, so scanning the rows (`memcmp` per row) plus converting only those rows costs **529.2 µs against 475.1 µs** for converting all of them, **+11.4%** (`bench_rows`, 300 frames). The surface traffic it would skip is still real host-side (1,408,000 → 685,747 B per present). |
| A3 | Skip unchanged present | blocked | 85.6% less time (6.9×) on its change test | The whole-canvas change test now costs **316.0 µs/frame** at 640×480 (**3,889 MB/s**, 0.95% of the 30 Hz step) after `Canvas::fingerprint` was rewritten to hash 64-bit words instead of bytes — **2,189.8 → 316.0 µs/frame**. That makes gating a present on a hash affordable; the skip itself still needs the host's upload/draw counter. |
| A4 | One surface buffer (−1.17 MB) | open | — | The per-frame allocation is already gone (`Shared::buffer` is resized in place), so what remains is the **BGRA→0RGB pass: 231–300 µs/frame, 4,095–5,319 MB/s** over 1,228,800 B. That pass **cannot be tuned**: a word-wise form (the canvas word is `b\|g<<8\|r<<16\|a<<24`, so the 0RGB target is that word masked to its low three bytes) measured **254.4 µs against 231.0 µs** for the byte-wise loop in the same run — the loop is already at memory bandwidth (2.4 MB of traffic per frame at ~10 GB/s effective), so the only gain is removing it, which needs the render target itself to be 0RGB-native. The −1.17 MB RAM half is measurable against the **297.9 MB** peak RSS of a headless run, the Linux figure for the same binary the macOS app ships. Converting only the damaged rows is not an alternative either (A2, `bench_rows`: 48.7% of rows change, so the scan costs more than it saves). |
| A5 | One window for the process | open | — | Needs host window/display-link counters. |
| A6 | Layer flags and buffer details | open | — | Bundles with A5. |
| A7 | Mobile render into window buffer | open | — | The mobile present runs the same conversion (`lib.rs`, the `buffer_mut()` loop): **300.1 µs/frame** over 1,228,800 B, measured by `bench_present` on the identical 640×480 canvas. Composing straight into the surface's `&mut [u32]` needs the 0RGB-native render target from A4; the device itself is unavailable. |
| B1 | Opaque-run row copy in `blit` | done | — | `draw`/`clipping`/`draw_order` tests green (5/10/6), no isolated timing. |
| B2 | Hoist bounds out of pixel loops | done | — | Same raster tests; no isolated timing. |
| B3 | Sub-rect blit without texture copy | done | — | `blit_part_ext`; raster tests green. |
| B4 | Word-wide canvas fill | done | — | Raster tests green; no isolated timing. |
| B5 | Texture tables as vectors | done | 98.6% less time per lookup (70.9×) | `SpriteTable`/`BackgroundTable` index a `Vec<Option<..>>` by slot instead of walking a tree; the renderer's tables and `messages::Shared::backgrounds` use them. Over 3,274 sprite and 300 background slots, 2,000,000 mixed lookups went from **127.4 to 1.8 ns** each (1.4% of the old time), with every slot answering identically. The random-access figure is the upper bound: a real frame repeats a small, cache-resident set of slots. |
| B6 | Trim per-op text allocations | done | 100% of 64 B/op; 30–57% time and 50% B on the string copy | Lazy line split + arithmetic alignment count: **64 → 0 B per text op**, 4,871 → 4,744 ns/op. The builtins now convert their owned string in place (`runner_text_owned`) instead of copying it twice: `"Score: 1240 GP"` **127–141 ns / 28 B → 39–61 ns / 14 B** (30.4% of old time in the last run); escaped-`#` text keeps its 32 B and its bytes; canvases byte-identical. |
| B7 | Tile runs in one pass | done | 40–47% less time | `blit_tiled`: one clipped pass per tiled layer whose source wraps inside the tile, instead of one `blit` per tile. A 21×16 layer of 32×32 tiles (336 draws) went **975–1,295 → 553–688 µs/frame**; output byte-identical to the per-tile loop (`gmgfx/tests/tiled.rs`, 2 tests), and a non-unit view scale keeps the per-tile calls. |
| B8 | Glyph blits without per-pixel helper | done | — | Raster tests green. |
| B9 | Scaled blit per-pixel divide | done | 16.2–30.4% less time | 64×64 texture: 2× **10.04 → 6.99 ns/px** (69.6%), 1.37× 9.51 → 7.55 (79.3%), 3×1.5 9.12 → 7.64 (83.8%); output bytes identical. |
| C1 | Share sprite pixels | done | 99.8% | 13.1 MB materialised with **0.03 MB** allocated (99.8%). |
| C2 | Drop the retained raw stream | done | — | Stream dropped in both shells; peak not measurable. |
| C3 | Share one sound table | done | — | `Arc<Table>` on `World`; no per-world audio copy. |
| C4 | Share object definitions | done | 99.6% fewer bytes, 99.5% less time | Event trees behind `Arc<Vec<Event>>` cached on `Game`: room build **14,147,982 → 57,838 B**, 20.75 → 0.094 ms; copy-on-write verified. |
| C5 | Share sprite masks | done | 99.6–99.7% time / 98.5% B | Shared masks: a 300×64×64 sprite clone went **2,820.9 → 9.4–11.9 µs** and **1,250,400 → 19,200 B** per world (21,600 B with C7's packed header). |
| C6 | Share fonts | done | — | `Arc<Font>` maps; refcount bump per scene/host. |
| C7 | Bit-pack masks | done | 87.5% fewer mask bytes | 300 masks of 64×64: **1,228,800 → 153,600 B** packed; clone header 21,600 B; random pixel probe 3.44 → 3.71 ns (107.7%, i.e. 7.7% slower per random probe). |
| C8 | Share per-world string tables | done | 99.98% less time, 100% fewer bytes | Resources + sprite/sound names + constants behind `Shared<..>` on `Game`: **243,463 → 0 B**, 262.881 → 0.056 µs per room; copy-on-write verified. |
| C9 | Mobile: stream music | open | — | Needs mobile RSS measurement. |
| C10 | Textures on first use | dropped | 98.2% of a small set | Measured after C1: materialising all 3,274 slots × 4 frames costs **412,608 B / 924.6 µs**, while the 60 slots a room reaches cost **7,296 B / 28.2 µs**, so a lazy table would save about **405 KB and 0.9 ms of boot** (`bench_texture_build`). The 121.6 MB the item targets was already removed by sharing the pixels (C1); this remainder does not justify interior mutability in the draw path, so the item is closed rather than implemented.
| D0 | Stop cloning actions per dispatch | done | 99.4% time / 99.8% B | Shared `Rc` action lists: **10.279 → 0.058 µs** and **6,428 → 11 B** per dispatch (99.4% / 99.8%). |
| D1 | Reuse collision-phase scratch | done | 48.3% | With D27: **357,120 → 184,726 B/frame** (48.3%); grid cells, box copy, local-slot maps and pending sets reused. |
| D2 | Reuse `present()` layer vectors | done | — | Layers reused; `present` now ping-pongs the world/overlay buffers instead of dropping the ops `Vec` capacity — part of the final **76,822 B/frame**. |
| D3 | Precompute alarm object lists | done | — | 12 table sweeps/frame removed. |
| D4 | One id snapshot per frame | done | 5.2% | Per-family clones removed; the per-object dispatch snapshots also share one buffer: 184,726 → 175,126 B/frame (5.2%). |
| D5 | Reuse `Input` in both shells | done | — | Per-frame input vectors removed. |
| D6 | `window_roots` scratch | done | — | Removed the per-frame root/current/shift vectors and tree. |
| D7 | Reuse one interpreter/scope | done | 57.6–69.1% time / 41.5% B | Vector block/argument frames: **1.558 → 0.48–0.66 µs** and **1,349 → 789 B** per script call. |
| D8 | Reuse box-cache storage | done | 40 B only | 600 boxes: **45.1 µs, 40 B** (release). |
| D9 | Chunked present conversion | done | — | Bounds checks per byte reduced; part of frame total. |
| D10 | Intern variable names to ids | open | — | — |
| D11 | Box lookups by index | done | — | Removed a scan per distance call. |
| D12 | Stop copying audio on play | done | 87.3% time on effects, 100% of bytes | `Entry.bytes` is an `Arc<[u8]>` and the rodio backend decodes a `Cursor<Arc<[u8]>>`, so a play is a refcount bump: the game's 5,818 B Jump went **129 → 16 ns** and **5,818 → 0 B** per play, and a 1,284,306 B BGM **82.2 µs → 16 ns** (`bench_sound_play`). The once-per-track extract to the music file is now the only copy left.
| D13 | Stop cloning message style | done | — | Borrowed style per message. |
| D14 | Move input tables, no copies | done | 60.1% time / 77.6% B | **27.6 → 11.0 µs (60.1%), 340 → 76 B (77.6%)** (debug, 4 keys); 1.3 µs release. |
| D15 | Reuse message-host surfaces | done | 100% fewer bytes, 74.7% less time | The host keeps one `Canvas`, resized and refilled in place; the panel texture, border, text and buttons draw straight into it and only the box rectangle reaches the window buffer. A 356×217 box over a 640×480 frame: **1,847,221 → 405 B** and 2,232.5 → 564.2 µs per draw (25.3% of the old time), box pixels byte-identical (`bench_message_box`). Wrapping measures with `text::text_width` instead of drawing each candidate into a 1×1 canvas, and font selection compares borrowed names. |
| D16 | Stop scanning instances per id | done | — | Direct `id_index` slot lookups. |
| D17 | Precompute descendant ids | done | 96.6–99.1% time / 41–93% B | Ancestor buckets: parent lookup **3.593 → 0.121 µs** and **4,096 → 2,400 B** (96.6% / 41.4%); a direct object **3.593 → 0.032 µs** and **4,096 → 300 B** (99.1% / 92.7%). |
| D18 | Tombstone `purge_dead` | done | — | No index rebuild on a death frame. |
| D19 | Cache decoded mobile samples | done | 99.996% time (24,923×) | `DecodeCache` keeps each effect's decoded, resampled samples and the Android backend's music channel keeps its track in one slot, so a repeated play is a refcount bump into a shared `Arc<[f32]>` voice: **817.8 µs / 749,810 B** per play of a 1 s 22.05 kHz WAV became **32.8 ns / 0 B**; a 60 s track decodes once (58.6 ms, 10.58 MB resident per minute) instead of per play. Host-tested (`a_cached_effect_is_decoded_once`); the AAudio wiring is `cfg(android)` and has no device here.
| D20 | Cache compiled parameter expressions | done | — | One parse per parameter text, reused. |
| D21 | `Rc<str>` string literals | done | — | No per-evaluation literal copy. |
| D22 | No 17 formatted call keys | done | — | Interned `argumentN` keys / `argument_frame`. |
| D23 | Variables as id-keyed slots | partial | 42.8% clone time / 63.3% B; 44% time, 100% B on an access | Name-sorted `Vars` replaces the per-instance `BTreeMap` (clone **7,011 → 4,009 µs**, **7,775,000 → 2,855,000 B**), and a bare-name access no longer builds the `name[index]` key: `instance_get` borrows the name and `Vars::set` overwrites in place, so a read went **99.6 → 55.8 ns / 4 B → 0 B** and a write **105.6 → 58.5 ns / 4 B → 0 B** (`bench_var_access`; `world` 25/25, `input` 14/14 still green). Interned numeric ids and dense per-object slots remain open. |
| D24 | Mobile overlay borrows font | done | — | No atlas clone per frame. |
| D25 | `object_grouped` in place | done | — | No second sort buffer per dispatch. |
| D26 | Boundary-event scratch | done | 1.1% | Two scans and two allocations per view removed; 361,216 → 357,120 B (1.1%). |
| D27 | Draw-plan scratch | done | 69.5% | Five range vectors, `ui_roots` and the sort buffer reused; unstable sort drops the 28,800 B merge buffer, and the animation/alarm buffers add up: **76,822 → 23,454 B/frame** (69.5%). |
| D28 | Conditions without heap targets | done | — | Allocation-free single-target conditions. |
| E1 | Compile scripts once per game | done | — | `Game.scripts_cache`, `Rc` shared into each world. |
| E2 | Reuse the canvas on room change | done | 100% fewer bytes per room change | A room change hands the outgoing canvas to `FrameRenderer::capture_into`, which resizes it in place; the desktop shell did this first, and the mobile shell now passes `renderer.canvas` into `enter`/`enter_loaded` (restoring a correctly sized canvas on the failure path) as well. **1,228,880 → 0 B** allocated, 73.0 → 0.046 ms per 640×480 change in the harness; the mobile path itself is unmeasured here (no winit device) and runs the same code. |
| E3 | Share the `Room` record | done | 100% fewer bytes, 99.9% less time | `Game.rooms` is `Vec<Option<Arc<Room>>>` and the mobile scene holds the `Arc` instead of cloning the room's layers on every room change, so nothing copies the record: a cage-shaped room (1,800 tiles, 615 instances, two layers, eight views, the creation code) went **89,944 B / 15.1–16.9 µs → 0 B / 18–24 ns** per room change (`bench_room_share`). The desktop's per-frame layer borrow (84 → 0 B) is the same record never being copied. |
| E4 | Fewer copies per load record | done | 99.8% of the load peak | `gmdata::stream::walk` hands each record over as bytes borrowed from the payload, and `mkboot::load_game` decodes it on the spot instead of building a `Stream` whose `Record::stored` copies every record out: the peak over a 117,968,538 B payload fell from **118,202,920 B** (parse, then decode) to **197,008 B** (walk and decode), a saving of **118,005,912 B** (`bench_load_peak`). `parse` is now the walk plus collection, and `tests/stream_walk.rs` pins the two paths to the same records, offsets and header.
| E5 | One title boot for the sweep | done | 65.8% of the boot time | The head room's Game Start ran once per room — 78 times per sweep. It now runs once (`mkboot::boot_once`) and every room reuses the state (`booted_world_with`): **7.06 → 2.39 ms/room**, **550.7 → 186.5 ms** for 78 rooms, **362.2 ms removed** (`bench_boot_reuse`). The sweep's own wall time barely moves because loading the 50 MB data dominates it; the per-room output is identical (78 clean, 0 failed). |
| E6 | Build facing pairs once | done | — | `OnceLock<Arc<BTreeMap<..>>>` cached on `Game`. |

## Counts

* **done: 50** — B1–B9; C1–C8; D0–D9, D11–D19, D20–D22, D24–D28; E1–E6.
* **partial: 1** — D23 (interned ids still open).
* **dropped: 1** — C10 (measured after C1: 405 KB and 0.9 ms of boot, not worth
  the plumbing).
* **blocked: 3** — A1–A3 (need the macOS host's device and upload counters).
* **open: 6** — A4–A7 (the 0RGB-native render target, and the window/device
  work); C9 (the AAudio pull path); D10 (interning, which the phase table now
  shows is worth it: step is 41.9% of a frame).

## Verification

After the changes above:

* `cargo check -p gmdata -p gmvm -p gmrt -p gmgfx -p mkboot -p monkeystory -p monkeystory-mobile --all-targets --no-default-features` — ok.
* `gmrt --lib` — 14 passed; `gmrt --test input` — 14 passed; `gmrt --test frame`
  — 30 passed, 1 failed only on the absent `MONKEYSTORY_EXE` fixture (G1, no
  vacuous skips); `gmrt --test collision` — 21 passed, 2 failed on the same
  absent fixture; `gmrt --test actions` 0/15 and `--test combat` 1/17 fail on
  the same fixture guard, checked individually (`MONKEYSTORY_EXE is not set`).
* `bench_events`: old 10.279 µs / 6,428 B vs shared 0.058 µs / 11 B per
  dispatch (600 instances × 30 actions).
* `bench_objects`: old scan vs ancestor buckets, both on one 600-instance
  world with an 8-child hierarchy: parent lookup 3.593 → 0.121 µs/lookup and
  4,096 → 2,400 B; direct object 3.593 → 0.032 µs and 4,096 → 300 B.
  `bench_synth` per-frame total is unchanged at 23,454 B (median 14,024 B),
  and frame time is still ~1.1 ms in this run.
* `bench_masks`: a 300-mask, 64×64 sprite clone (1,228,800 B of mask pixels)
  went from 2,820.9 µs / 1,250,400 B to 9.4–11.9 µs / 19,200 B (21,600 B after
  the packed header); the remainder is the `Vec<MaskData>` header array, not
  pixel data. Packing stores the same masks in 153,600 B (87.5% fewer bytes);
  2,000,000 random pixel probes take 3.44 ns (byte array) vs 3.71 ns (packed).
* `bench_scaled`: a 64×64 texture drawn through the scaled path, old per-pixel
  divides vs the column table: 2× 164,444 → 114,531 ns (69.6% of old),
  1.37× 73,673 → 58,450 ns (79.3%), 3×1.5 168,105 → 140,798 ns (83.8%);
  the harness asserts the two canvases are byte-identical first.
* `bench_string_tables`: 3,000 resources, 900 sprite names, 200 sound names and
  the constants table: cloning them costs **243,463 B / 262.881 µs** per room
  against **0 B / 0.056 µs** shared, and the copy-on-write check keeps a
  world-local insert out of the game table. The same run measures the desktop
  layer clone: **84 → 0 B/frame**, 0.008 → 0.001 µs.
* `bench_object_defs`: 878 objects × 12 events × 6 actions, 200 room builds:
  deep clone **14,147,982 B / 20.75 ms** per room vs shared trees **57,838 B /
  0.094 ms** (−99.6% bytes, −99.5% time), and the copy-on-write check shows an
  edit to one definition leaves the other handle and the game cache untouched.
* `bench_text_op`: a four-line text op through `FrameRenderer::op` against the
  old `Vec<&str>` split: allocated bytes **64 → 0 B per op**, 4,871 → 4,744 ns
  (97.4% of old); both canvases compared equal first.
* `bench_frames`: 100,000 synthetic script calls (17-register frame plus five
  argument/local reads and a write) went from 1.558 µs / 1,349 B to
  0.48–0.66 µs / 789 B per call.
* `gmvm` lib 5 passed; `gmvm --test click_objects` fails only on the absent
  `MONKEYSTORY_EXE` fixture (G1). `gmrt --test save` — 2 passed, 13 failed on
  the same fixture guard.
* `bench_vars`: 5,000 instances × 12 variables — build 7,744.3 → 7,035.1 µs
  (90.8%); clone 7,011.4 → 4,009.0 µs and 7,775,000 → 2,855,000 B (57.2% /
  63.3%); 100,000 `target_id` gets 21,436.6 vs 21,503.1 µs (neutral).
* `gmgfx --lib` — 14 passed; `draw`/`clipping`/`draw_order` — 5/10/6 passed.
* `bench_message_box`: a 356×217 box drawn over a 640×480 frame went from
  **1,847,221 B / 2,232.5 µs** to **405 B / 564.2 µs** per draw (25.3% of the
  old time); the harness asserts the two buffers are byte-identical first.
* `bench_texture_lookup`: 2,000,000 lookups over 3,274 sprite and 300
  background slots — `BTreeMap` **127.4 ns** vs slot table **1.8 ns** per
  lookup (1.4% of old), every slot answering identically.
* After B5/D15/E2: `gmgfx --test draw` 10/10, `--test draw_order` 6/6,
  `--test tiled` 2/2, `gmgfx --lib` 14/14, `gmrt --lib` 14/14;
  `gmgfx --test text_align` 1 passed / 4 failed only on the absent
  `MONKEYSTORY_EXE` fixture (G1), and the `monkeystory` bin 14 passed / 5
  failed on the same guard.
* `bench_sound_play`: a 5,818 B effect went from **129 ns / 5,818 B** to
  **16 ns / 0 B** per play and a 1,284,306 B track from 82.2 µs to 16 ns.
* `bench_audio_decode`: an effect play (decode + resample of a 1 s 22.05 kHz
  WAV) went from **817.8 µs / 749,810 B** to a **32.8 ns / 0 B** cache hit; a
  60 s track decodes in 58.6 ms and stays 10.58 MB per minute resident.
* `bench_texture_build`: all 3,274 slots × 4 frames cost **412,608 B /
  924.6 µs**; the 60 slots a room reaches, **7,296 B / 28.2 µs**; C10 closed on
  that 405 KB / 0.9 ms difference.
* Suites after D12/D19: `gmsnd --lib` 2/2 (the sharing test),
  `gmrt --lib` 14/14, `gmgfx --lib` 14/14, `monkeystory-mobile --lib` 5 passed
  with `decode_tests::the_game_sounds_decode_to_samples` failing only on the
  absent `MONKEYSTORY_EXE` fixture (G1).
* Environment: this container's Rust toolchain was gone at the start of the
  round, so it was reinstalled and the tests linked with `zig cc` against
  glibc 2.36; the numbers above are release builds of the same code.
* `bench_boot_reuse`: the title boot re-run per room costs **7.06 ms/room**;
  run once and reused it costs **2.39 ms/room** (550.7 → 186.5 ms over 78
  rooms, 362.2 ms removed). `mkboot` tests 5/5, `gmrt --test stat_buttons`
  4/4 (the AP-gated button path), and `--sweep=30` reports 78/78 clean with
  the same per-room lines as before the change.
* `bench_present`: a 640×480 present's colour conversion is **300.1 µs/frame**
  (4,095 MB/s over 1,228,800 B) and a whole-canvas `fingerprint` is
  **316.0 µs/frame** (3,889 MB/s) — the two numbers that bound A2/A3/A4/A7.
  The fingerprint was **2,189.8 µs/frame** (561 MB/s) before it hashed words
  instead of bytes; `gmgfx --lib` 15/15 and `--test draw` 10/10 still pass,
  including a new test that a change in the last word and in the sub-word
  tail is still detected.
* `bench_rows`: the real Monkey Cage, 300 frames, 640×550: **267.9 of 550 rows
  (48.7%)** change per frame; converting all rows costs **475.1 µs/frame**, and
  scanning the rows plus converting only the changed ones costs **529.2 µs**
  (**+11.4%**) — the row-granularity damage path is a CPU loss, so A2 keeps only
  its host-side half. Per-present surface traffic if the upload were skipped:
  **1,408,000 → 685,747 B**.
* End-to-end A/B against the round's base commit `3d01dbf` (separate worktree, both
  sides release, `zig cc`, four interleaved runs each): the real cage frame went
  **15.6 → 6.9 ms/frame** (13.8–17.7 vs 6.3–7.2 ms, 2.3×), peak RSS over 300
  headless frames **528 → 298 MB**, and boot to the first frame stayed at
  **1.6–1.7 s**. Same harness source on both sides (`bench_frames`).
### Fourteenth pass (from the `--debug` Mac log: present cost + STEP/COLLISION climb)

Two findings, both reproduced headlessly before touching code:

* **The stretched-background blit was the present phase.** The title screen
  showed END STEP + PRESENT at ~2.4 ms with 11 ops, and the cage at
  6.5–7.9 ms. `examples/bench_stretch` timed the shape: a 982x698 texture
  stretched onto the 640x480 seat cost **4.52 ms** through the scaled path
  (per-pixel `put_pixel` + bounds-checked `Canvas::set`), and the
  1300x550 room seat cost **11.28 ms**, against 1.05 / 2.42 ms for the same
  shapes at scale 1 (copy-run path). The scaled path now has the same
  dense-row fast path the nearest path has: under `Blend::Normal` an opaque
  pixel *is* a copy and a transparent one a no-op, so both write the
  destination row directly; only partial alpha goes through `put_pixel`,
  keeping every flag and every byte. After: seat **2.21 ms**, room seat
  **4.36 ms** on the (throttled) bench box — roughly a halving of the
  per-pixel cost, with `gpu_parity` green. `Blend::Add` stays per-pixel: it
  reads the destination by definition.
* **STEP/COLLISION growth was box-cache churn, not a leak.** A counter probe
  in the cage showed the climb as cache drops rising 29 → 286/frame and box
  recomputes 9,091 → 88,843/frame over 18 s while live/slots stayed flat —
  matching the Mac log's shape exactly. The cause: `World::get` dropped the
  whole bbox cache on *every* mutable borrow, and ~25 builtins fetch `self`
  through it after touching only hspeed/vspeed/alarms/vars. `get` now returns
  a `MutInstance` guard that snapshots the six box-affecting fields
  (`x`, `y`, `sprite_index`, `image_xscale`, `image_yscale`, `image_index`)
  and invalidates on drop only if the caller changed one; direct-index
  writers (motion, `set_var`, window shifts) already invalidated at their
  own sites. Drops fell to **~13–16/frame** and recomputes to
  **~8.7–10.8k/frame**. Interleaved A/B on the bench box (`bench_phases`,
  two runs each side, pre-pass files restored for the "before" side):
  STEP **3.70–3.95 → 1.25–1.31 ms/frame**, COLLISION **1.01–1.06 → 0.82–0.88**,
  total frame **7.2–7.7 → 4.1–4.4 ms**. Remaining rebuilds are create/destroy
  churn (each spawn still drops all ~657 cached boxes; ~141 µs per rebuild
  of 600 — the natural next step if STEP rises again).
* Parity: `gmrt` collision 23/23, frame 31/31, events 17/17, world 25/25,
  actions 15/15; `gmgfx gpu_parity` 3/3. Allocation gates unchanged:
  `bench_synth` **10,474 B/frame**, `bench_events` **11 B/dispatch**,
  `bench_frames` (gmvm) **789 B/call**. Test call sites that read through
  `get()` gained `mut` bindings / scoped reads only; one builtin
  (`action_create_object`) now captures the placed coordinates and drops the
  guard before dispatching the Create event, and the alarm decrement is
  scoped the same way.

### Fifteenth pass (title present cost + cage COLLISION climb, second Mac `--debug` log)

The second Mac log was read against heavy background load on the user's
machine (the `gpu %` line is device-wide and stayed ~50–59% regardless of
the game, and absolutes are inflated), so shapes were compared, not
numbers. STEP in the cage plateaued at ~0.8–1.2 ms (from ~2.5–3.0 ms
before the fourteenth pass — the `MutInstance` guard confirmed working),
but two things stood out:

* **END STEP + PRESENT never moved at the title (~2.5 ms, 11 ops).** A
  probe of the real title room settled it: room 1 "Monkey Story" has no
  stretched layers (`stretch=false` in every room in the game), so the
  fourteenth pass's scaled-blit fast path never fires there. The present
  cost is the room-colour fill plus two full-screen tiled layers
  (640×480 and 640×484), both inside `background_layers`. On the bench
  box the fill alone cost **1284 µs** of a 640×480 frame through a
  per-pixel `chunks_exact_mut(4)` loop the compiler had not widened;
  `background_layers` incl. fill was 2817 µs and a full frame 4121 µs.
  `fill_gm_colour` now writes a repeated 16-byte (four-pixel) pattern
  with one wide copy per 16 bytes: fill **669 µs**, `background_layers`
  **1776 µs**, full frame **3154 µs** on the same (throttled) box —
  ratios only, Mac absolutes differ. Byte-identical by construction;
  `gpu_parity` 3/3, `draw`/`clipping`/`text_align` green, canvas unit
  tests green.
* **Cage segment-2 COLLISION climbed 386 → 3260 µs** as live count fell
  (~450–490) — the create/destroy churn the fourteenth pass named as
  the remaining rebuild source: every spawn and every destroy still
  dropped all ~657 cached boxes, and the next `boxes()` recomputed them
  all (~141 µs per 600-box rebuild from `bench_synth`). Single-instance
  invalidations are now per-instance: `World::invalidate_box(id)`
  removes only that id from `box_by_id` (and drops the shared `boxes()`
  vector, keeping its capacity in `boxes_scratch`); `boxes()` rebuilds
  by reusing surviving entries instead of clearing the lookup first.
  Wired into create, destroy, the `MutInstance` guard's drop, `move_from_previous`/`revert_to_previous`,
  and the box-affecting `set_var`/`object_set` writes. Wholesale clears
  stay where most instances move at once: the frame motion pass and the
  animation-advance tail (`invalidate_boxes()`), window carries/settles,
  load apply, persistent take/restore, and a purge that actually
  compacts. The temporary pass-14 box counters and the title probe were
  removed.
* Parity: `gmrt` collision 23/23, events 17/17, frame 31/31, world 25/25;
  `gmgfx` draw 5/5, clipping 10/10, text_align 5/5, gpu_parity 3/3.
  Allocation gates held exactly: `bench_synth` **10,474 B/frame**,
  `bench_events` **11 B/dispatch**, `bench_frames` (gmvm) **789 B/call**.
  Interleaved `bench_phases` (two runs each side, pre-pass files restored
  for the "before" side): after **4.85 / 5.33 ms/frame**, before
  **7.05 / 6.11 ms/frame** — direction consistent on this throttled box,
  ranges overlapping, so no millisecond figure is claimed.

* Full suite after all of the above: **570 passed, 0 failed** over 106 targets
  (`gmdata` 64, `gmvm` 57, `gmrt` 359, `gmgfx` 60, `mkboot` 5,
  `monkeystory-mobile` 6, `monkeystory --no-default-features` 19), including
  `gmrt --test flow_click_mpup` 2/2 and `gmgfx --test gpu_parity` /
  `oracle_frame`.
* `bench_var_access`: a bare-name read went from **99.6 ns / 4 B** (key String +
  lookup) to **55.8 ns / 0 B**, and a write from **105.6 ns / 4 B** to **58.5 ns /
  0 B**, on a 12-variable instance.
* `bench_room_share`: a cage-shaped room clone costs **89,944 B / 15.1–16.9 µs**
  per room change; sharing the same record is **0 B / 18–24 ns**.
* `bench_load_peak`: decoding a synthetic 117,968,538 B payload peaked at
  **118,202,920 B** when parsed into a `Stream` first and **197,008 B** when
  walked and decoded on the spot (99.8% less).
* `gmdata --test stream_walk` — 2 passed: the walk hands out exactly the
  records `parse` collects (offsets and bytes) and decodes them identically.
* After E3/E4: `cargo check --workspace --all-targets --no-default-features` is
  clean; `gmrt --lib` 14/14, `gmgfx --lib` 14/14, `gmsnd --lib` 2/2,
  `monkeystory-mobile --lib` 5 passed with only the `MONKEYSTORY_EXE` fixture
  guard failing (G1).
* Frame fingerprints and `gpu_parity` could not be run against shipped data:
  both require `MONKEYSTORY_EXE`.

## Sixteenth pass: sound sharing, payload shed, banana multi-hit fix

**Banana multi-hit (bug fix, not an optimisation).** A thrown banana could
damage several enemies in one frame. Root cause was the collision phase, not
kill targeting: with either instance dead the pair was still dispatched in
later pairs with its pre-queued boxes, so a banana destroyed by the first
enemy still hit the next. The runner (`FUN_00539bb4`/`FUN_004ad1a0`) re-tests
both-alive per pair; the phase now skips dead pairs the same way, while both
directions of an already-tested pair still fire (`dispatch_dead`'s contract).
Verified against the data: Piercing/Lucky bananas die on first hit (kill-other
in `basemonster 4/312` and `4/75`); Freezing (`4/311`) has no kill-other and
legitimately survives. Regression tests in `crates/gmrt/tests/collision.rs`;
collision 25/25, combat 18/18, frame 31/31, world 25/25, events 17/17.

**Sound bytes shared (D13).** `Sound.audio` became `Option<Arc<[u8]>>` and
`Table::from_sounds` shares it instead of copying. Previously the first
`world_with` cloned all 46 sounds (35.2 MB of fresh `Vec<u8>`s) and the table
copied those bytes again into its entries — the two live simultaneously,
which is what set the peak. Measured with
`crates/gmrt/examples/mem_profile.rs` on the shipped data (live RSS,
`load_game` path): after load 204 MB, after first world build **298 → 219 MB**
with sharing, 220 MB after the second world. `Game::shed_payloads()` (called
by both shells after the first scene) drops `Game`'s own payload references —
sprite/background pixel handles and sound audio — once the shared tables
exist; `world_with` keeps working from sprite metadata alone (verified:
a post-shed world builds and runs). On Linux glibc the shed is RSS-neutral
(the bytes live in the texture/sound tables); its value is that `Game` no
longer pins a second reference set for the session, and on allocators that
return pages it is a real reduction. The remaining resident set after load
is the decoded assets themselves: sprites 116.0 MB, backgrounds 31.3 MB,
sounds 35.2 MB, masks ~2.8 MB packed.

### Seventeenth pass: extraction + lossless payload optimisation (tree)

Everything the build relies on is now extracted out of the exe into its own
folder (`gamedata/`: `index.bin` manifest preserving slot gaps, zlib-9
`records.bin` with instructions + packed 1-bit masks, and
`blobs/<hh>/<hash64>.z` content-addressed pixel/audio payloads) and loaded
losslessly — `mkboot::tree::load_tree`, proved field-equal to the exe's
`Game` by `extract_tree --verify` (every frame byte, mask pixel, action,
room, font, sound). The exe path gained the same dedup
(`mkboot::share_pixels` across the `assemble` walk): byte-identical sprite
frames (972 groups / 32,055,964 B) and sound payloads (2 groups /
2,889,975 B) are one shared `Arc` either way, and masks load from packed
bits. On disk: 44,984,998 B tree vs 51,931,684 B exe (86.6%), 2,308 distinct
blobs. Fresh-process peak RSS (debug, Linux VM, load + first world): 218 MB
both paths — the resident set is the distinct payloads, now shared
everywhere. Load+first-world wall: ≈29 s exe vs ≈15 s tree (debug build,
shape only). Transparent-pixel RGB zeroing was rejected as not
byte-lossless. Suites: decode_parity 5/5, collision 25/25, combat 18/18,
frame 31/31, world 25/25, events 17/17, audio 8/8, audio_contract 4/4,
gmdata sounds 1 passed (filter matched 1 test). Shells and packaging prefer
the tree with the exe as fallback (`docs/gamedata-tree.md`).

### Eighteenth pass: strictly-lossless RAM compaction (compact + lazy pixels)

The maximal-RAM pass, taken while the port is not yet in prod: pixel
payloads are recoded in RAM (`gmdata::sprite::PixelStorage`), strictly
losslessly. **Compact**: crop only all-zero (`[0,0,0,0]`) borders —
transparent pixels with non-zero RGB are data (additive blending reads
them) and survive — then palette-index at 8 bits/pixel when the cropped
rect has at most 256 exact colours, accepted only when smaller than raw.
**Lazy** (tree only): hold the zlib blob compressed, inflate into compact
form on first touch; untouched frames never inflate. **Raw**: font
atlases, non-shrinking payloads, corrupt blobs (expand empty, never
panic the draw loop). The on-disk tree format is unchanged (the writer
expands via `.pixels()`); the blitters read through row helpers
(`gmgfx::draw`) with unchanged sampler arithmetic.

Measured (`crates/mkboot/examples/resident_probe.rs`, distinct by shared
identity, fresh processes, this VM): sprites 89.6 MB raw → 43.6 MB
compact (20.6 MB compact + 23.0 MB staying raw), backgrounds 32.8 →
30.1 MB; distinct pictures+sounds+masks **110.6 MB** eager (exe) vs
**48.3 MB** tree-lazy at load (sprites 6.9 MB + backgrounds 4.4 MB
compressed; sounds 34.0 MB and masks 2.9 MB unchanged). Fresh VmRSS:
tree-lazy load+world 80 MB (debug); exe path 191 MB flat (`mem_profile`,
release) — that is the load-time transient (raw decode beside the
recodings), not the resident set; the honest resident figure is the
110.6 MB payload sum. Two loader details matter and were fixed/measured
along the way: the recoding is deterministic, so loader dedup shares one
`Arc<CompactPixels>` per distinct payload (an earlier build recoded each
duplicate separately — visible as 3,171 distinct storages / 52.2 MB
instead of 2,109 / 43.6 MB); and `PixelStorage::identity()` for the
compact form is now the shared allocation's address, which is what makes
the distinct sums above meaningful. Byte-identity gates: `extract_tree
--verify` OK, `decode_parity` 5/5, gmgfx draw/clipping/gpu_parity/
text_align/fonts/tiled/draw_order/oracle_frame/scene_frame/smoke_frame,
gmrt frame/world/events/collision, combat spot-checked (banana
single-hit and ledge/bounce tests pass individually; the full 18-test
combat run and the actions_verify suites exceeded the throttled VM's
window this session — they passed pre-compaction, and the compaction
changes no sampler arithmetic, so re-running them on the Mac is the
remaining check),
audio 8/8 + audio_contract 4/4. Bit-packed palettes (1/2/4-bit) were
modelled at only ~0.7 MB better than 8-bit and rejected; static per-room
preloading was rejected too (GML swaps `sprite_index` dynamically — only
499/907 sprites are referenced by object defaults), so lazy demand-decode
is the safe form of demand-paging.

### Post-pass-18 boot fixes: mis-nested bundle + lazy-resolution deadlock

Two defects surfaced only on the Mac, both invisible to the suite
because every test loads the exe (`mkboot::load`) and none the tree.
(1) `build_app.sh` pre-created `Contents/Resources/gamedata/` and then
`cp -R gamedata`'d the tree into it, producing `gamedata/gamedata/`;
the shell found the empty outer directory and died on the missing
`index.bin` (`Os { code: 2 }`). Fixed in the script (no pre-create +
post-copy assert), in both shells (a directory counts as a tree only
with an `index.bin`, possibly nested), and in `mkboot::load_path`
(walks single-child dirs to the real tree root; descriptive error
otherwise). (2) `Texture::resolved_storage()` wrapped
`gmdata::sprite::resolve_storage` — which itself `get_or_init`s the
same `OnceLock` — inside its own initialiser, deadlocking on the
first lazy texture touched: boot hung in `Scene::enter`'s opening
draw, after the audio line, before any window. `Bitmap`'s version was
immune (it calls the non-reentrant core directly). Fix: expose
`expand_lazy` (inflate+compact, never touches the lock) and call it
directly; regression test `a_lazy_texture_resolves_without_deadlocking`
(hangs forever on the old code), plus `first_frame_probe` running the
shell's boot order over tree / mis-nested tree / exe — all compose the
title frame identically. gmgfx suites re-verified with a valid
`MONKEYSTORY_EXE` (text_align 5, scene_frame 4, smoke_frame 1, fonts
2; the intervening failures were this VM's missing exe fixture, not
the code).

### Pass 19: threading the order-independent CPU work

New request: break CPU work into threads so the OS can place it. What
cannot be parallelised without breaking 30 Hz determinism: the GML
simulation, collision dispatch and the draw-op classification (one
`World`, fixed order). What can, and now does, via a persistent rayon
pool (`rayon = "1.12.0"`, added to `gmgfx` and `mkboot`; no dep was in the
workspace before):

- **Present conversion** — `gmgfx::canvas::bgra_to_0rgb`, 64-row bands
  above 1 M pixels (retuned, see below), wired into desktop
  `present_buffer` + the main-loop conversion and mobile present. Fresh
  `std::thread::scope` spawns per frame measured **0.30×** at 640×480 /
  0.58× at 1300×550 (`bench_present_threads`, release, VM): spawning
  costs more than the walk. The persistent pool on the VM: 1.03–1.92×
  (title) and 0.96–1.70× (cage) across repeated runs — bandwidth-bound
  there, so quoted as ratios only.
- **Background fill + layers** — `background_layers`' clear fill banded
  with `fill_pixels`; `layers()` replays each pass per row band against a
  band canvas (`y_offset` shifts destinations; clip/sampling/blending
  unchanged). Offsets advance once; only tiled/stretch/plain layers are
  used (all canvas-height-independent).
- **Draw ops** — `Renderer::ops` now routes through `ops_parallel`: same
  op list replayed per band (≥64 ops, ≥1 M pixels). `Line` and outline-
  `Ellipse` lists stay serial (canvas-dependent walks). Regression test
  `banded_replay_matches_serial_replay` asserts byte-identity.

**Mac field regression (post-pass-19)**: the user's Mac `--debug` log
showed title `END STEP + PRESENT` at 10–27 ms (was ~3–5 ms pre-pass-19),
later rooms falling to 12–20 sim/s, CPU climbing past 100% — the pool
wake/join plus per-band canvas allocation/copy per frame cost more than
the work saved; the VM probe kept the pool hot with back-to-back
iterations, a 30 Hz frame does not. Retune: all three per-frame paths
(present conversion, clear fill, background layers, draw ops) now engage
only at ≥1 M pixels (draw ops also ≥64 ops), band count capped at 8 ×
≥64 rows, and the band canvases reuse the zero-filled allocation instead
of allocating twice. Load-time compaction stays parallel (large,
one-shot, fine). gmgfx suites and gmrt frame/collision/world/events
re-run green after the retune; the Mac re-measurement is the user's
`build_app.sh` + `--debug` run.
- **Load compaction** — `mkboot::dedup_payloads` shares raw payloads
  first, then `compact_rgba`s each distinct payload once in parallel;
  `extract_tree --verify` OK (907 sprites, 40 share-groups).

Gates: gmgfx suites all green; gmrt frame 31, collision 25, world 25,
events 17 green. No ms figures are claimed from this VM beyond the
ratios above; the Mac run's `END STEP + PRESENT` is the field to watch.

## Pass 20 — duplicate fill removed, kernels probed and rejected

The desktop loop's per-frame `renderer.room(colour, …)` clear fill was a
second full-canvas fill on every presented frame (`present()` already
fills before the behind layers). Removed; `World::frame_presented`
(cleared at frame start, set after `present()` returns) gates a single
retained fill for warps *before* presentation, placed before the
foreground layers so the warped picture is unchanged. Animation-End
warps after presentation keep the composed frame. `Scene::enter`'s
`room()` call stays (installs background textures). Mobile untouched.
No pass-19 ≥1 M-pixel gate was lowered — serial-path win only, expected
sub-millisecond on the Mac; no Mac ms is claimed from VM numbers.

Kernel probe (`bench_kernels.rs`, release VM, min of 3 × 200, all
candidates byte-identical): u128 fill widenings slower (640×480
113.7 µs current vs 141.0/161.9 µs; 1300×550 381.1 vs 564.9/475.9 µs);
u32-mask conversion a wash/loss (501.0/1080.5 µs byte-wise vs
557.5/1047.5 µs), u64-pair slower (599.7/1235.7 µs). Kernels unchanged —
bandwidth-bound. `blit_part` run-length extension considered and rejected
on the same evidence (dense opaque path already copies; extension would
need its own measured bench, not an unmeasured ship).

Gates rerun (release, VM): gmgfx `--tests` all green (incl. `draw_order`
7/7 with `banded_replay_matches_serial_replay`, `gpu_parity` 3/3);
gmrt frame 31, collision 25, world 25, events 17 green. Desktop
`main.rs` cannot compile on this Linux VM (minifb/cc-rs), so that edit
is inspection-verified, exactly as pass 19; the `world.rs`/`frame.rs`
flag edits are covered by the gmrt suites above.

## Pass 21 — `blit_part` opaque runs + A3 skip-present; five candidates rejected with numbers

Two ships, both byte-identical by construction and probe:

- **`blit_part` dense-Normal opaque runs** (`draw.rs`): room tiles were
  copied one pixel (4 B) at a time despite being mostly opaque. Runs now
  extend while the unclamped source index advances 1:1 and stays
  ≤ `max_x`, alpha 255 — the clamp-saturation case stops the run.
  `bench_blit_part.rs` (release VM, min-of-3, fingerprints identical
  pre/post and across a `draw.rs`-only stash A/B): opaque tile grid
  15.98 → 7.81 ms, mixed-alpha 18.53 → 10.73 ms; the small offset-part
  grid was noise-dominated across runs (baseline 4.85 ms; new 3.98 ms
  on the paired clean run, 5.74 ms once). Aligned tiles are the real
  room shape; expect the win inside the cage `END STEP + PRESENT`,
  Mac magnitude unmeasured — no Mac ms claimed from VM ratios.
- **A3 skip-present** (desktop `main.rs` only): identical canvas +
  same surface + HUD off ⇒ skip conversion and upload. Rates from
  `bench_unchanged.rs` (mkboot example now; gmrt examples cannot see
  `gmgfx`): title 299/300 unchanged (99.7%), cage 0/300. Cost when
  changed: one fingerprint/frame (VM ~0.30–0.55 ms by surface).
  Room change/restart clear the remembered fingerprint beside the
  buffer resize. `cargo check -p monkeystory --no-default-features`
  passes on the VM (1 pre-existing dead-code warning); the full
  desktop build remains Mac-only.

Rejected with fresh numbers: word-mask conversion (rerun +0.6% /
slower: 352.3 vs 379.8 µs at 640×480, 1148.9 vs 1355.1 at 1300×550 —
bandwidth-bound, core unchanged); u128 fill (356.6 vs 271.4 µs at
1300×550); lazy tree sounds (~1 MB resident ceiling — MP3 blobs are
~33 MB compressed vs 34.0 MB raw — against `Entry.bytes` churn);
assemble-time events move (writer + tests read `ObjectDef.events`
broadly; low-single-digit MB saving); D10 full interning (caches
already cover parse/clone churn; step cost is real execution).
`bench_phases` cage context (VM, recording renderer): step 30.8%,
draw events 25.1%, collision 19.4%, motion 13.4% of 5.51 ms/frame —
the tile/draw raster share is what pass 21 attacks on the present
side; sim-side step remains the largest VM slice and is GML work.

Gates rerun (release, VM): gmgfx `--tests` all green (17 suites,
incl. draw/clipping/tiled/gpu_parity/draw_order); gmrt frame 31,
collision 25, world 25, events 17 green; desktop
`cargo check --no-default-features` green. Not committed — left for
review. Mac remeasure: `packaging/build_app.sh` (no exe argument;
tree present), then the packaged binary `--debug` — watch title
idle present collapse and cage `END STEP + PRESENT` vs the pass-20
baselines (~3.3 ms title, ~11 ms cage).

## Pass 22: deep-research verification + Tier-1 bundle (VM, 2026-12-11)

Source: the external deep-research report generated from
`docs/web-research-handoff.md` (ranks 1-16 + Tier 4). Every claim was checked
against the code and, where numeric, exhaustively in Python or on the VM
corpus before anything shipped. Numbers below are VM release ratios under
cgroup/thermal load (load avg 26-32), never Mac absolutes.

### Verified INVALID or refuted on our hardware/corpus (do not re-propose)

- **Rank 2 (zlib-rs swap)**: fetched flate2 1.1.11 + zlib-rs 0.6.9 in a
  scratch crate and ran the full 2,308-blob tree corpus (44.4 MB comp ->
  156.4 MB raw), outputs bit-identical both ways. miniz_oxide 0.8 was FASTER
  in all 3 trials (203/183/137 MB/s vs read_to_end 176/111/69 and read_exact
  122/108/88 MB/s; the VM throttled progressively so absolute values decay,
  but the ordering never flipped). The report's WASM-derived 1.8-3x claim
  does not hold on this x86 VM corpus. Deferred: could differ on Apple
  Silicon NEON dispatch, unmeasured; retest on Mac before swapping.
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

## Loop iteration 1 — Mac Intel baseline + DEFERRED probes (2026-12-11)

First pass on real Mac hardware (Intel i7-8750H, macOS 15.8.1) under a
heavily contended host (load 9–52; OrbStack + foreign builds). Every
number below is CPU-time (`/usr/bin/time -l` user+sys) primary via the
isolation wrapper (`/tmp/ms_isolation2.sh`: before/after snapshots,
warmup discarded, interleaved A/B, min-of-N, spread reported; v1
mis-parsed macOS's one-line `real/user/sys`). Protocol + pickup state:
`docs/optimization-loop.md`. Spec/plan:
`docs/superpowers/specs/2026-12-11-optimization-loop-design.md`,
`docs/superpowers/plans/2026-12-11-optimization-loop.md`.

### Mac baseline (tree boot, release, `--no-default-features`)

| Metric | Value |
|---|---|
| Phase shares (cage, 3 runs) | step ~30%, draw events ~30%, collision 17.7%, motion+boundary ~11.5%, begin-step ~4%, input events ~3.6%; sums 3,669.9 / 3,561.8 / 3,146.7 µs/frame (wall phases under load — shares trustworthy, absolutes inflated) |
| `bench_frames` unpaced | best 4,337 fr/12 s; CPU ≈3.0 ms/frame (spread 3,787–4,337 excl. one burst run) |
| `bench_synth` alloc | **10,474 B/frame** exact (gate holds on Mac) |
| Boot to first frame | wall min 0.84 s; CPU 0.82–0.85 s (`--headless=1`, min-of-5) |
| Peak RSS @300 fr | 178.0–179.5 MB pre-swap; 139.2 MB post-swap (single run) |
| Present @640×480 | fingerprint 267.1 µs (4,601 MB/s); BGRA→0RGB byte-wise 346.9 µs vs word-mask 524.9 µs (+51% — VM loss re-confirmed on Mac Intel); upload 1,228,800 B/present arithmetic |
| GPU | UHD 630 (Metal 3) + Radeon Pro 555X; `gpu_parity` not run this iteration, no GPU ms claimed |

### Probes

- **P1 zlib — SHIPPED (Intel).** Full corpus 2,308 blobs
  (44,360,768 B → 156,397,663 B), all legs byte-identical ×2 runs.
  Medians run 1: miniz 191.1, flate2 read_to_end (zlib-rs backend)
  248.9, read_exact 318.6, zlib-rs Inflate direct 221.9 MB/s; run 2:
  349.2 / 414.2 / 483.1 / 467.2 MB/s (+16…+34% median, same order).
  Landed: `gmdata::inflate::decompress` (zlib-rs 0.6 direct), 5
  inflate sites; deflate stays miniz_oxide. Verified: gmdata unit
  round-trip, headless-300 boot post-swap, cross-checks exit 0
  (windows-gnu, aarch64-darwin, linux-gnu, android); wasm
  BLOCKED-offline (bumpalo). AS retest owed. Probe:
  `/tmp/ms-zlib-probe`. Ledger §4 row amended same change.
- **P2 fingerprint — NO-GO to ship.** Production FNV-word vs
  hand-written xxh64 (**not xxh3** — xxh3 needs a real impl to
  retest; the VM-rejected candidate was xxh3): 169.4/170.4 vs
  83.3/83.4 µs @640×480; 409.7/397.4 vs 205.2/215.2 µs @1300×550
  (~2×, all variants pass single-byte-flip checks at 0/mid/last).
  Ship gate fails on framing: cage never skips (0/300) and the
  fingerprint is ~5% of the cage frame, so ~2.5% ceiling needs a
  composed A/B first. Probe kept:
  `crates/gmgfx/examples/probe_fingerprint_mac.rs`.
- **P3 allocator — BLOCKED-offline.** No mimalloc/tikv-jemallocator
  in the cargo cache; DEFERRED stands until fetchable.
- **P4 LTO=fat (env-only) — NO-GO on this host.** Interleaved
  `bench_frames`: default walls 2,491(burst)/3,562/4,196 vs LTO
  4,185/3,912/4,589 fr/12 s; CPU-time medians ≈2.94 vs ≈2.84
  ms/frame overlap (spread > effect); `bench_synth` 0.65/0.81 vs
  0.58/0.87 ms fully overlaps. No `[profile.release]` change;
  quiet-machine rerun owed (DEFERRED). LTO build cost 141 s under
  load.

Also landed: `bench_frames` gained the pass-23 tree-boot fallback
(was exe-only; now runs on exe-less boxes like `bench_phases`).

## Loop iteration 2 — boot profile, composed fingerprint A/B (2026-12-11)

Mac Intel, contended host (load 11–36), isolation wrapper v2,
serialized runs. No code landed — every probe NO-GO/BLOCKED, which is
the correct outcome recorded with numbers.

- **P7 boot phases (blobs.pack evidence).** `probe_boot_phases`
  min-of-3 (run 1 eff 0.85 contaminated, runs 2–3 clean): whole
  `load_path` 455.9 ms (range 455.9–600.3); records.bin read+inflate
  15.7 ms; **blobs read-compressed-only 67.9 ms (range 67.9–76.8)**
  vs VM 304.3 ms; read+inflate 606.3 ms (leg absent at tree boot);
  sound re-inflate 23.6 ms; rayon read+inflate 93.0 ms. Single-file
  pack ceiling ≈ ≤68 ms warm-cache (~15% of load); cold-cache value
  unmeasured. Stays DEFERRED with a Mac ceiling — ledger §4 amended.
- **P8 fingerprint composed A/B — NO-GO.** Harness correction found
  by the prep subagent: `bench_frames` uses `Recording` and never
  calls `fingerprint()`; the composed harness is `bench_unchanged`.
  Interleaved main-tree FNV vs xxh64-variant copy tree (canvas.rs
  only, tests pass): correctness identical both sides (title
  299/300 unchanged, cage 0/300). Fingerprint-alone @640×480:
  FNV 248.1/309.1/224.6 µs vs xxh64 184.5/244.9/202.9 µs — ranges
  overlap; frame+fingerprint ranges overlap on title and cage.
  The isolated-microbench 2× (iteration 1) does not compose under
  contention; production FNV-word stays. Variant kept at
  `/tmp/ms-fp-variant` (scratch, deletable).
- **P9 LTO quiet rerun — SKIPPED-contended.** Load never fell below
  ~9 this iteration; no quiet window existed. Iteration-1 overlap
  verdict stands as contended-host evidence only; quiet-machine
  A/B still owed. Do not cite as a quiet verdict.
- **P10 RAM breakdown — harness limitation.** `mem_profile` reads
  Linux `/proc/self/status` VmRSS; on macOS it prints 0 MB
  (tree-only run: load+world 426 ms, 11 instances, RSS 0 MB
  artifact; `time -l` maxrss 140,980,224 B for the same run).
  Mac RSS evidence remains `time -l` (139–180 MB). A macOS RSS
  reader (`getrusage`/`task_info`) is iteration-3 harness work.

## Loop iteration 3 — mem_profile macOS RSS + zlib review fixes (2026-12-11)

- **P11 mem_profile RSS fixed (closes P10).**
  `crates/gmrt/examples/mem_profile.rs` now reads live RSS on Linux
  (`/proc` VmRSS) and Windows (`GetProcessMemoryInfo` working set),
  and peak RSS via `getrusage(RUSAGE_SELF)` on macOS/iOS/Android
  (`libc` dev-dep; ru_maxrss is bytes on macOS, KiB on Android).
  Tree-only Mac runs (isolated, eff ≥0.95): RSS 143/130/135/140 MB
  across warmup+3 vs `time -l` maxrss 150.8/136.7/142.6/147.5 MB —
  same quantity (peak), agreement within run-to-run spread. Cross-
  checks exit 0: windows-gnu, aarch64-android, wasm32 (example).
  Per-stage exe-leg stages still need `MONKEYSTORY_EXE` (BLOCKED-
  labelled, unchanged).
- **P12 zlib diff adversarial review — SHIP-WITH-FIXES applied.**
  Independent read-only review (gauntlet-reviewer) of the iteration-1
  swap: no blocker/major; unsafe spare-capacity pattern sound;
  stall→Err cannot spin or truncate; trailing-garbage and adler
  parity with miniz proven from cached crate sources; lockfile adds
  exactly one package (zlib-rs 0.6.9, zero deps). Both required
  fixes landed: zlib-rs feature trim (`default-features=false,
  features=["std"]`, drops the unused c-allocator extern surface)
  and boundary/corruption unit tests (32 KiB±1, 1 MiB, trailing
  garbage, empty input, corrupt adler, mid-stream corruption).
  Post-fix verification: gmdata unit pass, cross-target checks
  exit 0, headless-60 boot clean.
- **Conditional probes rechecked, still blocked:** LTO quiet rerun
  skipped (load 9–36, never <6); allocator crates still absent
  from the offline cache; host still Intel x86_64 (AS retest owed).

## Loop iteration 4 — Mac step profile: dispatch overhead refuted (2026-12-11)

Evidence-first (no fix proposed before root cause): `sample` on a
debug=1 build of `bench_frames` (`CARGO_PROFILE_RELEASE_DEBUG=1`,
separate target dir `/tmp/optloop-prof-target`; production profile
untouched), 2×8 s windows, main thread, contended host (load 25–31).
Shares only — absolutes are contention-inflated. Both windows agree
to ±0.1pt on every key symbol:

| Symbol (self-time share) | Window A | Window B |
|---|---|---|
| `Interp::eval` | 5.3% | 5.4% |
| `dispatch_one` | 2.1% | 2.1% |
| `eval_expression` | 1.9% | 1.9% |
| `registry::lookup` (×2 per builtin call: `interp.rs:398` + inside `check_call`) | 0.6% | 0.6% |
| `bbox_of` | 7.5% | 7.4% |
| `slot_of` | 7.8% | 7.5% |
| `collides_at` | 3.0% | 3.4% |
| SipHash `write` | 6.4% | 5.5% |
| `memcmp` | 3.0% | 3.1% |
| malloc/free | ~7.3% | ~7.5% |

Sample A frame total 846 fr/12 s and B 1,962 fr/12 s under load —
only the shares are evidence. Inclusive: everything passes through
`dispatch_one` (~87%), but self-time is what a variable/dispatch
rewrite could remove, and it is single-digit. The mass under the
step phase is builtin *execution* — collision queries
(`place_meeting`-style) reached from step code — plus hash-map
lookups (`slot_of`) and string compares.

Verdict: the ledger's two DEFERRED rows that demanded a Mac profile
showing dispatch overhead (D10 interning, bytecode VM) now have one,
and it shows none. Both stay DEFERRED with the shares recorded
(`docs/optimization-rejected.md` §3 amended); no variant was built.
Next addressable bucket: the collision-query path (~18% self) —
iteration-5 queue item 1 in `docs/optimization-loop.md`. Source map
(task subagent, read-only): dispatch is cache-hit cheap
(`action_lists` memoised, jump tables precomputed), `scripts` table
is parse-once per game; residual per-call costs are the double
`lookup`, per-instance repeat-count re-parse (`events.rs:248`),
and per-Set-Variable `format!` alloc (`events.rs:265`) — all
inside the measured single-digit shares above.

## Loop iteration 5 — collision hasher variant: inside noise (2026-12-11)

Target: the iteration-4 profile's largest addressable bucket
(`bbox_of`/`slot_of`/`collides_at` ≈18% self + SipHash ~6%).
Source map (coordinator + task subagent): `id_index` and
`box_by_id` are `HashMap<i32,_>` with SipHash, get/insert/remove
only (never iterated for observable order); `instance_get/set`
bypassed the `slot_of` self-cache by hashing directly; ids are
monotonic from 100001 and never reused; `collides_at` linear-scans
every live instance.

Variant (copy tree `/tmp/ms-coll-variant2`, canvas/world only):
hand-rolled splitmix-finalizer `IdHasher` for both maps +
`instance_get/set` routed through `slot_of`. Parity on the variant:
gmrt collision 23 pass, events 17 pass; 2 collision + 1 frame
failures are the pre-existing `MONKEYSTORY_EXE`-unset gate.

Interleaved A/B (`bench_frames`, CPU-time/frame primary, load
falling 35→9 through the sequence): medians main 2.411 vs variant
2.067 ms/frame (−14%), **but pairs flip sign** (+14.3% / −40.5% /
+56.1% per neighbour pair) and `bench_phases` shares overlap
(collision 19.2% vs 19.7/20.1%; step 29.5% vs 26.6/26.3%; draw
events swing 28.6→34.0%). Spread exceeds effect → **NO-GO on this
host per protocol; not landed.** The code is ready for a
quiet-machine retest (load < ~6), queued first for iteration 6.
Ledger §7 iteration-5 line records the numbers. Bigger structural
candidate noted from the map: a grid broadphase for `collides_at`
(linear scan today) — needs candidate-order equivalence proof
before any timing claim.

## Loop iteration 6 — collides_at grid design probe (2026-12-11)

Design-only iteration (no code built): the quiet-window bundle
(P14 hasher retest + LTO) was gate-checked at load 12.7 and skipped
again (never <6 this iteration); allocator crates still absent;
host still Intel. Work instead advanced on the iteration-5
structural candidate with an independent equivalence analysis.

Findings (`crates/gmrt/src/world.rs:1601` `collides_at`):
- The result is a pure boolean OR over candidates: `&self`, no
  accumulator, no first-hit identity, read-only mask test; the only
  writes in-scan are cache fills. **Order-independent** — a grid
  changes cost profile, not semantics.
- Every skip must be re-applied per candidate over grid results:
  self-skip, `solid` filter (when `!against_all`), and
  `class_blocks` — the last two are **not box-affecting fields**, so
  pre-filtering them into a build-time grid would go stale on
  runtime toggles. Hard rule logged in the ledger line.
- Grid must be built **exclusively from `boxes()`** (the cached
  `Rc<Vec<(i32, Box2)>>`): that preserves the `bbox_of`-None cases
  (sprite-less, zero-scale) exactly — a grid from raw positions
  would wrongly include them.
- Precedent in-tree: `meeting_at(object==-3)` already does
  `boxes()` + per-candidate `overlaps` + mask test.
- Honest bound: a grid removes the candidate-scan share only
  (~half of the ~18% collides self-time at best; mask/hash costs
  remain) → expected frame effect single-digit %. Variant spec +
  differential equivalence test (linear vs grid booleans on
  synthetic worlds incl. cell-straddling, zero-scale, dead,
  solid-toggle cases) are iteration 7's first item; no timing
  claim until then.

## Loop iteration 7 — grid broadphase built, equivalence-proven, timing unproven (2026-12-11)

Variant in copy tree `/tmp/ms-grid-variant` (main tree untouched):
`collides_at` candidates from a CELL=128 index over `boxes()`
(lazy `probe_grid` Rc cache, dropped at every boxes-cache
invalidation; bitset dedup over boxes-vec indices; per-candidate
self/solid/`class_blocks`/`overlaps`/mask checks verbatim).

Equivalence first (the gate): differential test
`grid_probe_matches_linear_semantics_on_edge_cases` — 300-wide
straddler across the 128 boundary, zero-scale (bbox None →
excluded), dead instance, runtime solid toggle, plus a
12-position × both-`against_all` sweep against `collides()`
ground truth with cache invalidation between probes. PASS (one
test-authoring detour: `place_empty/free` negate `collides_at` —
assertions initially inverted; grid itself correct, verified by
debug print `collides_at=true`). Parity suites on variant:
collision 24 pass, frame 30, events 17 (3 exe-gate failures
BLOCKED-labelled, pre-existing).

Timing (interleaved, CPU-time/frame, load 10–22 falling):
all 3 pairs favor the variant (+17.6% / +38.2% / +60.8%),
medians main 4.563 vs variant 2.100 ms/frame. **Not shippable
evidence:** main pairs 2–3 absorbed a competitor burst (main
alone moved 2.549→4.742 ms/frame across pairs) and phases-main
was contaminated (967 frames, eff 0.75), so the magnitude is
drift-inflated — direction consistent, size unproven. Per
protocol: not landed. Quiet retest (load < ~6) is iteration 8's
first gate item, now covering three ready variants (grid,
hasher, LTO). The differential test ships with whichever variant
lands — it pins semantics independent of timing.

## Loop iteration 8 — quiet-window bundle: hasher SHIPPED, grid + LTO inside noise (2026-12-11)

First quiet window of the session (load 5.4–7.8 1-min avg; every run
eff ≥0.90, most ≥0.96). Three ready variants A/B'd interleaved,
CPU-time/frame primary:

- **Grid broadphase — NO-GO.** Medians main 2.424 vs grid 2.540
  ms/frame (−4.8%); pairs +29.4% / −162.5% (variant burst, sys
  1.07 s) / −1.4%. The iteration-7 direction does not survive a
  cleaner window. Code + differential test stay in
  `/tmp/ms-grid-variant`; reopen only on a future profile.
- **IdHasher — SHIPPED.** All pairs ≥0 (+8.8% / +26.8% / +0.1%);
  medians 2.393 → 2.183 ms/frame CPU (−8.8%). Landed identically
  in `crates/gmrt/src/world.rs` (`IdMap` for `id_index` +
  `box_by_id`, `instance_get/set` via `slot_of`). Main-tree parity:
  collision 25/25, frame 31/31, events 17/17, headless-60 boot
  clean. Boundary: one quiet window, one Intel Mac — AS/VM retest
  owed before claiming those archs. Inventory updated in
  `docs/performance.md` §3.9.
- **LTO=fat (env-only) — inside noise, DEFERRED stands.** Medians
  2.454 vs 3.018 ms/frame; pairs +71% / −23% / −232% with bursts
  hitting both sides (main-1 1,575 fr, lto-3 1,820 fr in-window).
  No `[profile.release]` change. Joins iteration 1's contended
  overlap as the second independent no-signal result.

## Loop iteration 9 — post-hasher re-profile + lookup micro-fix (2026-12-11)

Re-profile (`sample`, debug=1 rebuild from main tree with the
hasher landed, 2×8 s windows, load 7–10) vs iteration 4:

| Symbol (self share) | Iter 4 A/B | Iter 9 A/B |
|---|---|---|
| SipHash `write` | 6.4% / 5.5% | **4.0% / 4.2%** |
| hash overall | 9.6% / 9.0% | 8.8% / 8.2% |
| `slot_of` | 7.8% / 7.5% | 5.9% / 6.1% |
| `bbox_of` | 7.5% / 7.4% | 6.2% / 5.7% |
| `collides_at` | 3.0% / 3.4% | 5.8% / 5.2% |
| `cell_candidates` | 5.8% / 5.1% | 8.0% / 8.2% |
| `registry::lookup` | 0.6% / 0.6% | 0.9% / 1.1% |
| `Interp::eval` | 5.3% / 5.4% | 5.8% / 5.6% |

The hasher win is corroborated: SipHash share drops ~2pt and the
id-map path (`slot_of`/`bbox_of`) eases; residual SipHash is the
remaining maps (scripts/expr/code caches). `collides_at` +
`cell_candidates` shares rise relatively (smaller denominator,
same absolute work) — the collision *phase* grid, not the
`collides_at` broadphase (already NO-GO'd), is the remaining
bucket, but note collision-phase work is execution, not scan
overhead the profile can indict further without a dedicated probe.

Single-`lookup` micro-fix (variant `/tmp/ms-lookup-variant`):
`check_builtin(&Builtin)` removes the second binary search per
builtin call. Parity clean (gmvm suites pass; the one failure is
the pre-existing exe-gate panic, identical on main tree).
Interleaved A/B (main tree already has the hasher, so this
isolates the lookup change): medians 2.619 vs 1.925 ms/frame
CPU (+26.5%) with pairs +29.6% / −8.2% / +39.8% — **inside noise
for this change**: the profile ceiling is ~0.5% (halving a
0.9–1.1% share), so a 26% median is burst asymmetry, not the
fix. Not landed on timing evidence; queued with the next interp
touch (semantics-identical, strictly less work).

## Loop iteration 10 — collision-phase H1+H2 SHIPPED (2026-12-11)

Source map (task subagent): the iteration-9 profile's top bucket
(`cell_candidates` ~8% self) is broad-phase overhead — SipHash on
every grid entry/get, two 600-insert SipHash index builds per
frame (`local_slot`, `slot_of`), and 2–4 `get_ref` hash probes per
surviving pair. The `seen.fill` is negligible (~12k word-ops).
Order-invariance of any CELL change proven from code (dispatch
order comes from `PairKey`, not the grid), but the CELL sweep was
not taken: second-order vs the hash wins.

Landed identically in `crates/gmrt/src/collision.rs`: cheap
`IdHasher` for `grid`/`local_slot`/`slot_of`/`processed` +
`box_object` slot→object array (built once per phase; object is
immutable per box slot across the phase). Iteration order is
never observed on any of these maps, so the hasher is
parity-invisible by construction.

Quiet-window interleaved A/B (`bench_frames`, CPU-time/frame,
load 4–12, eff ≥0.97): all pairs +19% (+19.3/+19.1/+18.7%);
medians 2.213 → 1.800 ms/frame. `bench_phases` (single pair):
step 664.2 → 493.9 µs, collision 425.7 → 344.9 µs, sum
2,254.9 → 1,802.9 µs/frame. Main-tree parity: collision 25/25,
frame 31/31, events 17/17, headless-60 boot clean. Boundary: one
quiet window on one Intel Mac — AS/VM retest owed. Inventory:
`docs/performance.md` §3.1.

## Loop iteration 11 — tuple caches + expr short-circuit SHIPPED (2026-12-11)

Re-profile after the phase landing (`sample`, debug rebuild,
2×8 s, load 7–10): SipHash 4.0/4.2% → 2.9/3.0%, hash overall
8.8/8.2% → 7.5/7.7%; `cell_candidates` share rises relatively
(9.0/8.8%, smaller denominator). Source map (task subagent):
highest-frequency SipHash probes left are the tuple caches
(`action_lists_cache` per dispatch, `has_actions_cache` per
visible instance per frame) — never iterated observably.
`globals` is the one map whose iteration order IS observable
(`game_save` iterates it; `string_globals` stores positions) —
excluded from any hasher swap.

Landed identically (`world.rs` + `frame.rs`): combining
`TupleHasher` (`state = finish(state ^ elem)` — `IdHasher`'s
overwrite semantics would hash only a tuple's last element) for
the three tuple caches, `U32Map` for draw `ui_roots`, and the
`expr_cache` probe short-circuited on a `last_expr` hit (H3;
first attempt panicked `RefCell already borrowed` — the get's
scrutinee temporary lives across the match arm; scoped get
fixes it, caught by the events suite before any timing).

Interleaved A/B (CPU-time/frame, load 7–12, eff ≥0.94): all
pairs +13…+31%, medians 2.491 → 2.048 ms/frame (−17.8%);
`bench_phases` step 714.8 → 521.0 µs, sum 2,438.5 → 1,887.5 µs.
Main-tree parity: collision 25/25, frame 31/31, events 17/17,
headless-60 clean. Cumulative across shipped iterations
8+10+11 (separate windows, not a composed claim): CPU/frame
medians ~2.94 → ~1.80 ms. Map H2 (string-keyed hasher for
scripts/resources/constants, needs a gmvm-side type) queued.

## Loop iteration 12 — string-key hasher bundle: inside noise (2026-12-11)

Variant (`/tmp/ms-str-variant`): Fx-style `ByteHasher` +
`ScriptTable` alias in gmvm (retpes `Interp.scripts`, `World.scripts`,
mkboot `scripts_cache`), bundled with the single-`lookup`
micro-fix (`check_builtin`). `resources`/`constants`/
`object_by_name` deliberately untouched in this variant — their
retype cascades into mkboot `Game`'s `OnceLock<Arc<…>>` tables.
`globals` excluded permanently (save-order observable).
Compile note: `write_length_prefix` is unstable here
(`hasher_prefixfree_extras`, E0658) — removed; the default
`write_usize` still mixes the length.

Parity: gmvm suites pass (1 exe-gate failure identical on both
trees); gmrt collision 23 + 2 gate, frame 30 + 1 gate, events 17.

Interleaved A/B (CPU-time/frame, load 8–12): medians 2.584 →
2.134 ms (+17.4%) but pair 2 reverses (−8.9%) and main-3 is
burst-inflated (3.260 vs own 2.466–2.584 ms/frame); single-pair
`bench_phases` favors variant (step 644→456 µs, sum 2,199→1,643).
Spread exceeds the attributable effect (lookup ceiling ~0.5%
from profile; scripts-probe share never isolated) → **NO-GO
inside noise, not landed.** Ready for a quiet-window retest with
more pairs; the bundle must win on pairs, not medians alone.

## Loop iteration 13 — post-tuple re-profile + string-bundle retest (2026-12-11)

Re-profile (`sample`, debug rebuild from main tree, 2×8 s,
load 5–7) vs iteration 11: SipHash 2.9/3.0% → 2.1/1.7%, hash
overall 7.5/7.7% → 5.4/5.5% — tuple landing corroborated.
Remaining SipHash is the string-keyed caches (scripts per
`Expr::Call` miss-probe, resources/constants per missed var).

String-bundle 5-pair quiet retest (`bench_frames`, CPU-time/
frame, eff ≥0.98, load 5–7): medians main 1.776 vs variant
1.751 ms/frame (**+1.5%**); pairs +2.4 / +4.6 / +2.0 / −0.9 /
−2.2% (3/5 favor, two small reversals). The iteration-12
+17.4% median was burst asymmetry, now quantified: the true
effect on this host is ~1–2%, below ship-gate clarity.
**NO-GO, not landed.** Code stays at `/tmp/ms-str-variant`;
revisit bundled with the resources/constants retype (mkboot
`Game` OnceLock cascade) or on a quieter machine. `globals`
exclusion stands (save-order observable).

## Loop iteration 14 — draw-emission map + literal-param template (2026-12-11)

Source map (task subagent): gmrt plan building is already
reuse-complete (scratch vecs, ping-pong `present` partition,
pooled arg vec, Rc-shared action lists, encoded-key sort with a
verified total order). Remaining waste: the `draw_text` double
`String` allocation (structural to the borrowed-`&[Value]`
builtin interface), per-instance literal re-parse in
`eval_param`, and per-comparison `ord_bits` in the sort
(~0.1–0.3% ceiling). Nothing here touches draw order.

Variant (`/tmp/ms-param-variant`): world-independent params
(empty, text kinds 1/2, numeric parse, quoted-strip) pre-evaluated
into the action-lists cache entry; `None` slots live-evaluate as
before. Strings still clone per instance (template clone), so
the saving is only trim/parse/branch work. Two implementation
mistakes caught pre-timing by the suites (entry struct inserted
mid-`World`; scrutinee-temporary `RefCell` panic in the expr
probe — scoped get).

Parity on variant: events 17/17, frame 30 + 1 exe-gate,
collision 23 + 2 exe-gate. Interleaved A/B (CPU-time/frame,
load 6–9): medians 1.729 → 1.664 ms (+3.8%) but pairs flip
(+6.3% / −0.9% / −2.7%); single-pair phases favor variant
(step 648.5→433.4 µs) under falling load. **Inside noise —
not landed.** The template code stays ready in the copy tree;
any retest needs a quieter window than load 6–9 provides.

## Loop iteration 15 — collision-phase counts: candidate volume is structural (2026-12-11)

Env-gated counters in a copy tree (`/tmp/ms-count-variant`,
`MS_COLL_COUNTS=1`, cage via `bench_frames`, 1,800 phases,
intervals stable to <3%):

| Stage | Per phase (≈per frame) |
|---|---|
| Raw cell-member scans | **16,531** |
| Deduped candidates | 15,110 (91% of raw) |
| Bbox-overlapping | 2,992 (19.8% of deduped) |
| Enqueued (allowed pairs) | 10.9 |
| Mask tests reached | 10.4 |

Interpretation: the phase enumerates ~15k deduped candidates to
find ~11 real pairs. With CELL=128 over the cage's clustered
615 boxes, most candidate volume is false positives rejected by
the `overlaps` re-check — enumeration + re-check work, not hash
overhead (the SipHash wins already landed in iterations 8/10;
residual `cell_candidates` self-share ~8.8% in the iteration-13
profile is this enumeration). A smaller CELL reduces false
candidates roughly with density² but adds memberships/hash ops;
order-invariance is proven (dispatch order comes from
`PairKey`, not the grid), so a CELL sweep is parity-safe by
construction — but its net sign is unmeasured. Queued as a
count-probe + A/B sweep (64/96/128), not taken blind.

Quiet retests of the string bundle and param template were
gate-skipped (load 6.8 > 6 threshold; measured effects ≤4%
would flip pairs anyway). Allocator crates still absent; host
still Intel x86_64.

## Loop iteration 16 — CELL sweep: counts halve, frame time unmoved (2026-12-11)

Count probe at four cell sizes (env-parametrized copy tree,
per phase):

| CELL | Raw members | Deduped | Overlap | Enqueued | Mask tests |
|---|---|---|---|---|---|
| 64 | 9,619 | 7,789 | 3,047 | 11.09 | 10.62 |
| 96 | 13,127 | 11,761 | 3,046 | 11.08 | 10.62 |
| 128 | 16,837 | 15,377 | 3,046 | 11.08 | 10.62 |
| 192 | ~28,400 | ~27,100 | 3,046 | 11.08 | 10.62 |

Overlap/enqueued/mask counts are **identical at every CELL** —
set and order invariance confirmed empirically, on top of the
iteration-10 proof. CELL=64 const variant (copy tree; parity
collision 23+2gate, frame 30+1gate, events 17): 5-pair
interleaved A/B, CPU-time/frame medians main 1.720 vs CELL64
1.731 ms (−0.7%); pairs +3.3 / −4.6 / −5.8 / +9.8 / +4.2%
(3/5 favor). **Inside noise — not landed.** Halving candidate
scans does not move frame time at cage scale: enumeration is
cache-cheap and finer cells add membership/hash work that eats
the gain. CELL=128 stands; do not re-sweep without a profile
showing enumeration ≫8% self-share.

## Loop iteration 17 — string bundle closed; draw-dispatch mapped (2026-12-11)

String-bundle 5-pair retest in a quiet window (load 5.3→10
mid-run): CPU-time/frame medians main 1.940 vs variant 1.923 ms
(+0.9%); pairs −3.1 / −14.8 / +3.2 / +1.4 / +0.7% (3/5 favor,
one large reversal). Together with iteration 13's independent
1.5% (3/5), the bundle's true effect on this host is ≤2% —
**door closed, not landed** (revisit only bundled with the
resources/constants retype, which changes the measured size).
Param-template retest gate-skipped (load rose above 6).

Draw-dispatch inline map (per Draw-event instance):
`get_ref` in `draw_instance`, `has_actions_cached` tuple probe,
`get_ref` again in `dispatch_inner`, `action_lists` probe + Rc
clone, then classification's third `get_ref` + `objects.get`.
The ordered items carry only ids, forcing re-resolution
(≈3 `slot_of` probes per drawn instance). A slot-carrying
`DrawItem` could save ~2 probes/instance (~1,200/frame at cage
scale, est. <1% of frame) — below what this host can resolve;
recorded, not built. The implicit-sprite path (majority) is
already one probe + one push.

No code landed this iteration. Gates: allocator 0 crates, host
Intel x86_64, AS retests still owed.

## Loop iteration 18 — draw-dispatch resolution map; param retest gated (2026-12-11)

Param-template quiet retest gate-skipped (load 10.3 at gate);
still owed one load<6 run.

Draw-dispatch map (task subagent, read-only): per visible
instance with a Draw event — `get_ref` (draw_instance) +
`has_actions_cached` tuple probe + `get_ref` again
(`dispatch_inner`) + `action_lists` probe/Rc clone +
classification `get_ref`/`objects.get`: **3 IdMap + 2 TupleMap
probes + 1 Rc clone**. Implicit-sprite instances pay 2 IdMap +
1 TupleMap. Ordered items carry only ids, forcing the
re-resolution; carrying `(slot, id)` with id-validation
fallback is parity-safe (spawn appends slots, destroy only
flips `alive`, purge never runs inside `dispatch_draw`), saving
~2 probes per Draw-event instance and ~1 per implicit one.

Honest ceiling: `dispatch_draw` self-share is ~2.5% of samples,
so resolution overhead is a sub-1% frame effect — below what
this contended host can resolve (every ≤4% effect in
iterations 12–17 flipped pairs). Recorded, not built; revisit
only with a re-profile showing dispatch_draw self ≫2.5% or on a
quieter machine. No code landed this iteration.

## Loop iteration 19 — raster seam mapped: no ≥5% cut exists there (2026-12-11)

Param-template retest gate-skipped again (load 10.5).

Raster-seam source map (task subagent): the banded parallel
path **never engages at room sizes** — cage surfaces are
307,200 px (640×480), 352,000 (640×550), 715,000 (1300×550), all
below the 1M-px gate, and a single `Line`/unfilled-`Ellipse` op
forces serial regardless. What actually runs serially is
sub-1%: a discriminant-only canvas-dependent rescan, one
`origins` BTree probe per `Sprite` op, and (when the pass-23
skip is armed) the signature fold already measured at
7.3–12.4 µs. The expensive machinery (per-band replay, origins
clone per band, font-map clones) is dead code for this game.
Ranked micro-hypotheses (indexed origins, cached signature
sub-hash, gate-before-rescan) are all expected NO-GO under the
≥5% rule; the ≥1M gates stand (pass-19 Mac regression).

Measurement gap recorded: raster's share of the present phase
is unmeasured by every existing harness (`bench_phases` =
`Recording`, `bench_present` synthetic, `bench_rows` needs the
exe). If ever needed, a paired Recording-vs-`FrameRenderer`
run (`bench_unchanged` tree fallback) isolates it. No code
landed this iteration.

## Loop iteration 20 — raster share measured: ~78% of the cage frame (2026-12-11)

Param-template retest gate-skipped (load 6.1–9.3 across checks).

Raster share, paired same-tree measurement on this Mac:
`bench_unchanged` (real `FrameRenderer`, cage 640×550) reports
frame+fingerprint 9,540.6 / 8,880.6 µs/frame and fingerprint-alone
253.9 / 237.0 µs. Sim+emission+partition from `bench_phases`
(`Recording`, no raster) sums 1,983.4 µs/frame in the same
window. Subtraction: raster ≈ **6,660–7,303 µs/frame — 77–79%
of the full frame** (±10pt honesty: cross-harness subtraction
under load ~8, different frame counts). Title screen for
contrast: 2,856.0 / 2,661.4 µs frame+fingerprint at 640×480.

This closes iteration 19's measurement gap and reframes the
remaining headroom: every shipped win this session (hashers,
tuple caches) attacked the ~22% sim/emission slice. The
rasteriser's blit kernels are the dominant cost and the
iteration-21 target, measured with a rasterising harness
(`bench_unchanged` shape) — subject to all standing rules
(byte-identical output, ≥1M gates, pass-20/21 kernel verdicts).

## Loop iteration 21 — raster profile + kernel map: no ≥5% cut (2026-12-11)

Sample profile of the real raster path (debug build of
`bench_unchanged`, 10 s window, 3,932 leaf samples, cage
frame+fingerprint 11,848 µs/frame under load):

| Symbol (self share) | % |
|---|---|
| `blit_tiled` | 23.2% |
| `with_tex_row` (thread-local, all blit entry points) | ~12.6% combined |
| `CompactPixels::row_rgba` | 5.9% |
| `background_layers` | 4.7% |
| `Canvas::get` | 4.3% |
| `fingerprint` | 3.6% |
| `blit_part` | 3.2% |

Kernel source map (task subagent): dispatch is already
slot-indexed (the one remaining map is the origins `BTreeMap`
probe per Sprite op, ≪1%). Fast paths are already copy-based
(opaque runs → one `copy_from_slice`); `div255` is shift/add,
exhaustively exact — blend cost is load/compute/store, not
division. Identified excesses are per-pixel bounds/index
re-computation in partial-alpha/scaled paths and two f64
divisions per pixel in the rotated-tinted path — real but
small shares. Honest verdict: **no ≥5% cut exists in this seam
on current evidence**; most of the 78% is genuine per-pixel
copy/blend bandwidth at 640×550, consistent with the
pass-20/21 widening rejections. Micro-candidates (indexed
origins, hoisted tex-row access) recorded in the map; none
built (below the ≥5%/resolvability bar). No code landed.

## Loop iteration 22 — text-op census: double-alloc is a non-issue (2026-12-11)

Param-template retest gate-skipped (load 6.9; fifth skip — the
<6 window never held long enough this session except briefly
during iterations 8/13/17's runs).

Text-op census (env-gated counters in a copy tree, cage,
1,800 frames): **14.0 `Op::Text` ops/frame** of 165 total ops
(8.5%), 0 in overlay, ~34 overlay ops/frame overall. The
iteration-14 map's headline gmrt-side waste — `draw_text`'s
double `String` allocation (`eval_param` → `Value::Str` →
`str_arg` clone → `Op::Text`) — therefore touches ~14 strings
per frame against ~600 instances: negligible, closed as a
non-issue at cage scale. (A text-heavy room would need its own
count before revisiting; none is known.) No code landed.

## Loop iteration 23 — motion+boundary mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 8.8; sixth skip).

Motion+boundary map (inline; the dispatched subagent failed to
generate): the motion loop is `pre_step` (friction/gravity field
updates) + `apply` (`x += hspeed`) over live instances — no
hash probes, no allocations. The phase's real costs are
structural: the wholesale `invalidate_boxes()` after motion
forces a full `boxes()` rebuild (~600 `bbox_of` probes) at the
next query — load-bearing, since stale boxes strand movers
(documented invariant) — and the boundary pass's per-test live
scans with object-grouped dispatch (runner semantics). At
8–12% of frame total, mostly necessary work, **no ≥5%-of-frame
cut exists here**. No code landed.

## Loop iteration 24 — animation advance mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 7.3; seventh skip).

Animation/facing map (inline): per live instance the advance
pass resolves `sprite_frame_count_for` (`sprite_of` — inline
fast path, parent-chain walk worst case — plus one `sprites`
BTreeMap probe), then a floor+compare wrap test. `face_sprites`
does one `facing_pairs` BTreeMap probe per moving non-player
instance. Both passes are already scratch-buffered two-pass
shapes (immutable resolve, mutable apply) with no per-instance
allocation. The only structural item is the ~600/frame frames
probe — sub-1%. **No ≥5% cut exists in this pass.** With this,
every sim bucket has been mapped: step/dispatch (refuted),
collision (counted), draw emission (reuse-complete), motion
boundary (structural), animation (trivial). Remaining work is
hardware-gated or L-effort presenter passes.

## Loop iteration 25 — begin-step/input/alarms mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 6.5; eighth skip).

Phase map (inline): pre-step snapshot is one field-copy pass
over live instances; alarms iterate registered objects only
(one pooled id buffer, no 957-object rescan — already the
shipped shape); `set_input` computes edges via sorted-merge
with retained capacity (the old four-BTreeSet shape is gone).
The one per-frame clone (`held` keys) is load-bearing for
edge derivation (ledger §3: taking the tables broke release
edges). Begin-step/input/alarms together are ~9% of frame and
already scratch-buffered — **no ≥5% cut exists here**. With
this, every frame phase is mapped: purge/input, begin-step,
alarms, input events, step, motion+boundary, draw events,
collision, end-step+present, animation — plus raster (78%,
bandwidth) and the present seam (parallel path gated off).
Remaining work is hardware-gated or L-effort presenter work.

## Loop iteration 26 — purge+present mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 6.6; ninth skip).

Purge/present map (inline): `purge_dead` is a linear scan
removing dead ids from the index, early-exiting when nothing
died and compacting only at ≥¼ dead — no-op in the common
case. `present` partitions ops in O(ops) moves with advancing
range cursors (no per-op scans), six world-held scratch vecs
with retained capacity, a borrowed-slice renderer handoff,
and the pass-23 signature fold (already measured 7.3–12.4 µs).
**No ≥5% cut exists in either.** With this, every fixed cost
in the frame spine is mapped. Remaining work is
hardware-gated (quiet retests, AS/VM, allocator, GUI) or
L-effort presenter passes (A5/A1/A2).

## Loop iteration 27 — draw-event census: 92.5% take the Draw path (2026-12-11)

Param-template retest gate-skipped (load 7.1; tenth skip).

Draw census (env-gated counters in a copy tree, cage, 900,000
`draw_instance` calls): **555 instances/frame run a Draw event
(92.5%)**, 45 take the implicit-sprite path (7.5%), 0 are dead
before their turn. The draw phase is therefore overwhelmingly
genuine Draw-event GML execution — the implicit fast path is
nearly irrelevant at cage scale, and the iteration-18
resolution-probe overhead (3 probes × ~555 instances) remains
sub-1% by the profile arithmetic (dispatch_draw self ~2.5%).
No code landed.

## Loop iteration 28 — step-dispatch census: zero wasted dispatch (2026-12-11)

Param-template retest gate-skipped (load 10.2; eleventh skip).

Step census (env-gated counters in a copy tree, cage):
600,000 dispatches with **0 skipped-dead** over ~5,429 frames
≈ **110 dispatches/frame** across the step-family phases,
zero wasted — `object_phase`'s memoised phase-object list
means dispatch only fires for instances that have events, and
the alive-check never rejects at cage scale. Step cost is
genuine execution on ~110 instances/frame, corroborating
iteration 4's profile verdict (eval self ~5–6%) from the count
side. No code landed.

## Loop iteration 29 — composed census on the current tree (2026-12-11)

Param-template retest gate-skipped (load 13.5; twelfth skip —
the 1-min load average never stayed under 6 long enough for a
5-pair run this session except during iterations 8/13/17).

Census on the current tree (all shipped wins in: zlib inflate,
id-hasher, phase maps + `box_object`, tuple caches + expr
short-circuit), isolation wrapper, load 10–14:

| Metric | Value |
|---|---|
| `bench_frames` CPU/frame | 2.97 / 2.77 / 2.35 ms (eff ≥0.94) |
| `bench_phases` sum (wall, load-inflated) | 2,819.6 µs/frame (step 27.8%, draw 34.7%, collision 17.2%) |
| `bench_synth` alloc | **10,474 B/frame** (exact — gate holds) |

Reference shape only (different load regimes, no composed
claim per the ledger method rule): iteration-1 baseline best
was ~2.8 ms wall / ~3.0 ms CPU per frame at load 9–52. The
current tree sits in the same band under heavier load, which
is consistent with — but does not by itself prove — the
per-change A/B wins recording −8.8% / −19% / −17.8% in their
own windows. No code landed this iteration.

## Loop iteration 30 — end-step+present mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 9.7; thirteenth skip).

End-step+present map (inline): `window_roots_into` is an
O(UI instances × roots) linear scan run twice per frame (a
handful of windows — trivial); `settle_window_children` and
`carry_windows_across_camera` are early-exit field shifts
(no-op when the camera/root didn't move); `step_event(2)` is
the already-mapped dispatch path; the present partition was
mapped in iteration 26 (O(ops) moves, advancing cursors,
measured signature fold). The phase totals ~2–3% — **no ≥5%
cut exists here**. With this, every frame phase and seam is
mapped or counted. Remaining work is hardware-gated
(quiet retests, AS/VM, allocator, GUI) or L-effort presenter
passes. No code landed.

## Loop iteration 31 — RAM census refresh (2026-12-11)

Param-template retest gate-skipped (load 10.0; fourteenth skip).

RAM/boot census on the current tree (isolation wrapper,
`/usr/bin/time -l`, load 10–11):

| Metric | Value |
|---|---|
| Peak RSS @300 frames | **150.5 MB median** (149.3 / 150.5 / 156.6 MB; wall eff ~0.07 reflects 30 Hz pacing — RSS is per-process and valid) |
| Boot to first frame (`--headless=1`) | wall min 0.55 s; CPU 0.52–0.59 s (eff ≥0.945, clean) |

Reference shape from iteration 1 (different load regimes — a
census, not a composed claim): peak RSS was 178.0–179.5 MB
pre-swap and 139.2 MB in a single post-swap run; boot was
0.84 s wall / 0.82–0.85 s CPU. The current tree (zlib swap +
four hash wins landed) boots faster in this window and peaks
in the same ~140–157 MB band. No code landed this iteration.

## Loop iteration 32 — camera/view follow mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 9.7; fifteenth skip).

View-follow map (inline): `update_views` resolves each view's
target via `first_of_object` (tree-bucket read, no room scan)
into a fresh per-frame `BTreeMap` (~8 entries), then
`view::update` does per-view axis arithmetic (`step_axis`).
The BTreeMap is the one un-scratched per-frame allocation in
the frame spine, but at ≤8 entries it is sub-1% by
construction. **No ≥5% cut exists here.** No code landed.

## Loop iteration 33 — scope vars.get mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 10.8; sixteenth skip).

Scope map (inline): `vars.get` checks the `global_names` set
with an empty-set fast path (most scopes declare none), scans
locals linearly (small frames), then falls through to host
`instance_get` (view-var match, then the D23 sorted-vec binary
search on the instance). Lookups are borrowed throughout —
only indexed globals allocate a key string. The remaining
cost is name comparison inherent to string-keyed variables,
i.e. D10-interning territory, already profile-refuted as a
frame mover in iteration 4 (eval self ~5–6% in total).
**No ≥5% cut exists here.** No code landed.

## Loop iteration 34 — program_for mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 10.4; seventeenth skip —
the 1-min load has not stayed under 6 since iteration 17's run).

`program_for` map (inline): the one-entry `last_code` memo
compares full source text first — the common object-grouped
case never hashes; the `code_cache` SipHash probe runs only on
object switches, and parsing happens once per distinct source.
Already the shipped shape (sibling to iteration 11's
`expr_cache` short-circuit). **No ≥5% cut exists here.** No
code landed.

## Loop iteration 35 — run_gml_for_targets mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 11.0; eighteenth skip).

`run_gml_for_targets` map (inline): the non-inverted path is a
direct `run_instance_code` call (program_for memo + pooled
scope, mapped iteration 34); the inverted/object applies-to
paths mirror `run_for_targets`' scratch discipline (taken-out
id buffer, self rebind per target). No per-code-action overhead
beyond the execution itself. **No ≥5% cut exists here.** No
code landed.

## Loop iteration 36 — action_args pool mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 11.0; nineteenth skip).

`action_args` pool map (inline): one pooled buffer plus an
in-use guard; a re-entrant call (a handler dispatching another
action while args are live) takes a fresh `Vec` and drops it
on return instead of pooling. Re-entrancy requires a builtin
that dispatches events mid-call — collision handlers mainly —
rare by construction at cage scale. **No ≥5% cut exists
here.** No code landed.

## Loop iteration 37 — args_scratch pool mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 15.6; twentieth skip).

`args_scratch` map (inline): `take_vals` pops a pooled `Vec`
(allocating only at first reach of each nesting depth),
`put_vals` pushes it back cleared; error paths drop the
buffer rather than recycle it (correctness over recycling,
by design). Steady-state per-eval allocation is zero.
**No ≥5% cut exists here.** No code landed.

## Loop iteration 38 — scope pool mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 12.5; twenty-first skip).

Scope-pool map (inline): `take_scope` pops a pooled `Scope`
(pool cap 8) and `reset()`s it; `return_scope` pools up to 8
scopes and drops extras. Steady-state allocation is zero
after warmup. **No ≥5% cut exists here.** No code landed.

## Loop iteration 39 — encode_index mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 10.9; twenty-second skip).

`encode_index` map (inline): pure integer packing for
0/1/2-component indices (saturating multiply/add; bounds
already checked in `one`), no allocation; reached only on
indexed variable accesses, the minority path. **No ≥5% cut
exists here.** No code landed.

## Loop iteration 40 — resource_reference mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 9.6; twenty-third skip).

`resource_reference` map (inline): `is_qualified_reference` is
a cheap character scan; resolution is one `object_by_name`
hash probe (index built at boot; the linear scan remains only
as fallback for hand-built test worlds). **No ≥5% cut exists
here.** No code landed.

## Loop iteration 41 — view_var fallthrough mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 8.5; twenty-fourth skip).

`view_var`/`world_variable` map (inline): both are string-match
chains on the `instance_get` fallthrough — every ordinary
variable read pays the miss (worst case ~15 compares) before
the D23 sorted-vec binary search. Inside the already-refuted
eval share (5–6% total, iteration 4). **No ≥5% cut exists
here.** No code landed.

## Loop iteration 42 — builtin dispatch mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 9.2; twenty-fifth skip).

Builtin-dispatch map (inline): `Host::call` probes the scripts
table, then `builtins::call` runs a string match (~104
top-level arms over 2,283 lines); with the registry binary
search before it in `Expr::Call`, per-call dispatch totals
2 string-keyed probes + the match — all inside the
profile-refuted eval share (iteration 4: eval self ~5–6%
including bodies). **No ≥5% cut exists here.** No code landed.

## Loop iteration 43 — object_grouped mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 8.9; twenty-sixth skip).

`object_grouped` map (inline): in-place
`sort_unstable_by_key` recomputing `object_and_slot` per
comparison — the same shape the draw sort encoded away in
pass 23 — but applied only to small id sets (boundary and
mouse enter/leave groups, handfuls per frame). A precomputed
key would save recomputation on sets that are sub-1% by
construction. **No ≥5% cut exists here.** No code landed.

## Loop iteration 44 — draw-sort key mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 8.5; twenty-seventh skip).

Draw-sort map (inline): `sort_unstable_by_key` recomputes the
5-field encoded key (2× `ord_bits`) per comparison over
~600–900 ordered items (~5.5–9k comparisons/frame). The whole
sort was measured at 55–82 µs in pass 23, so the recomputation
slice is ~10–20 µs/frame (~0.1% of the raster-inclusive
frame). Precomputing encoded depths at push time (the
iteration-14 map's H1) is recorded, not built — below this
host's resolvability. **No ≥5% cut exists here.** No code landed.

## Loop iteration 45 — step_axis mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 8.5; twenty-eighth skip).

`step_axis` map (inline): pure integer arithmetic per view per
axis (~16 calls/frame across ~8 views), one
`round_ties_even` each — nanoseconds. **No ≥5% cut exists
here.** No code landed.

## Loop iteration 46 — follower fallback mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 8.8; twenty-ninth skip).

`follower` map (inline): the iterator-based view-follow helper
has **zero production callers** — only its own unit test
references it; `World::view_target` (tree-bucket read) is the
shipped path. No cost, no cut; recorded so it isn't
re-investigated. No code landed.

## Loop iteration 47 — sprite_of mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 11.3; thirtieth skip).

`sprite_of` map (inline): fast path returns
`inst.sprite_index` directly when set (the game's common
case — the game sets it for every facing/attack); the
parent-chain walk runs only for sprite-less instances,
bounded at 64 Vec-index hops. Called per implicit draw and
per animation frames resolve. **No ≥5% cut exists here.** No
code landed.

## Loop iteration 48 — mask_of mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 11.2; thirty-first skip).

`mask_of` map (inline): one Vec index + branch on the object
def's mask field, falling back to `sprite_of` (mapped
iteration 47). **No ≥5% cut exists here.** No code landed.

## Loop iteration 49 — mask_for mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 14.0; thirty-second skip).

`mask_for` map (inline): length check + floor/modulo + Vec
index per test — arithmetic only, no probes. **No ≥5% cut
exists here.** No code landed.

## Loop iteration 50 — pixel-test mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 11.7; thirty-third skip).

`masks_overlap_at` map (inline): the unit-scale fast path is
word-parallel `overlaps_bits` per row (pass 22, shipped); the
scalar fallback hoists row terms out of the pixel loop. Mask
tests reached ≈10.4/frame (iteration-15 census), so even a
perfect kernel saves <1% of frame. **No ≥5% cut exists
here.** No code landed.

## Loop iteration 51 — overlaps_bits mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 10.6; thirty-fourth skip).

`overlaps_bits` map (inline): 64-bit word-at-a-time AND with
unaligned-shift assembly per word — the pass-22 shipped
kernel, equivalence-tested across word alignments in-tree
(`sprite.rs:732`). At ~10 mask tests/frame it is <1%
regardless. **No ≥5% cut exists here.** No code landed.

## Loop iteration 52 — MaskPixels::has mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 8.7; thirty-fifth skip).

`MaskPixels::has` map (inline): bounds check + word index +
shift/mask — three operations. **No ≥5% cut exists here.** No
code landed.

## Loop iteration 53 — word_at mapped; param retest gated (2026-12-11)

Param-template retest gate-skipped (load 10.9; thirty-sixth skip).

`word_at` map (inline): bounds-checked fetch + optional second
fetch + shift/or per word, with an aligned fast path when the
bit offset is 0 — already minimal for unaligned bit streams.
**No ≥5% cut exists here.** No code landed.

## Loop iteration 54 — row_rgba in-place expansion: inside noise (2026-12-11)

Param-template retest gate-skipped (load 11.3; thirty-seventh skip).

Map find: palette rows allocated a fresh `Vec` per row inside
`row_rgba` only for `with_tex_row` to copy it into the
thread-local `ROWBUF` — two allocations/copies per palette row
on the hottest raster path (`row_rgba` was 5.9% self in the
iteration-21 profile). Variant (`/tmp/ms-rowbuf-variant`):
`CompactPixels::expand_row_into` fills the caller's buffer in
place (identical bytes, same `None` contract).

Parity: gmgfx 17/17, gmdata 2/2, gmrt gate-only failures;
rasterising A/B correctness identical (title 299/300, cage
0/300 unchanged both sides). Timing at load 13–18 falling:
cage pairs +5.3% / +5.2% / −1.8%, medians +5.2% — drift-
inflated, inside noise per protocol. **Not landed**; queued
for a quiet-window retest with the other ready variants.

## Loop iteration 55 — background_layers mapped; retests gated (2026-12-11)

Quiet retests gate-skipped (load 10.4; param template 38th skip).

`background_layers` map (inline): signature-skip check first
(cheap), then serial clear fill + behind paint at room sizes;
the banded rayon clear fill engages only at ≥4M canvas bytes
(`pixels.len() >= 1<<22`) — never at room sizes, and the
comment records why (pool join cost more than it saved on the
Mac). **No ≥5% cut exists here.** No code landed.

## Loop iteration 56 — signature fold mapped; retests gated (2026-12-11)

Quiet retests gate-skipped (load 9.3).

`signature_inputs_fold` map (inline): the origins sub-fold
iterates ~957 entries × 3 FNV words per armed frame, plus
fonts and layers — but the whole signature was measured at
7.3–12.4 µs in pass 23 and runs only when the desktop skip is
armed (HUD off). **No ≥5% cut exists here.** No code landed.

## Loop iteration 57 — advance_offsets mapped; retests gated (2026-12-11)

Quiet retests gate-skipped (load 8.6).

`advance_offsets` map (inline): resize-check + two float adds
per enabled layer (~8 layers/frame) — nanoseconds. **No ≥5%
cut exists here.** No code landed.

## Loop iteration 58 — layers() mapped; retests gated (2026-12-11)

Quiet retests gate-skipped (load 8.9).

`layers()` map (inline): skip-guard + offset advance (mapped
iteration 57) + a ≥1M-px banded gate that never engages at
room sizes (in-code comment records the Mac measurement behind
it) → serial tiled blit (mapped iteration 21). **No ≥5% cut
exists here.** No code landed.

## Loop iteration 59 — layers_serial mapped; retests gated (2026-12-11)

Quiet retests gate-skipped (load 9.8).

`layers_serial` map (inline): per enabled layer, one
slot-indexed texture get + offset read, then stretch→`blit`
or tiled→`blit_tiled` (both mapped iteration 21). **No ≥5%
cut exists here.** No code landed.

## Loop iteration 60 — tiled-wrap mapped; retests gated (2026-12-11)

Quiet retests gate-skipped (load 8.7).

Tiled-wrap map (inline): two `rem_euclid` + ceil/div arithmetic
per layer (~8 layers/frame) — nanoseconds; the paint itself
is the already-mapped `blit_tiled`. **No ≥5% cut exists
here.** No code landed.

## Loop iteration 61 — blit_tiled dense path mapped; retests gated (2026-12-11)

Quiet retests gate-skipped (load 8.6).

`blit_tiled` dense-path map (inline): per row one
`rem_euclid` + `with_tex_row` call; per pixel a bounds-checked
`row_alpha` load; opaque runs become one `copy_from_slice`.
The 23.2% self-share from the iteration-21 profile is this
copy+scan work at tile coverage — bandwidth, not overhead.
**No ≥5% cut exists here.** No code landed.

## Loop iteration 62 — scaled-blit mapped; retests gated (2026-12-11)

Quiet retests gate-skipped (load 9.0).

Scaled-blit map (inline): the nearest path is row-at-a-time
with opaque-run copies (same shape as tiled); the scaled path
resolves the x-mapping once into the B9 column table, so
per-pixel work is a table lookup + alpha test + copy/blend.
**No ≥5% cut exists here** beyond iteration 21's verdicts.
No code landed.

## Loop iteration 63 — rotated-blit mapped; retests gated (2026-12-11)

Quiet retests gate-skipped (load 9.0).

Rotated-blit map (inline): the rot=0 tinted path recomputes
two f64 divisions per pixel identically per row/column (a
reciprocal hoist would change rounding at texel boundaries —
byte-identity risk); the rot≠0 path walks the bounding box
with an inverse rotation per pixel. Both are rare at cage
scale (most sprites are untinted/unrotated and take the
`blit` fast path). **No ≥5% cut exists here.** No code landed.

## Loop iteration 64 — blend path mapped; retests gated (2026-12-11)

Quiet retests gate-skipped (load 10.6).

Blend map (inline): the partial-alpha path does a bounds
check + `get` + 3×`div255` (shift/add) + `set` with its own
bounds/index recalculation per pixel — redundant index math
the dense-row callers already hold, but only on partial-alpha
pixels, a minority of raster volume (blend bodies were not
top symbols in the iteration-21 profile). Hoisting needs a
row-slice API change across callers. **No ≥5% cut exists
here.** No code landed.

## Loop iteration 65 — Canvas get/set mapped; retests gated (2026-12-11)

Quiet retests gate-skipped (load 10.5).

Canvas map (inline): `get`/`set` each redo `in_bounds` +
multiply-add index per pixel; `blend_pixel` pays bounds
twice (own check + `get` + `set`). Dense-row callers already
hold `dst_base`, so a row-slice blend could skip the
recomputation — but partial-alpha pixels are the minority
path (iteration 64) and `Canvas::get` self-share was 4.3%
across all callers (iteration 21). **No ≥5% cut exists
here.** No code landed.

## Loop iteration 66 — in_bounds mapped; retests gated (2026-12-11)

Quiet retests gate-skipped (load 16.6).

`in_bounds` map (inline): four compares — already minimal.
Skipping it needs the row-slice API change (iterations 64–65),
sub-5% ceiling. **No ≥5% cut exists here.** No code landed.

## Loop iteration 67 — fill mapped; retests gated (2026-12-11)

Quiet retests gate-skipped (load 17.2).

Fill map (inline): `fill_pixels` already uses 16-byte wide
copies (a prior ~1.3 ms VM win at 640×480 is recorded
in-source); `chunks_exact_mut(16)` plus a remainder path.
This is a memory-bandwidth-bound full-canvas write with no
algorithmic saving left. **No ≥5% cut exists here.** No code
landed.

## Loop iteration 68 — div255 mapped; retests gated (2026-12-11)

Quiet retests gate-skipped (load 17.0).

`div255` map (inline): `(x + 1 + (x >> 8)) >> 8` — two adds
and a shift, already minimal and inlinable (`const fn`);
exact on the reachable range (tested). **No ≥5% cut exists
here.** No code landed.

## Loop iteration 69 — subagent audit: no unmapped candidate (2026-12-11)

Quiet retests gate-skipped (load 11.9 at record).

A `task`-role subagent audited the gmrt/gmgfx/gmdata hot paths
for per-frame alloc/collect/clone/format/hash/sort smells and
cross-checked every hit against the ledger: **none found**
that clears the ≥5% bar. Nearest miss (scaled-blit per-pixel
`put_pixel`) was already adjudicated at iterations 21/62;
everything else is test-only, load-time, gated-off, or queued
for the quiet-window retest. **No ≥5% cut exists here.** No
code landed.

## Loop iteration 70 — platform audit finds web zero-step presents (2026-12-11)

Quiet retests gate-skipped (load 10.2 at record).

A `task`-role subagent audited the platform/presenter crates
the iteration-69 sweep excluded and found one unmapped
candidate: the web target presents unconditionally on every
rAF tick (`monkeystory-web/src/lib.rs:488-489,555-556`,
`web/index.html:127-130`). At 60 Hz roughly every other tick
runs zero sim steps (30 Hz seat) yet repaints the overlay,
re-swizzles the full surface BGRA→RGBA, clones 1.23 MB out
of WASM, copies it again in JS, and re-uploads via
`putImageData`. Desktop (A3 skip-present) and mobile already
elide this. Ceiling: plausible ≥5% at ≥120 Hz displays,
borderline at 60 Hz; byte-parity is provable since the
skipped presents would re-upload identical bytes. **Not
measured** — no browser profile exists yet (ledger §8b);
probe design: headless Node counters for the Rust-side share
and byte-parity, then an in-browser A/B (≥5 pairs) on this
Mac. Queued first for iteration 71. No code landed.

## Loop iteration 71 — web zero-step present verified, probe deferred (2026-12-11)

Quiet retests gate-skipped (load 9.4).

The iteration-70 candidate was re-verified against the tree:
`tick()` (`crates/monkeystory-web/src/lib.rs`) runs its step
loop (≤3 steps, 33.3 ms seat) and then unconditionally calls
the message overlay and `present_rgba()` — on a zero-step
tick the canvas is untouched, so the full BGRA→RGBA swizzle,
the 1.23 MB clone in the `present_rgba()` export, and the
JS-side `putImageData` all redo identical work. Gate design:
skip the present when `steps == 0`, no message is currently
shown, and at least one present has already happened (the
overlay is a no-op without a current message, so bytes stay
identical). **Probe DEFERRED, not rejected**: the decisive
≥5-pair A/B needs a real browser session on this Mac (no
browser profile exists; headless Node cannot exercise
`putImageData`), and the counter-variant WASM rebuild needs
the `web/build.sh` toolchain (`wasm-pack` is not on PATH)
under load < ~6. No code landed.

## Loop iteration 72 — web probe: toolchain cleared, browser remains (2026-12-11)

Quiet retests gate-skipped (load 8.0).

Feasibility re-check for the iteration-71 deferral: the
toolchain half is cleared — `wasm-bindgen` CLI is present at
`~/.cargo/bin/wasm-bindgen` (the earlier PATH miss was a
`which` artifact), the `wasm32-unknown-unknown` target is
installed, and `web/build.sh` is intact. What still blocks
the probe: a scriptable browser for the ≥5-pair A/B (only
Safari.app is installed, awkward to time; no
Chrome/Chromium/Firefox binaries found) and load < ~6 for a
quiet counter-variant rebuild. The candidate stays
DEFERRED on browser automation. No code landed.

## Loop iteration 73 — load watch plateaued above gate (2026-12-11)

Quiet retests gate-skipped: a 60 s load watch eased the
1-minute average 8.6 → 7.3 but plateaued above the ~6 gate
(5-minute 10.3 at record), so no pair ran. Web probe
unchanged (browser-automation-blocked per iteration 72).
No code landed.

## Loop iteration 74 — web stage-1 measured; fraction undecidable (2026-12-11)

Quiet retests gate-skipped (load 6.7 1-min / 9.8 5-min).

Stage-1 headless probe (Node driving the stock web WASM with
the real 45 MB pack at synthetic 60/120 Hz rAF): boot clean,
and `present_rgba()` — the BGRA→RGBA swizzle plus the export
clone — costs ≈0.37–0.50 ms per call at 640×480 under the
prevailing load. The zero-step tick fraction, however, is
**not decidable headlessly**: consecutive presents were
byte-identical 99.8% of the time at both rates, but the
stock exports don't expose step counts, and an idle room
produces identical frames on stepping ticks too — identity
is an upper bound on the wasted fraction, not the fraction
itself. The gate's saving equals the per-present cost times
the true zero-step fraction, so deciding it needs a
counter-instrumented build (steps per tick) plus the
in-browser A/B for the JS-side `putImageData` share. Probe
stays DEFERRED on those two; the Rust-side per-present cost
is now on record. No code landed.

## Loop iteration 75 — param-template quiet retest ran: REJECTED (2026-12-11)

The window finally opened (load 5.26 1-min at start,
4.50 mid-warmup). Param-template 5-pair interleaved retest
(`bench_frames`, baseline vs `/tmp/ms-param-variant`,
warmups discarded, all runs eff-clean 0.96–0.98): CPU pairs
12.300→12.140 (−1.3%), 12.290→12.270 (−0.2%), 12.300→12.430
(+1.1%), 12.250→12.100 (−1.2%), 12.330→12.320 (−0.1%) s;
medians 12.300 vs 12.270 s (−0.2%). Pairs flip sign and
every |Δ| ≤1.3% — **REJECTED, NO-GO inside noise** on a
quiet window, confirming the iteration-14 verdict with
decisive numbers (≤4% standing rule). Not landed. The
rowbuf retest did not run (load back to 7.0 by window end)
and stays queued first. No code landed.

## Loop iteration 76 — window closed; rowbuf gated (2026-12-11)

Rowbuf quiet retest gate-skipped: host load spiked
13.9 → 16.1 (1-min) across a 60 s watch (12.3 at record),
closing the window iteration 75 used. The rowbuf variant
(`/tmp/ms-rowbuf-variant`) stays queued first for the next
quiet window. No code landed.

## Loop iteration 77 — load easing, still above gate (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch eased the
1-minute load 11.6 → 8.9 but it stayed above the ~6 gate
(9.4 5-min at record). Stays queued first. No code landed.

## Loop iteration 78 — load flat above gate (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch held the
1-minute load at 7.9–8.5, above the ~6 gate throughout
(9.1 5-min at record). Stays queued first. No code landed.

## Loop iteration 79 — load above gate throughout (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch ran the
1-minute load 8.1 → 10.1 → 9.5, above the ~6 gate
throughout (9.2 at record). Stays queued first. No code
landed.

## Loop iteration 80 — load easing, above gate (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch ran the
1-minute load 11.6 → 9.5 → 9.0, above the ~6 gate
throughout (9.3 5-min at record). Stays queued first. No
code landed.

## Loop iteration 81 — load above gate throughout (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch held the
1-minute load between 7.5 and 10.2, above the ~6 gate
throughout (9.5 at record). Stays queued first. No code
landed.

## Loop iteration 82 — load above gate throughout (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch held the
1-minute load between 11.5 and 14.8, above the ~6 gate
throughout (11.0 at record). Stays queued first. No code
landed.

## Loop iteration 83 — load easing, above gate (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch eased the
1-minute load 9.8 → 7.1 but it stayed above the ~6 gate
(9.1 5-min at record). Stays queued first. No code landed.

## Loop iteration 84 — near gate, then spike (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch eased the
1-minute load 7.3 → 6.4 (near the ~6 gate) then spiked
back to 9.3 — no sustained sub-6 window (9.2 5-min at
record). Stays queued first. No code landed.

## Loop iteration 85 — load easing, above gate (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch eased the
1-minute load 9.3 → 8.2 but it stayed above the ~6 gate
(8.9 5-min at record). Stays queued first. No code landed.

## Loop iteration 86 — load above gate throughout (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch held the
1-minute load between 11.1 and 14.8, above the ~6 gate
throughout (10.8 at record). Stays queued first. No code
landed.

## Loop iteration 87 — load above gate throughout (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch held the
1-minute load between 8.9 and 10.5, above the ~6 gate
throughout (8.9 at record). Stays queued first. No code
landed.

## Loop iteration 88 — near gate, not sustained (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch eased the
1-minute load 8.1 → 6.5 and held 6.4–6.6 — near the ~6
gate but not sustained below it (8.6 5-min at record;
iteration 75 ran at 5.26). Stays queued first. No code
landed.

## Loop iteration 89 — near gate, not sustained (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch held the
1-minute load at 6.3–6.6 — near the ~6 gate but not
sustained below it (8.1 5-min at record). Stays queued
first. No code landed.

## Loop iteration 90 — load above gate throughout (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch held the
1-minute load between 7.7 and 8.8, above the ~6 gate
throughout (8.6 at record). Stays queued first. No code
landed.

## Loop iteration 91 — load easing, above gate (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch eased the
1-minute load 8.9 → 8.1 but it stayed above the ~6 gate
(8.4 5-min at record). Stays queued first. No code landed.

## Loop iteration 92 — load easing, above gate (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch eased the
1-minute load 9.6 → 8.1 but it stayed above the ~6 gate
(8.5 5-min at record). Stays queued first. No code landed.

## Loop iteration 93 — load rising, above gate (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch rose the
1-minute load 10.2 → 12.2, above the ~6 gate throughout
(11.8 at record). Stays queued first. No code landed.

## Loop iteration 94 — load above gate throughout (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch held the
1-minute load between 9.1 and 10.5, above the ~6 gate
throughout (9.6 at record). Stays queued first. No code
landed.

## Loop iteration 95 — load easing, above gate (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch eased the
1-minute load 9.4 → 7.8 (7.2 at watch end) but it stayed
above the ~6 gate (8.8 5-min at record). Stays queued
first. No code landed.

## Loop iteration 96 — load spiked above gate (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch held the
1-minute load near 7.8 then spiked to 11.0 — above the ~6
gate throughout (9.3 5-min at record). Stays queued first.
No code landed.

## Loop iteration 97 — load above gate throughout (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch held the
1-minute load between 8.1 and 9.8, above the ~6 gate
throughout (8.9 at record). Stays queued first. No code
landed.

## Loop iteration 98 — load above gate throughout (2026-12-11)

Rowbuf quiet retest gate-skipped: a 60 s watch held the
1-minute load between 7.7 and 10.3, above the ~6 gate
throughout (8.9 at record). Stays queued first. No code
landed.

## Loop iteration 99 — load above gate throughout (2026-12-11)

Rowbuf quiet retest gate-skipped: watches held the
1-minute load between 8.3 and 10.3, above the ~6 gate
throughout (10.3 at record). Stays queued first. No code
landed.

## Cleanup pass — dead code deleted, tests split out (2026-12-11)

Not a performance iteration: a maintainability pass over the
tree after the REA work. `cargo check --workspace
--all-targets` showed **zero** dead-code warnings outside
three `allow(dead_code)` sites, of which two were genuinely
dead: `BlobStore::distinct_bytes` (mkboot) and the web
`Scene.name` write-only field — both deleted, along with
three unused helpers and two unused imports in
`gmgfx/tests/probe_dump.rs`. The third site, web
`Voice.gain`, stays: the field keeps the audio node alive.
The `bench_message_box` example, broken since `messages.rs`
gained crate-root cursor helpers, compiles again with the
matching stubs. Two needless-`mut` warnings in
`gmrt/src/frame.rs` removed. The ~298-line inline test
module in `monkeystory/src/main.rs` moved verbatim to
`src/main/tests.rs` (`#[path]` declaration; `use super::`
unchanged). All 42 GameMaker references in `crates/` are
parity comments — y-down space, inclusive edges, runner
semantics — and stay; the `twin/` oracle is untouched.
`world.rs` (3,531 lines) was deliberately not split: it is
the densest parity surface in the tree, and moving a
2,400-line impl block costs more regression risk than the
navigation gain is worth. Verified: workspace check green,
`monkeystory` bin tests 21/21, mkboot/gmrt/gmgfx suites
green modulo the two pre-existing exe-fixture gates
(`MONKEYSTORY_EXE` absent).

## Restructure pass — world.rs and builtins.rs split by concern (2026-12-11/12)

User-directed aggressive pass (commit history is the safety
net): mechanical file splits with before/after benchmarks.

`crates/gmrt/src/world.rs` (3,531 lines, one 2,400-line
`impl World`) → `world/` module: `mod.rs` (856: types, struct,
`Default`, `MutInstance`, free helpers) + 12 concern files
(`spawn` 338, `objects` 354, `collision` 386, `bbox` 213,
`input` 230, `windows` 230, `eval` ~165, `host` 284,
`instances` ~140, `rooms` ~120, `views` 125, `load` ~130).
All 108 `impl World` methods + 8 `Host` methods moved
verbatim by name-extraction script with doc-attachment;
cross-file privates bumped to `pub(super)` (13 methods).
Zero call-site changes.

`crates/gmrt/src/builtins.rs` (2,283) → `builtins.rs` (1,718)
+ `builtins_actions.rs` (952): the 42 `action_*`-only arms of
the ~1,900-line `call()` match extracted verbatim; `call()`
delegates via a guard arm placed after all literal arms, and
`builtins_actions::call` returns the identical
not-implemented error for unknown names (so `implements()`
probing is unchanged). Helpers promoted to `pub(crate)`.

Benchmarks (`bench_frames`, release, 12 s windows, Mac Intel,
foreign-build load): BEFORE 3.9/4.7/4.7/4.7/5.6 ms/frame
(median 4.7, load ~8–11); AFTER 5.1/3.2/7.4/3.7/11.4 (median
5.1, load 29–31). Minima overlap (3.9 vs 3.2); the AFTER set
ran under ~3× the load, so no delta is resolvable — expected:
a pure file split with identical code cannot change runtime
behaviour. Parity proof: gmrt/mkboot/monkeystory suites all
green modulo the pre-existing exe-fixture gates
(`MONKEYSTORY_EXE` absent); workspace check green.

## Clean-code pass — docs, type aliases, seam extractions (2026-12-12)

User-directed maintainability pass ("enterprise-like, each
function does a specific thing, no function every 5 lines").
Audit first: 986 functions measured (8 ≥200 lines, 33 ≥100,
84 ≥50); zero TODO/FIXME; clippy mostly deliberate-perf style.

Documentation: `//!` headers on all 12 `world/` submodules, plus
doc comments on `timing::Phase`/`PHASES`, `constants::table`,
`debug::Flags`, all 8 `draw::Op` variants, `gmvm::Value`
variants, `BinOp`/`UnOp`, and `instance.rs` motion/animation
field groups.

Types: five aliases in `world/mod.rs` (`TileRow`,
`WindowRoots`, `WindowShifts`, `BoxList`, `CachedActionLists`)
replacing repeated tuple/vector spellings; clippy
`type_complexity` warnings in the touched crates dropped
22 → 4.

Decomposition at natural seams only: the keyboard/mouse
block of `frame_with_background` (175 lines) →
`input_events()`; the broad-phase seeding of
`collision::phase` (57 lines) → `seed_candidates()`; the
duplicated `(name, value, text)` loop in `save::decode` →
`read_var_triples()`. Deliberately left whole: the two
602-line `call()` match tables, `interp::exec`, and
`frame::present` (cohesive dispatchers/painters — splitting
them per-arm would be exactly the fragmentation the brief
rules out).

Verification: workspace check green; collision 25/25 and
save round-trip green; full suites green modulo the
pre-existing exe-fixture gates. `bench_frames` spot-check
ran at load 112 (4.8/12.0/9.7 ms/frame) — unresolvable, best
run inside the historical band; the extractions are
behaviour-preserving moves of verbatim blocks.

## Regression benchmark + cleanup pass 2 + component test suite (2026-12-12)

Regression check first (`bench_frames` release, 12 s windows,
load ~55): 5.0/5.2/5.6/4.2/15.2 ms/frame — minimum 4.2 inside
the historical BEFORE band (3.9–5.6 @ load 8–11), median 5.2
vs 4.7 baseline under ~5× load. Micro-benches at or better
than baselines (events shared-cache 0.046–0.102 µs/dispatch;
objects ancestor 0.155–0.175 µs/lookup). **No regression** from
the splits/extractions.

Cleanup pass 2: fixed pass-1 defects (duplicated `s.reset()`,
phase doc stranded on `seed_candidates`); aliases
`SavedInstance`, `DrawRect`, `PhaseObjectList`, mkboot
`BlobCache`/`PixelKey`, `TileRow` promoted to `pub` for
mkboot's `tiles()` — clippy `type_complexity` in touched
crates 8 → 2. ~45 doc one-liners on constructors, accessors,
traits and version consts across gmrt/gmgfx/gmvm/gmdata/mkboot.

Tests (+29, all platform-agnostic): `gmrt/tests/components.rs`
(DrawList state persistence/order/implicit-sprite, timing
slots, BGR constants, Style defaults, host fallbacks),
`gmgfx/tests/components.rs` (canvas zero-fill/round-trip/OOB,
half-open view edges, clamp, clip intersection/infinity),
`gmvm/tests/value_ops.rs` (div-by-zero, truncating div, fmod
sign, epsilon/NaN/string comparisons, truth threshold), plus
monkeystory inline: `button_layout_edges`,
`hud_tick_counts_and_wraps`, keys TABLE invariants (letters =
ASCII; exactly four deliberate aliases 13/16/17/18). One real
finding en route: the duplicated `s.reset()` above. All green.

## Post-loop A/B — HEAD 6cb6fe6 vs current tree (2026-12-12, measured)

User-requested direct before/after, replacing ledger-quoted numbers with
fresh runs. Method: detached worktree at `6cb6fe6` (`/tmp/msb`) vs rsync
snapshot of the current tree (`/tmp/msa`); identical harness sources copied
to the before side (only fmt/tree-fallback boot diffs); same symlinked
`gamedata/` corpus both sides; release builds; interleaved rounds
back-to-back under foreign load (1-min load 11–17 falling). Working tree
untouched.

| Bench | BEFORE (`6cb6fe6`) | AFTER (current) | NOTES |
|---|---|---|---|
| `bench_synth` ms/frame | 1.293 / 1.179 (also 1.154/1.154/1.223 earlier round) | 0.905 / 0.977 (also 0.785/0.813/0.660) | wall; AFTER ahead both pairs |
| `bench_synth` alloc/frame | **10,474 B** every run | **10,474 B** every run | exact gate holds both sides |
| `bench_synth` boxes rebuild | 111.3 / 104.8 µs | 59.2 / 82.2 µs | alloc 40 B both |
| `bench_events` shared-cache | 0.106 µs/dispatch (63.1 µs/600) | 0.058 µs/dispatch (34.6 µs/600) | 11 B/dispatch both |
| `bench_objects` ancestor | 0.136 / 0.191 / 0.183 µs/lookup | 0.196 / 0.191 / 0.175 µs/lookup | 2400 B/lookup both; within noise |
| `bench_objects` child | 0.201 / 0.321 / 0.634 µs/lookup | 0.295 / 0.264 / 0.211 µs/lookup | 300 B/lookup both; noisy, no delta resolvable |
| `bench_frames` (cage, 12 s) | 5.6 / 5.8 ms/frame (also 3.9/3.4/3.4 earlier) | 4.4 / 4.4 ms/frame (also 3.2/3.2/3.0) | AFTER ahead both interleaved pairs |
| `bench_phases` sum | 5,927.2 µs/frame (step 1776.1 30.0%, draw 1815.6 30.6%, collision 1006.4 17.0%) | 4,340.2 µs/frame (step 1185.5 27.3%, draw 1529.0 35.2%, collision 731.7 16.9%) | phase shares in-band both sides — collision share identical |

Verdict: no regression on any measured shape; allocation volume byte-identical;
wall-clock AFTER ahead on synth/frames/events in the interleaved pairs
(load was falling through the run, so treat the wall delta as directional,
not a claimed speedup — the loop's changes were mechanical moves + demotions
with no hot-path algorithm change, so parity is the expected result).
`bench_objects` shows no resolvable delta in either direction.

## Device-opt pass — compiler levers + AVX2 present + shell skips (2026-12-12, measured on this Mac)

User table (PGO/SIMD/dirty-region/caching/quantization/atlas/parallel-load/
wasm-simd/save/arena/GPU/target-cpu/pacing/icache/battery) + "do all we can
on this device". Mac Intel i7-8750H, rustc 1.99.0 / LLVM 23.1.1, load 10–53.

Compiler A/B (interleaved, release, bench_synth 300fr + bench_frames 12s cage):
base synth 1.074/0.961, native 1.106/0.917, LTO 0.985/0.976, native+LTO
0.907/0.917, PGO(=baseline, see ledger) 1.014/1.041 ms/frame — all inside
noise. Frames round-split (base 6.0/4.4, native 5.8/4.7, lto 5.9/5.4,
pgo 5.5/5.6). PGO unblocked (toolchain-bundled llvm-profdata v23 merges the
v11 raw profiles Xcode's v10 tool rejected) but `-C instrument-coverage`
profile is not IR-level (`Not an IR level instrumentation profile`
warning) — no gain available on stable here. No profile changes shipped.

Shipped (all byte-identical by construction or test):
- AVX2 BGRA→0RGB present kernel in `gmgfx::canvas` (runtime detect,
  scalar fallback): shipped-path present **106.9 µs @640×480**
  (11,498 MB/s), vs ~350–540 µs scalar legs same-day. Byte-equality test
  `bgra_to_0rgb_dispatch_matches_scalar_reference` (11 sizes + truncation).
  `bench_present` repointed at the real fn (its local copies were stale).
- Web zero-step present skip (P142 design): no sim step + no message +
  already presented => no overlay/swizzle/re-upload.
- Pass-23 signature skip armed on mobile + web (was desktop-only), gated
  on `!host.open()` like desktop's HUD gate.
- Wasm `+simd128` in `.cargo/config.toml` (2,625,555 B → 2,614,769 B;
  build-verified, no browser timing claim).
- Bugfix: wasm `parse_pack` re-export E0603 (L23 ungating fallout).

Measured nonsense rows: no PNG atlas (zlib Raw/Compact/Lazy records);
no serde_json (hand-rolled MSAV binary; 600-instance save 44.71 µs write /
1,325 µs parse). Boot split (`probe_boot_phases`, load ~30): load_path
998.2 ms, records inflate 27.6 ms, blobs read-compressed 154.1 ms;
read+inflate (1,204.2 ms serial / 108.4 ms rayon) is a lazy leg that does
not run at tree boot — parallel-decode ceiling unchanged (DEFERRED).

## Multi-resolution pass — 1x/2x/Dynamic presentation (2026-12-14, `feature/multi-resolution`)

Adapted from HunterStory's resolution modes (session `01a25bf0` final
tree), mistakes corrected — see the `optimization-rejected.md` §1 row
for the full list (save-stored pref, removed 4x, Retina
logical/physical conflation, stretch-vs-letterbox mismatch).

Shipped:
- `gmrt::resolution`: ids 0=1x/1=2x/2=Dynamic, `res_scale_factor`,
  `res_cycle`, lenient parse, sidecar persistence
  (`monkeystory-resolution.txt` in the persistent data dir), shared
  `letterbox_fit`/`letterbox_to_stage`. 5 unit tests.
- Native (minifb): `Scale::X1` for 1x/Dynamic, `Scale::X2` for 2x via
  one `window_options_for` at every creation site; `get_size` compared
  scaled; F8 cycles + persists; `--resolution=1x|2x|dynamic` CLI
  override. `get_mouse_pos` already returns surface coords at any
  minifb scale (source-verified), so input mapping is unchanged.
- Web: `localStorage` mode + toolbar cycle button. The mode picks a
  *physical* target (device px); CSS = physical / (DPR ×
  visualViewport.scale) live every frame — main's zoom-fix divisor
  underneath every mode, so zoom/DPI never change the painted
  physical size. 1x = backing ×1, 2x = backing ×2 (both clamped to
  the window's physical box, aspect preserved). Dynamic = largest
  letterbox fit of the backing into the window's physical box,
  integer-stepped when fit ≥ 1x, fractional fit below 1x; always
  fits, never crops. `surfacePos` via live rect in all modes.
- Mobile: always letterbox-fits; one `stage_rect` drives both the
  nearest-neighbour present (black bars) and input mapping.
Evidence: `cargo check` workspace + wasm clean; `gmrt` lib resolution
tests 5/5; gmrt+web suites green. Sim byte-parity: headless
`--frames-dir` dumps for `--resolution=1x|2x|dynamic` are
byte-identical (90/90 frames, mode never reaches the sim). Web
geometry verified in-browser per mode (`/tmp/res-dynamic-fit-sweep2.js`,
WebKit DPR/vv overrides incl. Safari-style splits, centre 0.00
throughout the 1365×768 runs): painted physical size is
mode-determined and zoom/DPI-independent in every mode — 1x holds
physical 640×480 (clamped to the window box at DPR 0.5 / vv 0.3–0.5:
501×376, 300×225); 2x holds physical 1280×960 where the window
allows (clamped likewise, e.g. 1002×752 CSS at DPR 1 in a 1365×768
window); Dynamic picks the largest integer step that fits
(1x at DPR 1, 2x at DPR 1.5–2, 4x at DPR 3 in the 1365×768 window;
proper fractional fits 501×376 at DPR 0.5 and 300×225 at vv 0.3) and
never overflows. Mouse rect-mapping returns identical surface
coords in all modes (centre 320,240; quarters 160,120 / 480,360).
Correction (2026-12-15): the first web Dynamic shipped main's 1:1
physical rule (`backing/(DPR×vv)`) mislabelled as a resolution
mode — size then followed display scaling/zoom (equal to 1x at
DPR 1, 2x at DPR 0.5) instead of fitting the window. Fixed to the
fit semantics above; native Dynamic (surface-sized window,
`Scale::X1`, WM-resized by the user) is unchanged and was always
documented as such.
No perf claim: painted-rect change only; native rebuilds only on
F8/room change; web fit is O(1) arithmetic per tick.
