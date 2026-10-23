# The game-data stream: container, contents, and what the game actually uses

Derived from the runner's own code, not from the previous port. Reproduce with
`tools/unshuffle_inventory.py /path/to/MonkeyStoryv400.exe`.

## Container

`MonkeyStoryv400.exe` is 51,931,684 bytes. The PE image ends at 0x1E1000 and the
game data is everything after it.

* The gamedata header sits at **0x1E8480**: `u32 magic 0x0012D591`, `u32 0x320`
  (GM 8.1's format version), `u32 0`, `u32 0x320`. The two dwords the runner
  tests for are visible in its own code as `cmp eax, 0x12d591` and
  `cmp eax, 0x320` (FUN_004a7414 at 0x004a7414, and FUN_00545620).
* Between the header and the assets sit a few plain records — a filler blob, the
  extension list, the bundled extension — as `u32 length` plus a payload that is
  either a zlib stream or raw bytes. One of them is the ASCII string
  `D3DX8.dll`; the next is that DLL, 495,616 bytes decoded.
* The assets themselves are **shuffled**, and the runner undoes it in
  **FUN_00481884 (0x00481884)**:
  `skip_a = read_dword(); skip_b = read_dword(); skip skip_a dwords; key = read
  256 bytes; skip skip_b dwords; inv[key[i]] = i; length = read_dword(); payload
  = read length bytes;` then two backward passes,
  `payload[i] = inv[payload[i]] - payload[i-1] - i` (mod 256) and
  `j = max(0, i - key[i & 0xFF]); swap(payload[i], payload[j])`.
  For this build: preamble at 0x22C32B, key at 0x22CB2F (a true permutation of
  0..255), payload 0x22CE6F to EOF, 49,650,613 bytes.
* The decoded stream reads: `u32 filler_dwords` (2,820 here) and that many
  dwords of filler; 24 bytes (a zero, a dword, and 16 bytes that read like a
  serial); two empty sections; a constants section (6 name/value pairs:
  `vertical_indent`=48, `horizontal_indent`=10, `map_view`=0, `back_alpha`=0.5,
  `back_color`=c_dkgray, `map_size`=16); then the resource sections.

## Contents

A section is `u32 version (0x320)`, `u32 count`, then `count` records, each
`u32 length` plus a zlib stream. A record opens with a dword, then a
length-prefixed name. **A record whose name is empty is exactly 4 bytes long: an
empty index slot, not a resource.** That is what the sparse counts below mean.

| Section | Slots | Real | Bytes decoded | What it is | Evidence |
| --- | --- | --- | --- | --- | --- |
| 0 | 50 | 46 | 36.9 M | sounds | `Luckybanans`, `Lupdie`, `Attack`, `Pickup`, `Jump`, `HitBanana` |
| 1 | 984 | 907 | 214.7 M | sprites | `Monkeyattack`, `Banana`, `Monkey Die`, `SavageBlow`, `MonkeyWalkL` |
| 2 | 173 | 154 | 32.8 M | backgrounds | `background5`, `background7`, `background11` |
| 3 | 1 | 0 | 4 B | paths | empty index slot, in the loader's position for paths |
| 4 | 16 | 14 | 13.7 K | scripts | `healthbar`, `mpbar`, `expbar`, `Debug`, `UndeadHP` |
| 5 | 4 | 3 | 80.6 K | fonts | `font0`, `leveldrawer`, `Discriptionfont` |
| 6 | 2 | 0 | 8 B | timelines | empty index slots |
| 7 | 957 | 878 | 3.4 M | objects | `Monkey`, `Banana`, `Wall`, `SCOREKEEP`, `Monkeydead` |
| 8 | 86 | 78 | 1.1 M | rooms | `Monkey Cage`, `Monkey Story`, `Monkey Cage 3`, `MonkeyCageCity`, `MonkeyRoad` |

2,273 records in total, 2,080 of them real resources.

## Section order, confirmed by the loader

The labels above were assigned by content. They are also what the loader itself
says: `FUN_00544fa0` announces each section as it loads it, and the strings are
`"Loading sounds"`, `"Loading sprites"`, `"Loading backgrounds"`, `"Loading
paths"`, `"Loading scripts"`, `"Loading fonts"`, `"Loading time lines"`,
`"Loading objects"`, `"Loading rooms"` (then `"Loading included files"`,
`"Loading help"`, `"Loading library init code"`, `"Loading room order"`, all of
which are empty in this build). That is the same order and the same assignment as
the table, so the inventory's labels are not an inference any more.

## Room record fields that could be anchored

Parsing a room record from the front needs its exact field map, which the notes
are still being written for. One anchor does work: the `Monkey Cage` record reads
directly as `1300 x 550, speed 30, persistent 1, colour 0xC0C0C0, draw colour 0,
creation code length 58` followed by the code itself, which matches the previous
port's extracted values for that room (1300 x 550, colour 12632256, the same
creation code) and is therefore trustworthy as a layout sample: after the caption
come width, height, speed, persistent, background colour, draw colour, then the
length-prefixed creation code.

Twenty of the seventy-eight rooms anchor the same way on the default colour
(12632256), and every one of them stores a room speed of **30**. That is the
game's frame rate, and it agrees with the runner's mechanism, which computes
1,000,000 / room_speed microseconds per frame.

## What this says about the game's reach

* **No paths and no timelines.** Their sections hold only empty slots, so the
  d3d/path/timeline families of the runner's builtins are implemented for
  completeness but cannot be reached by this game's own content. The ledger
  should record that rather than claim coverage by testing.
* **No data files and no triggers** either: the trigger section is the empty
  0x2BC-tagged one, and no data-file records appear.
* **One extension: D3DX8.dll, bundled.** The runner loads it dynamically (the
  resolver table at 0x0049A254 names `\D3DX8.dll` followed by `D3DXMatrix*`
  entry points, and FUN_00432FFC calls GetProcAddress 47 times), so the
  `d3d_*` builtins rest on D3DX8's matrix conventions.
* **The previous port's asset counts were right.** Its 78 rooms, 46 sounds, 957
  object slots and 984 sprite slots all match what is here, and its code volume
  measures the same as mine (160,336 bytes of code-shaped text against 151,038
  from the loader's own view, the difference being my stricter splitting of
  runs, not missing code). The one thing worth noting is that it counted *slots*
  in some places and *resources* in others (it reported 16 scripts and 3 fonts,
  where the stream holds 16 slots with 14 real scripts, and 4 slots with 3 real
  fonts) — a bookkeeping difference, not a lost room. There is no evidence here
  that the old extraction dropped content, so the old port's drift was in the
  engine, which is what the port replaces.

## Index semantics: every section is sparse, and every reference names a slot

The counts above are **slots**, not resources, and the empty slots are not
trailing: sprites have gaps from slot 10 on, objects from slot 2, backgrounds
from slot 0, rooms from slot 2. Every index the game's own data carries - an
object's sprite, a room tile's background, a room instance's object, the
argument of `sound_play`/`room_goto` - names a **slot** in its section.

Reading a section densely (`filter_map` over the records) therefore shifts every
index after the first gap, silently: the first 34 objects keep their identity and
everything after them draws, sounds and moves as some other object. The port did
this until the room's background layers stopped resolving, which is what made it
visible.

`mkboot` keeps the slots: `Vec<Option<T>>` per section, an object slot gap becomes
an `ObjectDef` with no events, and sprite/background textures are keyed by slot.
A resource name (`HenesysBGM`, `objMonkey`) resolves to its slot through the
same table, which is what the runner's compiler does with a bare identifier.
