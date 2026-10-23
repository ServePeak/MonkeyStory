# MonkeyStory 1:1 Rust port — design

Date: 2026-10-23
Status: draft for review (the subsystem sections below are filled from the
decompilation notes as they land; the goals, constraints and decisions here are
settled)

## Intent

`MonkeyStoryv400.exe` is a GameMaker 8.1 game: a Windows PE32 built by
GameMaker's Delphi runner, with the game's own content appended to the
executable as a compressed data stream. The previous attempt
(`~/Downloads/monkeystory-port`) reimplemented parts of the game's logic by
hand and drifted from the original: rooms drew the wrong scenery, panels were
missing, sizes were wrong, and every difference had to be argued case by case.

This time the port is mechanical and complete: the **runner's own semantics**
are decompiled and implemented, and the **game's own code** (GML and
drag-and-drop actions, recovered verbatim from the data) is executed by the
port's interpreter. No game logic is rewritten by hand, and nothing about the
runner is guessed.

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
* **Timing**: the runner's own pacing, taken from the decompiled frame loop and
  the room speed in the data. The port does not impose a frame rate the runner
  did not.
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

## Verification

Three tiers, strongest first, and every task in the plan names the tier it
relies on.

1. **Oracle diff** (needs Wine): scripted input replayed into both binaries,
   frame-by-frame pixel comparison plus a state dump (room, instance list,
   positions, alarm counters, variables) compared field by field. Any
   difference is a bug with an address attached.
2. **Data round-trip**: the parser's output is compared against the loader's
   own view — counts per chunk type, offsets, and decoded bytes — and against
   the frozen old port's extraction, where every disagreement is resolved in
   the decompilation's favour or recorded as an old-port bug.
3. **Decompiled-semantics tests**: for behaviour the oracle cannot reach yet
   (or cannot see), the expected value is taken from the runner's code and the
   test cites the address it came from.

## Open questions

* Whether Wine on this machine will actually run a 32-bit Direct3D 8 game, and
  therefore when tier 1 becomes available.
* The room speed and frame pacing the runner actually uses (being read from the
  frame loop and the room records).
* How much of the VCL's behaviour the game can observe (dialogs, message boxes,
  file dialogs) and therefore how exact the platform layer must be.
* The save-file layout, if it can be recovered, and whether the port should
  read the original's saves.
* Whether the mobile targets need a bundle at all, or can read the executable
  as-is.
