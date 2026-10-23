# The runner decompilation

This directory is the evidence base for the port: the GameMaker 8.1 runner
(`MonkeyStoryv400.exe`) decompiled with Ghidra, plus everything needed to
reproduce and audit it. Nothing in the port may rest on a claim that does not
trace back to a file here.

## Provenance

| | |
| --- | --- |
| Input | `MonkeyStoryv400.exe` |
| Whole file | 51,931,684 bytes, sha256 `f8b9f4617b1cbac564e696ffa583e1217258422066bc5c4ea17e8092d67a903f` |
| Runner image | `MonkeyStoryv400.pe.bin`, 1,970,176 bytes (offset 0x0-0x1e1000), sha256 `abbe2b028df64d6af7454e992897a0283f927b2bd32c3c9b4296cea9b2e7c3c8` |
| Appended game data | 49,961,508 bytes, offset 0x1e1000 to end of file |
| Compiler | Delphi 7 (`borlanddelphi` calling convention, `x86:LE:32:default`), image base 0x00400000 |
| Graphics / audio | `d3d8.dll` (`Direct3DCreate8`), `ddraw.dll` (`DirectDrawCreate`), `winmm.dll` (MCI, `sndPlaySoundA`, `timeGetTime`, joystick) |
| Ghidra | 12.1.4, `/opt/local/share/java/ghidra-12.1.4` (the MacPorts install is the one with the native macOS decompiler) |

The image is trimmed to the PE because the appended 49,961,508 bytes are game
data, not code: keeping them would only slow analysis down. The full
executable stays the authority for the data.

## Reproducing

```sh
G=/opt/local/share/java/ghidra-12.1.4/support/analyzeHeadless
S=decompile/ghidra/scripts
# 1. analyse once (about 70 s; 7,488 functions, 1,262 of them vtable methods
#    that nothing calls directly)
$G decompile/ghidra ms400 -import decompile/MonkeyStoryv400.pe.bin \
   -processor x86:LE:32:default -cspec borlanddelphi -max-cpu 12
# 2. recover Delphi class information from the RTTI in the image
python3 tools/delphi_rtti.py decompile/MonkeyStoryv400.pe.bin \
   decompile/out/functions.csv decompile/out
# 3. label the VMTs, create the methods the disassembler never found, re-analyse
$G decompile/ghidra ms400 -process MonkeyStoryv400.pe.bin -noanalysis -max-cpu 12 \
   -scriptPath $S -postScript ApplyDelphiRtti.java \
   decompile/out/delphi_classes.csv decompile/out/delphi_vtable_methods.csv
# 4. export the inventory and the decompiled C
$G decompile/ghidra ms400 -process MonkeyStoryv400.pe.bin -noanalysis -max-cpu 12 \
   -scriptPath $S -postScript ExportAll.java inventory "$PWD/decompile/out"
$G decompile/ghidra ms400 -process MonkeyStoryv400.pe.bin -noanalysis -max-cpu 12 \
   -scriptPath $S -postScript ExportAll.java decompile "$PWD/decompile/out"
```

## What is here

`out/functions.csv` - 7,459 functions (address, name, calling convention,
parameters, body size, prototype). `out/calls.csv` - 19,256 caller/callee
edges. `out/strings.csv` and `out/string_xrefs.csv` - 3,920 string literals
and the function that references each one; this is how subsystems get
identified. `out/data.csv` - 66,136 defined data items. `out/imports.csv` -
535 imports with the library for each. `out/symbols.csv`, `out/blocks.txt`,
`out/entry.txt`, `out/namespaces.csv`.

`out/decompiled/` - 6,934 decompiled functions, one `.c` file each, indexed by
`out/decompiled/index.csv`. Every function Ghidra found decompiles cleanly
(0 failures).

`out/delphi_classes.csv`, `out/delphi_vtable_methods.csv`,
`out/delphi_classes.json` - 427 classes recovered from Delphi's own RTTI, with
parent, instance size and vtable slots. `tools/delphi_rtti.py` does the
recovery; it finds a class by its `vmtSelfPtr`, which is the one dword in the
image that points at its own address plus 76.

`notes/` - the subsystem documents written from this decompilation: the data
format, the GML pipeline, rendering and timing, sound/input/file I/O, and the
execution model. Each claim there cites an address here.

## How complete it is, and what is still open

Measured on the current project, not asserted:

* 12,529 functions analysed, 10,577 decompiled, **1 failure**. 1,262 are VCL
  methods reachable only through a vtable, 950 were claimed from runtime tables,
  and 3,922 from orphan runs (see below).
* `.text` is 1,583,616 bytes: 1,189,707 are instructions, 116,541 are defined
  data, and 277,368 (17.5 %) are neither.
* Completeness is measured in three states, not two. Instructions *inside* a
  function are the decompilation; instructions decoded but *outside* every
  function are orphan code; bytes not decoded at all are the third. The middle
  state hid 214,575 bytes in 4,963 runs - 7.6 % of `.text`, including GameMaker's
  whole per-instance variable accessor cluster at 0x00523xxx - because nothing
  calls those small functions directly and Ghidra's function bodies are address
  sets with gaps. `OrphanCode.java` finds and claims them, and the coverage and
  flow-audit numbers above are what it left behind. Many claimed runs are
  fragments of larger functions rather than functions in their own right; the
  ledger counts every one instead of hiding them.
* Those undefined bytes look like data, with the evidence stated rather than
  assumed: of 165,277 references in the program, exactly one control-flow target
  lands inside them and it is a jump table referring to itself, and a sweep for
  compiler prologues across them produced 63 candidates none of which decoded.
  The limit of that evidence: a thunk-shaped function with no prologue and no
  reference would evade both tests, so this is strong, not exhaustive.
  `out/coverage.txt`, `out/undefined_ranges.csv` and `out/function-quality.csv`
  carry the details.
* 440 functions have bodies under 10 bytes. Some are real one-instruction
  methods (`ret`, an atomic exchange, small getters); `out/functions.csv` and
  `out/function-quality.csv` flag them so nothing here is taken on trust.
* The engine itself is still unexamined function by function: 8,990 functions,
  909,829 bytes, of which 304 are identified by a note and 21 are ported.
  `docs/decompile-coverage.md` is the ledger, and every one of them has to end up
  either ported with an address citation or explained as not applicable.
* Class instance sizes come from the RTTI and the field offsets now come from the
  runner's own variable accessors (`decompile/notes/instance-fields.md`), not from
  reading decompiled C and guessing which pointer is which. That distinction
  caught two wrong offsets that had already been written into the notes.
