# The identical port — spec

This document is the contract for what "done" means from now on. The goal is
not "a port that plays like MonkeyStory". The goal is **every function in the
runner accounted for**: each one either transcribed, or explicitly proved
unreachable by the game, with the proof recorded. No function is skipped
because it looked boring.

## The distinction that governs all the work

"1:1 parity" applies at different strengths to different layers. The spec is
explicit about which strength applies where, because the platform constraint
(macOS/Windows/Linux/Android/iOS, Rust backbone) is a *given of the project*
and cannot be traded away either — a word-for-word x86 transcription that
only runs under Wine fails the original request.

| Layer | Source | Required strength |
| --- | --- | --- |
| Game data (rooms, objects, sprites, GML, DnD records, sounds) | parsed from the exe | **byte-identical**; the loader must reproduce the original bytes for every resource |
| Runner semantics: GML VM, DnD interpreter, builtins, event model, collision, motion, room control, save format | `decompile/out/decompiled/*.c` | **transcription parity**: behavior derived from the decompiled C of the *specific* function, cited by address, never from GM8 lore or memory |
| Engine math (fixed-point, blend rounding, random, timing) | same | **bit-exact**: unit results must equal the C twin's outputs on exhaustive or adversarial input sets |
| Platform surface (DirectDraw/D3D8/DirectSound/DirectInput/Win32/VCL forms) | same | **contract parity**: the API contract transcribed from the decompiled call sites (what state the runner keeps, what it passes, what it does with returns), re-hosted on winit/rodio; the pixel/audio *results* still bit-exact against the oracle |
| Delphi VCL plumbing (form widgets, COM boilerplate, editor leftovers) | same | **reachability verdict**: transcribe it if the game's own code calls it; otherwise record `unreachable` with the call-graph proof |

## The two tracks

The project runs two tracks concurrently. Neither waits on the other.

**Track A — the C twin.** A compilable C program (C99, no external deps)
built by transcribing the decompiled functions *in dependency order*, starting
from the 37 already-ported and the 320 note-identified functions and working
outward through `calls.csv`. The twin is the reference implementation: it must
compile, link, and run on every platform, and its outputs (frame buffers,
audio callbacks, RNG sequences, save-file bytes) are the ground truth the
Rust port must match. The twin deliberately keeps the original's integer and
floating-point operations as written — that is what makes it a reference.

**Track B — the Rust port.** The existing crates, upgraded one function at a
time from "behavior plausibly implemented" to "transcribed from address X",
with the twin as the test oracle. Where a Rust function is upgraded, its
`docs/ledger/assignments.tsv` row must cite the source address.

When a disagreement appears between the twin and the current Rust code, the
twin wins until the *decompilation itself* is shown wrong — and any such
finding is recorded as a note in `decompile/notes/`, not silently patched.

## Completion gates (per function)

A function leaves the unexamined set only through one of these gates, and the
ledger records which:

1. **transcribed** — a Rust (twin and/or port) implementation exists whose
   behavior was derived from that function's decompiled C, with the address
   cited. Verified by unit tests that compare against the twin.
2. **grouped** — the function is one of a family (e.g. 24 colour-constant
   loaders) whose behavior is fully captured by one transcription covering
   the family; the ledger cites the family head.
3. **unreachable** — the call graph from the game's actual execution paths
   (`gml-surface.json` + entry-point reachability from `calls.csv`) cannot
   reach it, and no dynamic dispatch table lists it. The proof (the
   reachability run) is committed with the verdict.
4. **platform** — the function's behavior is entirely inside a Win32/DirectX
   call the host platform replaces; the twin records the exact call contract,
   and the port's re-hosting is checked by the oracle surfaces (pixels,
   audio, input edges).

Nothing else counts. "Looks right in the sweep" is not a gate.

## The oracle (the thing that makes this finite)

Bit-exact claims need a running original to differ against. The oracle stack:

1. **Wine pixel capture** — the blocker. The original presents through D3D8;
   the only robust capture is a D3D8 hook DLL injected into the Wine process
   that wraps the swapchain's `Present` and dumps the backbuffer to a file.
   `tools/oracle-capture.c` exists; the work is the wrapper DLL and the
   injection. Until it works, pixel parity is *asserted only where the port
   and twin agree*, and the audit says so.
2. **The C twin as oracle** — works offline, every platform, no Wine. The
   twin is the primary day-to-day oracle; the Wine oracle is the periodic
   confirmation that the twin itself matches the original.
3. **Scripted traces** — `--script=FILE` input, frame dumps, byte-compare.
   Deterministic already; extended to audio RMS windows and RNG state.

## Scale, stated honestly

