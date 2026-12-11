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
