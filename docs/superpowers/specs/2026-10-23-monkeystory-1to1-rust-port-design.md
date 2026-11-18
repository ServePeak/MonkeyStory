# MonkeyStory 1:1 Rust port — design

Date: 2026-10-23
Status: draft for review (the subsystem sections below are filled from the
decompilation notes as they land; the goals, constraints and decisions here are
settled)

## Intent

`MonkeyStoryv400.exe` is a GameMaker 8.1 game: a Windows PE32 built by
GameMaker's Delphi runner, with the game's own content appended to the
executable as a compressed data stream. The previous attempt
(`~/Downloads/monkeystory-port`) drifted from the original: rooms drew the wrong
scenery, panels were missing, sizes were wrong, and every difference had to be
argued case by case.

Measuring that attempt against what the decompiled loader reads shows where the
difference actually was: its extraction of the game's assets and code was
substantially right — its GML volume (160,336 bytes of code-shaped text) and its
record counts match the loader's own view — while its runtime was written by
hand rather than derived from the runner. So the parts of the game that are data
were largely fine, and the parts that are *semantics* were guessed.

This time the port is mechanical: the **runner's own semantics** are decompiled
and implemented, and the **game's own code** (GML and drag-and-drop actions,
recovered verbatim from the data) is executed by the port's interpreter. No game
logic is rewritten by hand, and nothing about the runner is guessed.

## What "1:1" means here

Four separate claims, each independently checkable:

1. **The game's content is read exactly as the runner reads it.** Every byte of
   the appended data is parsed the way the loader parses it, with the same
   counts, offsets and decoding.
2. **The game's own code runs verbatim.** The 894 recovered code bodies and
   every object action are interpreted, not translated. Anything the game does,
   it does because its own code says so.
3. **The runner's semantics are reproduced, not approximated.** Execution order
   within a step, integer and real arithmetic, rounding, the random number
   generator, collision tests, blend states, coordinate snapping, timing.
4. **Differences are explained or fixed, never tolerated.** When the port and
   the original disagree, the disagreement is traced to a specific runner
   address, and either the port is corrected or the decompilation is shown to
   say otherwise.

## Goals

* A Rust workspace that builds for macOS (arm64 and x64), Windows, Linux,
  Android and iOS, with `wgpu` as the single rendering backend.
* The runner's subsystems implemented: data loading, the GML pipeline, rooms
  and instances, events and the step order, collision, the `ds_*` structures,
  paths, timelines, drawing, sound, input, file and registry I/O.
* A covered ledger: every runner function accounted for — ported, inapplicable
  with a reason (the VCL, DirectDraw-era fallbacks), or explicitly unknown.
* Verification that does not depend on anyone's judgement: an oracle diff when
  the original runs under Wine, data round-trips, and tests pinned to
  decompiled behaviour with addresses.

## Non-goals

* Not a GameMaker editor, and not a general GameMaker 8.1 engine: only what
  this runner implements and this game can reach.
* Not a VCL reimplementation. The window, dialogs and message boxes get native
  equivalents whose observable behaviour matches, not a port of Borland's
  library.
* Not a re-host of the original runner in an emulator, and not a translation of
  the runner's instruction stream into Rust.
* Not a redistribution of the game. See Constraints.

## Anti-goals

* A port that "mostly" matches, with differences papered over by special cases
  per room, object or sprite. If the port needs an exception, the exception is
  evidence of a missing rule.
* Silent fallbacks: a missing builtin, an unhandled event type, or a decode
  failure must be loud and must fail a test, never degrade quietly.
* Hand-transcribed game logic. Rooms, scripts and events come from the data.

## Constraints

* **Assets are not committed.** The repository contains no game graphics,
  sound, fonts or data. The runtime reads the user's own
  `MonkeyStoryv400.exe` directly; the mobile builds embed a bundle produced
  locally by our own extractor. This keeps the repository a program, not a
  copy of someone else's game.
* **Licence**: GPL-2.0-or-later, carried over from the previous port (my call,
  flagged for review).
* **Rust**: edition 2021, current stable, no `unsafe` outside the platform
  layer.
* **Rendering**: `wgpu`, point sampling, the runner's blend modes, exact
  integer coordinate handling. No filtering or subpixel placement anywhere.