- 12,529 functions analyzed; 10,578 decompiled to C (0 failures), remainder
  are data or thunks pending sweep reconciliation.
- 1,262 VCL vtable methods and ~1,951 imports/thunks — mostly gate 3/4.
- The unexamined engine core: **5,530 functions, ~894 KB**, of which the
  call-graph-reachable unnamed set is 734 functions / 94 KB
  (`docs/queue.md` — already classified into 14 subsystem groups).
- Single-threaded throughput measured so far: a nontrivial runner function
  takes on the order of an hour to read, twin, and pin. **The throughput is
  not the wall — serialization is.** Most of that hour is reading and
  re-deriving context that any worker with the decompile bundle in hand
  reproduces independently. The plan below therefore parallelizes on
  subagents; the schedule is stated in waves, not years.

## Parallelization model (subagents)

The work decomposes cleanly because the evidence base already is a
decomposition: one function = one `.c` file under `decompile/out/decompiled/`,
one ledger row, one or more tests. The rules that make parallel safe:

- **Phase 0 before Phase 1.** No transcription wave launches until the
  decompile itself is certified complete: every function Ghidra analyzed is
  decompiled (0 failures maintained), every *unanalyzed* byte range in
  `.text` has been through the orphan/sweep scripts and either gained a
  function or is recorded as data with a reason. A transcription of a
  partial decompile is a port of the wrong program.
- **The interface contract is the work queue.** A wave is defined by a
  manifest: the function list, the shared types/files workers may touch
  (read-only), the one file each worker owns (its twin module + tests), and
  the target gate. Workers never edit shared headers; they emit proposals.
  An integrator applies them, builds, and runs the workspace suite.
- **Batches are leaf-first.** Each wave's functions are chosen so their
  callees are already transcribed (previous waves) or platform stubs. This
  removes read-after-write hazards on the twin's shared state.
- **Per-worker definition of done** is the spec's gate for that function,
  plus: builds, suite green, ledger row cites the address, and the diff is
  limited to owned files. A worker that needs a shared change stops and
  reports the need; integrators do shared changes between waves.
- **Wave sizes** are bounded (≤ 32 concurrent workers, the platform cap) and
  measured: the ledger's rows-per-hour is recorded per wave so estimates
 
## Milestones

| # | Milestone | Exit test |
| --- | --- | --- |
| P0 | **Decompile certification**: full orphan sweep, every analyzed function decompiled or recorded-as-data, coverage regenerated and committed | `Coverage.java` shows 0 unaccounted `.text` bytes; ledger count == analyzed count |
| M0 | Oracle unblocked: D3D8 hook DLL captures the original's frames under Wine | a frame from the original on disk, diffable |
| M1 | Twin runs the game loop end to end (boot → title → room) with a stubbed platform layer | twin produces a frame buffer from real game data |
| M2 | The 734 reachable unnamed functions all carry a gate verdict | `docs/queue.md` empty of unclassified rows |
| M3 | RNG, timing, fixed-point, blend rounding: bit-exact vs the twin on adversarial inputs | differential math tests green |
| M4 | Wine-vs-port pixel diff over the scripted journey ≤ named pixel budget | the diff report itself |
| M5 | Audio contract (74 `sound_isplaying` sites, loop keepalives) matches the twin's mixer | audio harness green |
| M6 | Full workspace: every ledger row cites an address or a verdict; the unexamined count is 0 | ledger completeness check in CI |
| M7 | Save/load byte parity: `game_save` files round-trip identically through twin and port | save diff green |

CI runs the ledger completeness check (M6) continuously: any new function
Ghidra reports without a verdict fails the build. That is the enforcement
mechanism for "everything gets analyzed" — it stops being a promise and
becomes a test.

## What is already done and must not regress

The parity audit (`parity-audit.md`) holds the completed items: frame-assembly
order, draw-order contract tests, `room = x` warps, wgpu↔rasterizer pixel
parity, 78-room sweep at 120 frames, the DnD comparison table settled from
the anticheat, globals persistence across room changes, Game Start wiring,
`image_blend` in sprite draws. The suite is at 248+ green. Each was a
differential finding; each has a regression test.

## Ground rules

- Every behavioral claim cites an address or a file under `decompile/`.
- GM8 folklore ("GM8 does X") is admissible only as a *pointer* to verify,
  never as evidence.
- The twin is never "cleaned up". If its code looks wrong, the decompiled C
  is re-read; if the decompiled C is wrong, the assembly is re-read; if the
  assembly is ambiguous, the finding is documented and the ambiguity
  resolved by experiment against the original.
- No new function is marked transcribed without a test comparing it to the
  twin or the original.
