# MonkeyStory, ported to Rust

A 1:1 parity port of the GameMaker 8.1 game shipped as `MonkeyStoryv400.exe`.
The runner's own semantics are decompiled and implemented; the game's own GML and
drag-and-drop actions are read out of the executable and executed verbatim. No
game logic is rewritten by hand.

**Status: the game plays.** The decompilation, the data decoder and the subsystem
notes exist and are verified; the crates below read the executable, run the
game's own GML and drag-and-drop actions, draw through the room's view, play its
music and effects through an output device, take the whole keyboard, and show the
game's own message boxes and prompts — from the title screen through character
creation into the maps, where the player walks, jumps, swings at the monsters and
teleports between maps. `docs/action-surface.md` is the behaviour surface — the 10,671 drag-and-drop
actions the objects use, the 636 code actions and the 3,194 assignments beside
them, and every call the scripts and room code make — and
`tools/action_parity.py --check` fails if any of them stops being implemented.
`docs/decompile-coverage.md` carries the remaining gap two ways: the ledger of
every analysed runner function, and a reachability pass that ranks the engine
functions the game can reach but the port has not examined. `tools/gml_names.py` audits the other direction — the variables the game's
GML mentions that nothing in the port defines, which is how a missing
`bbox_bottom` or `keyboard_key` is found before a player does (`docs/gml-names.md`).
`docs/queue.md` classifies what is left — by subsystem, and by address block — and
`decompile/notes/remaining-queue.md` says how to read it.

## Ground rules

* **Evidence or nothing.** Every claim about behaviour carries the runner address
  it came from, and every address resolves in `decompile/`. A claim that cannot
  be pointed at is marked `[INFERENCE]` or not made.
* **The original is the authority**, not the previous port. `~/Downloads/monkeystory-port`
  is a comparison target only: it is known to have extracted the game's data and
  code correctly and to have diverged in *semantics*, which is the part this port
  derives from the decompilation instead.
* **Nothing is dropped quietly.** A missing builtin, an unhandled event type or a
  decode failure fails loudly. `docs/decompile-coverage.md` is the ledger that
  makes "nothing missed" checkable: ported, identified, or unexamined.
* **No game assets in this repository.** The runtime reads the user's own
  `MonkeyStoryv400.exe`. The extracted artifacts are derived and are not
  committed.

## Layout

| Path | What it is |
| --- | --- |
| `docs/superpowers/specs/` | the design document |
| `docs/decompile-coverage.md` | the function ledger: ported / identified / unexamined |
| `docs/ledger/assignments.tsv` | the rows that ledger is built from |
| `decompile/` | the Ghidra project scripts, the export method, and what it produced |
| `decompile/notes/` | the subsystem notes: data format, execution model, GML surface |
| `tools/` | the analysis tools the evidence comes from |

## What is known, in one screen

* **Runner**: Delphi 7 PE32, image base 0x400000, Direct3D 8 for drawing,
  DirectDraw surfaces, `winmm` for audio (MCI and `sndPlaySound`) and `timeGetTime`
  for the clock. 7,488 functions analysed, 6,960 decompiled with no failures; 427
  Delphi classes recovered from RTTI with their instance sizes. Its own classes
  declare no virtual methods, so the engine is static calls — which is why the
  engine's code is reached by address, not by name.
* **Data**: header at 0x1E8480 (magic `0x0012D591`), a shuffled asset payload
  undone by `FUN_00481884`, and nine sections holding 2,273 records — 46 sounds,
  907 sprites, 154 backgrounds, 14 scripts, 3 fonts, 878 objects, 78 rooms, no
  paths and no timelines. The game's code is stored as GML *text*; the runner
  compiles it before its VM runs it.
* **Workload**: 1,252 builtins exist in the runner; this game calls 47 of them.
  `decompile/notes/gml-surface.md` lists them and the language constructs the
  parser must handle.

## Regenerating the evidence

`decompile/README.md` has the whole pipeline: Ghidra analysis, the Delphi RTTI
recovery, the coverage and function exports, about four minutes end to end. The
data side is one command:

```sh
python3 tools/unshuffle_inventory.py /path/to/MonkeyStoryv400.exe --names 6
python3 tools/gml_surface.py /path/to/MonkeyStoryv400.exe decompile/out/builtins.csv
python3 tools/function_ledger.py decompile/out docs/ledger/assignments.tsv docs/decompile-coverage.md
```