* **Timing**: the runner's own pacing, verified as a fixed timestep of
  `1_000_000 / room_speed` microseconds per frame — room speed read per room,
  clamped to at least 1 — measured with `QueryPerformanceCounter` (falling back
  to `GetTickCount`), paced by a sleep plus a busy-wait that keeps pumping
  messages, presented with no VSync, and skipping the present when a frame
  overruns.
  **The game's rooms store 30**, so the original runs at 30 Hz (33,333 µs per
  frame), not 60: `Monkey Cage`'s record reads `1300 x 550, speed 30, persistent
  1, colour 0xC0C0C0` directly, and the twenty rooms whose fields anchor on that
  colour all read 30. Confirming the remaining rooms needs the room field map
  that `notes/` is still being written for. The port does not impose a frame rate
  the runner did not have, and it does not "improve" the pacing: a fixed step
  with the same skip behaviour is what makes the oracle diff meaningful.
* **Evidence discipline**: every ported behaviour carries the runner address it
  came from, in the code, and every claim in the notes cites the decompilation.
* **The old port is frozen** at `~/Downloads/monkeystory-port`. It is a
  reference to diff against, never a source of truth; its data extraction is
  known to be incomplete (no room speed, no views, no timelines or paths, no
  data files, no extensions).

## Decisions, with the alternatives that were considered

**Parity verification: install Wine here and diff against the original.**
Alternatives: capture the original on a Windows machine (authoritative but a
slow loop, and the user has to drive it), or argue parity from the
decompilation alone (cheap, weakest). Wine gives an automated, repeatable diff
of the real thing, so it is the primary oracle; the user's own captures remain
the tie-breaker if Wine misbehaves. Until it is running, parity rests on the
other two tiers.

**Port depth: behaviour, with literally translated cores.** Alternatives:
idiomatic Rust everywhere (less code, but small numeric drift is exactly what
broke the last attempt), or mechanical function-by-function translation of the
whole runner including unreachable code (most literal, largest, and it would
port DirectDraw fallbacks and Borland runtime helpers that this game's path
never executes). The chosen middle: every observable behaviour implemented in
Rust, but the numerically exact cores — the VM's dispatch and arithmetic, the
random generator, the drawing maths, collision — transcribed from the
decompilation. Game code is never rewritten.

**Coverage: everything the runner implements.** Alternatives: only what the
game's content can reach (smaller, but a reachability claim that has to be
re-proved every time a subsystem is touched), or reachable plus the cheap
unreachable parts. Everything gets implemented, and reachability is recorded as
documentation rather than used to justify omission.

**Targets: `wgpu` on all five platforms.** Alternatives: SDL2 with OpenGL ES
(closest to the Direct3D 8 era the runner targets, but an older stack), or
desktop first with mobile deferred (same core either way). One backend over
Metal, D3D12, Vulkan and GLES keeps the mobile targets honest from the start.

**Old port: frozen, fresh start.** Alternatives: reuse its parser (inherits its
assumptions, which are the ones being corrected), or delete it (loses a useful
diff target). It stays as a comparison oracle.

## Architecture

The runner's own structure drives the crate boundaries. Each crate is named for
the runner subsystem it implements, so that the coverage ledger and the code
have a one-to-one relationship.

| Crate | Responsibility | Runner counterpart |
| --- | --- | --- |
| `gmdata` | The appended data stream: every chunk and record, decoded exactly as the loader does. No engine logic. | the loader |
| `gmvm` | Value model, parser and interpreter for GML, the builtin registry, variable scopes. Runs the game's code. | the code pipeline |
| `gmrt` | Rooms, instances, objects, sprites, events and the step order, collision, `ds_*`, paths, timelines, timing, and the draw list. | the runtime core |
| `gmgfx` | The renderer: texture pages, primitives, blend modes, surfaces, on `wgpu`. | the graphics device layer |
| `gmsnd` | Sound and music behaviour and the formats found in the data. | the audio layer |
| `gmplatform` | Window, input, timing clock, file and registry I/O, dialogs: the host interface, one implementation per platform. | the platform layer |
| `monkeystory` | The binary: reads the executable or a bundle, wires everything, exposes the hooks the parity harness uses. | the launcher |

The coverage ledger (`docs/decompile-coverage.md`) is generated from
`decompile/out/functions.csv` plus a per-function classification, so "nothing
missed" is a checkable artifact rather than a promise.

## The game's data, as verified

The container is settled and written up in `decompile/notes/data-inventory.md`,
derived from the runner's own code rather than inferred: a header at 0x1E8480
(magic `0x0012D591`, version `0x320`), a shuffled asset payload whose transform
the runner undoes in `FUN_00481884`, and a decoded stream of nine sections
holding 2,273 records — 46 sounds, 907 sprites, 154 backgrounds, 14 scripts,
3 fonts, 878 objects and 78 rooms, with empty index slots distinguished from
real resources by their four-byte length.

Two of its consequences shape the work:

* **The game reaches less of the runner than the runner implements.** It has no
  paths, no timelines, no data files and no triggers. Those subsystems still get
  implemented, but they cannot be exercised by this game, so their verification
  is necessarily the decompiled-semantics tier and the ledger must say so rather
  than implying coverage.
* **The previous port's asset counts were right**, so the drift being corrected
  is in the engine, not in the extraction. That is where the port's effort and
  the ledger's attention belong.

## The engine, as verified

`decompile/notes/execution-model.md` holds the full static model with an address
for every claim. The parts the port hangs on:

**The frame** is `FUN_0053e53c`, and the step order is the parity core:

1. device-lost and overlay guards; a "can step" gate;
2. pre-step: each instance's position `+0x50..0x5c` is copied to
   `+0x70..0x7c` (the previous-frame snapshot, `xprevious` first), then
   `FUN_004ab3e8` copies the path position `+0x110` into
   `+0x118`/`path_positionprevious` (this game uses no paths);
   gravity and friction are NOT applied here;
3. `FUN_0053a8b4(1)` — the first step phase;
4. in order, each gated on room state `PTR_DAT_0058f604 == -1`: **timeline**
   (`FUN_0053b184`), **alarm** (`FUN_0053a7dc`, which decays `alarm[0..11]` at
   instance `+0xd4`), **keyboard** (`FUN_0053a038`), **joystick** (`FUN_0053a5cc`),
   **mouse** (`FUN_0053a43c`), then `FUN_0053a8b4(0)`;
5. only if no phase warped the room: the motion loop (`FUN_004ac034` applies
   friction first and then the gravity vector at `FUN_004abfbc`, and moves
   `x/y`; `FUN_004ac2d4` advances paths, `FUN_004abf7c` refreshes the path
   position/bbox), then `FUN_0053ab34` — the Outside Room,
   Outside View and Intersect Boundary View other-events — then **collision**
   (`FUN_00539bb4`, inheritance-aware), then `FUN_0053a8b4(2)`;
6. then `FUN_004be7bc` prepares the draw, `FUN_004aefb0` removes destroyed
   instances, and `FUN_004bf830` calls the camera follow `FUN_004beca4` after
   the Draw events and before it presents each view. `FUN_004af130` afterwards
   is the **animation advance** (`image_index += image_speed`), followed by the
   Animation End event (7, 7), a frame counter, and `FUN_00513ec8`. Draw events
   read the previous camera; the presented list uses the followed camera.

The *sequence* above is read from the code and verified. The labels are too:
`FUN_0053a8b4(n)` dispatches the n-th entry of the Step event slot (index 3 of
the 12-entry table at `0x006d2f78`, initialised by `FUN_00539a98`) — so the three
calls map directly to GM8's step sub-events, with `n` as the sub-event selector
passed through to `FUN_004b20b0(inst, inst, def=3, event=n)`:

| `a8b4` arg | Sub-event | GML name | When in the frame |
| --- | --- | --- | --- |
| `1` | 1 | Begin Step | before timeline/alarm/keyboard/joystick/mouse |
| `0` | 0 | Step (normal) | after all input phases, before draw |
| `2` | 2 | End Step | after collision, before the draw pass |

This is confirmed by `strings.csv` (5874b8 `ev_step`, 587d58 `ev_step_normal`,
587d70 `ev_step_begin`, 587d88 `ev_step_end`) and the GML enum switch in
`FUN_0053a8b4` (`0053a8b4_FUN_0053a8b4.c` lines 84-85: `local_20 * 4`
indexing into the Step slot). The regular Step Event is **not** folded into the
`def 7` motion sub-event — it lives entirely in `a8b4` itself, which walks the
Step event slot (table entry 3) and dispatches each registered action with
`def=3` and `event=param_1`. Full details in `execution-model.md` §8.

Every phase re-checks the room-state word; the first one that changes it (a room
goto) short-circuits the chain, so the remaining step events *and the whole draw
phase* are skipped. That is the "instant warp" behaviour, and reproducing the
gating faithfully matters more than reproducing any single event handler.

**Event dispatch**: `FUN_004b20b0(a, b, def, event)` → `FUN_004b1ffc` →
`FUN_004b1e34(CActionList, def, event, &owner)` (which walks parent objects first
when `def == 4`, the only structural rule the runner applies) → `FUN_004b1d8c`,
which switches on the action's type: 1 container (recurse), 5 GML code, 6 next,
7 break. `0x00989680` is the break sentinel.

**Instance fields** (`CInstance`, 368 bytes) are in
`decompile/notes/instance-fields.md`, derived not from reading decompiled C and
attributing offsets by eye but from the accessors GameMaker itself calls when GML
reads each variable (`tools/instance_fields.py`): `sprite_index` +0x08,
`image_index` +0x10, `image_speed` +0x18, the `image_*` block from +0x20,
`mask_index` +0x44, `depth` +0x48, **`x` +0x50, `y` +0x58**, `xstart` +0x60,
`ystart` +0x68, **`xprevious` +0x70, `yprevious` +0x78**, `direction` +0x80,
`speed` +0x88, `friction` +0x90, `gravity_direction` +0x98, `gravity` +0xa0,
**`hspeed` +0xa8, `vspeed` +0xb0**, `solid` +0xc9, `persistent` +0xca, the
`path_*` block from +0x110, and the timeline fields +0x150 to +0x169; plus
`+0xcc` the action-list pointer, `+0xd4[0..11]` alarms (from their setter) and
`+0x108` the alive flag.

Deriving that map corrected a real error in the engine notes: after the draw
pass and the camera follow, the step loop runs `image_index += image_speed` and an
animation wrap that runs the Animation End event (`def 7`, sub-event 8) — not
`x += hspeed` with camera clamping. `x += hspeed` happens earlier, in
`FUN_004ac034`'s motion loop after Step.

**The room machine.** Room numbers are 0-based indices validated by
`FUN_004b0aa0` (`0 ≤ idx < DAT_0058d4d4`, room count). The room table lives in
three `.data` arrays: `DAT_0058d4cc` (`CRoom **` array, populated by `FUN_004b0938`),
`DAT_0058d4d0` (parallel `char **` name array), `DAT_0058d4d4` (room count).
Room name resolution goes through `FUN_004b0b10` (linear scan of `DAT_0058d4d0`).

A separate room-order array at `DAT_006c73f4` (populated by `FUN_004b0e04` from
data-section magic `700`) powers `room_first` / `room_last` / `room_goto_previous`
/ `room_goto_next`: `room_first = array[0]` (`FUN_004b0e78`, also
`orphan_0051f25c` at 0x0051f25c), `room_last = array[count-1]`
(`FUN_004b0e80`, also `LAB_0051f278` at 0x0051f278), and the walkers
`FUN_004b0e90` (forward, for `room_previous`) / `FUN_004b0ec4` (backward, for
`room_next`). **Inference (not yet byte-confirmed):** the array contains the
sequential sequence `[0, 1, ..., 77]`, so `room_first = 0` and `room_last = 77`.

Room state is held indirectly through pointers in `.data` → `.bss`:

| Variable | `.data` VA | `.bss` target | Meaning |
| --- | --- | --- | --- |
| `PTR_DAT_0058f604` | 0x0058f604 | 0x006c73cc | room-state word (warp gate) |
| `PTR_DAT_0058f408` | 0x0058f408 | 0x006c73c8 | current room index |
| `PTR_DAT_0058fac4` | 0x0058fac4 | 0x006c73c4 | current room `CRoom *` |
| `PTR_DAT_0058f5f8` | 0x0058f5f8 | 0x006c73c0 | room-pointer array base |
| `PTR_DAT_0058f43c` | 0x0058f43c | 0x0058d47c | transition kind (0 = instant cut) |

The state word values: `-1` = running, `≥ 0` = pending warp to that room,
`-100` = stop (game_end), `-200` = game restart, `-300` = reload (save-load),
`-400` = error sentinel (invalid room / boundary violation).
`FUN_0053e810` (the per-frame spine) dispatches these at the top of each frame.

Room GML handlers are all stdcall leaves that read the room index from the GML
argument variant via `FUN_00403498` (x87 `fistp` ROUND) — `room_goto` does **not**
accept string names; `room_name()` is a separate lookup (`FUN_0051cad0` →
`FUN_004b0b10`):

| GML function | Handler VA | Core call | Notes |
| --- | --- | --- | --- |
| `room_goto` | 0x0055cf78 | `FUN_004e5668(num, kind)` | `kind` read from `PTR_DAT_0058f43c` |
| `room_goto_previous` | 0x0055cf98 | `FUN_004e571c()` | errors "Moving to previous room before the first room." |
| `room_goto_next` | 0x0055cfac | `FUN_004e5794()` | errors "Moving to next room after the last room." |
| `room_restart` | 0x0055d098 | `FUN_004e5808()` | `FUN_004e5668(current, kind)` |
| `room_previous` (GML) | 0x0055cfc0 | `FUN_004b0e90(arg)` | returns -0.5 if at first room or invalid |
| `room_next` (GML) | 0x0055d02c | `FUN_004b0ec4(arg)` | returns -0.5 if at last room or invalid |
| `room_first` / `room_last` | 0x0051f25c / 0x0051f278 | `FUN_004b0e78` / `FUN_004b0e80` | float return |
| `is room_first` / `is room_last` | 0x0054bc4c / 0x0054bc80 | — | bool-as-float, compare `PTR_DAT_0058f408` |

`FUN_0053dcf8(room_idx, create_instances_p)` (0x0053dcf8) is the room loader: it
sets the state word to `-1` (running), updates the current-room index
(`PTR_DAT_0058f408`) and current-room pointer (`PTR_DAT_0058fac4`), lazily creates
a `CInstance` only if `*PTR_DAT_0058f5f8[room_idx] == NULL`, restores persistent
instances (`DAT_0058f190` count, buffer `DAT_006d3050`), dispatches the Creation
Event (`FUN_004b20d8(7, 2)` when `create_instances_p`), runs room creation code,
and fires Game Start (`FUN_004b20d8(7, 4)`). `FUN_0053e270(0)` tears the room down
(Destroy Event, persistent save, room-pointer free on non-persistent rooms).

Room save/load uses `.MSAV` files (`FUN_004e5b10` save, `FUN_004e58c5` load):
the format begins with magic `0x21c`, then the game version, then the room state
fields in order — current room index, transition kind, room-state word, and
several more `.data`-backed variables, then the instance list. On load, the
current-room pointer is re-derived from the room-pointer array.

The **instant-warp** behaviour that the frame loop depends on: every phase in
`FUN_0053e53c` §2 checks `*(int *)PTR_DAT_0058f604 == -1`; the first one that
changes it (a room goto) short-circuits the chain, so the remaining step events
*and the whole draw phase* are skipped. This is the one room-state property the
port must reproduce faithfully — see `execution-model.md` §8.

**The GML pipeline, and the one decision it forces.** The data stores the game's
code as *text* (verified in `data-inventory.md`), and the runner's VM executes
*compiled* code — `FUN_00528b3c` errors with "Internal Error: Executing
non-compiled code." when `CCode+8` is clear, copies a bytecode buffer from
`CCode+0x48` when `CCode+4 == 3`, and otherwise dispatches to the *expression*
switch `FUN_0052786c` (type 2) or the *statement* switch `FUN_00528ae8`. So the
runner compiles the text at load and runs the result.

The port has two ways to match that:

* **Port the compiler and the bytecode VM**, reproducing the runner's compiled
  form exactly (most literal; requires reverse-engineering the bytecode format
  and the opcode switches, which the notes call the biggest remaining surface,
  and the game's `execute_string` would then need runtime compilation too).
* **Parse the GML text and transcribe the VM's semantics** — the value model,
  operator behaviour, integer/real rounding, comparison and argument-evaluation
  order, taken from `FUN_00528ae8` and `FUN_0052786c` — without reproducing the
  bytecode layer (my call, flagged for review). The bytecode is not observable
  unless something reads it, and nothing in this runner does; `execute_string`
  becomes a parse-and-evaluate, which is simpler than compiling too.

The second is what the "behaviour with literally translated cores" choice points
at: the *numerically exact* parts (arithmetic, rounding, coercion, ordering) are
transcribed from the opcode switches either way, while the intermediate
representation is not reproduced. If the oracle later shows an observable
difference that comes from the compiled form, this ruling is the one to revisit.

`decompile/notes/subsystem-gml.md` documents both sides of that choice, so the
ruling is cheap to reverse: the lexer's keyword and operator tables with their
opcode values, the 56-byte bytecode instruction and its fields, the statement and
expression dispatch tables, the signal values (`-2` exit, `-3` break, `-4`
continue, `-1` error), and the compile error format. The parts the port takes
either way, all verified against the source:

* **A value is 24 bytes**: a type tag (0 real, 1 string), a double, and a string
  pointer. Argument buffers are 16 of them — `FUN_00526fc0` sizes its buffer at
  384 bytes and initialises exactly 16.
* **A call carries its argument count at instruction `+0x28` and its target id at
  `+4`**; ids below 100,000 are builtins, 100,000 to 500,000 are scripts, and
  500,000 and up are library functions. That offset scheme is how the port's
  dispatcher must resolve names too.
* **Arrays are two-dimensional with a fixed row width**: index 32,000 is the row
  and the remainder the column, which is observable through `ds_*` and array
  bounds and therefore not an implementation detail to improve on.
* **The builtin registry** is 1,252 entries of 80 bytes (64-byte name, handler,
  minimum argument count, Pro flag). Two independent readings — this note's and
  `tools/extract_builtins.py`'s — agree on the total and on the entry layout,
  though they attribute registrations to the 13 registration functions
  differently; the note's attribution is the one to check against the source
  when it matters.

## What the game's own code needs

Measured from the decoded code sections (`tools/gml_surface.py`, results in
`decompile/notes/gml-surface.md`), which is the interpreter's real workload:

* 183,353 bytes of GML across 2,150 code-shaped runs: scripts whole, object
  events inline, room creation code.
* **47 of the runner's 1,252 builtins are called by the game.** The rest of the
  names it calls are its own scripts (`expbar`, `healthbar`, `get_integer`'s
  neighbours, `get_nth`, `slotre`, `slotscr`, `slotmove`, `mpbar`).
* By call count the workload is dominated by `draw_sprite` (594), `random`
  (394), `round` (205), `string` (128), `show_message` (113), `ceil`/`floor`
  (102 each), `keyboard_check` (82), `sound_loop` (81), `instance_create` and
  `instance_destroy` (80 each), `place_meeting` (77), `draw_text` (76),
  `sound_isplaying` (73).
* The parser must handle: member access (3,254), `if` (998), array subscripts
  (561), compound assignment (457), `else` (281), `self` (265), `argumentN`
  (75), `break` (75), `case` (74), `with` (63), `global.` (50), `var` (36),
  `switch` (18). It never sees `while`, `for`, `until`, `repeat`, `all`,
  `noone`, `continue`, `exit`, `return`, `++`/`--`, `&&`/`||`, `div`/`mod`,
  bit shifts or the bitwise builtins.

The plan therefore implements the interpreter completely but orders the builtin
work by this measurement, and the oracle can only ever verify the 47 that this
game reaches — the other 1,205 are covered by the decompiled-semantics tier.

One corroboration worth recording, because it was measured twice by different
methods: none of the 47 is a `d3d_*` builtin. That agrees with the render note's
finding, from the other direction, that the game's own code never calls the 3D
family — so the D3DX8 DLL the executable bundles is loaded, resolved, and unused.
The whole `d3d_*` family, and D3DX8's matrix conventions with it, is
completeness work with no way to test it against this game.

## Verification

Three tiers, strongest first, and every task in the plan names the tier it
relies on.

1. **Oracle diff** (needs Wine): scripted input replayed into both binaries,
   frame-by-frame pixel comparison plus a state dump (room, instance list,
   positions, alarm counters, variables) compared field by field. Any
   difference is a bug with an address attached.
2. **Data round-trip**: the parser's output against the loader's own view —
   counts per section, record names, offsets, decoded bytes — and against
   `tools/unshuffle_inventory.py`, whose numbers are the ones recorded in the
   data note. Any disagreement is resolved in the decompilation's favour or
   recorded as a defect of the other reader.
3. **Decompiled-semantics tests**: for behaviour the oracle cannot reach yet
   (or cannot see), the expected value is taken from the runner's code and the
   test cites the address it came from. This is the only tier that can cover
   paths, timelines and data files.

## Open questions

* Whether Wine on this machine will actually run a 32-bit Direct3D 8 game, and
  therefore when tier 1 becomes available.
* The per-room frame rates: the pacing *mechanism* is verified (fixed step,
  `1_000_000 / room_speed`, sleep plus busy-wait, no VSync, skipped present), but
  the values each room sets are still being read out of the room records.
* How much of the VCL's behaviour the game can observe (dialogs, message boxes,
  file dialogs) and therefore how exact the platform layer must be.
* The save-file layout (`MSAV`), and whether the port should read the original's
  saves — that would be the strongest available fixture.
* Whether the mobile targets need a bundle at all, or can read the executable
  as-is.
