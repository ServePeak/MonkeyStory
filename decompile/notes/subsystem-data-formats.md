# MonkeyStory v4.0 Data Format Evidence

Source: `MonkeyStoryv400.exe` (PE32, Delphi 7). All addresses relative to image base `0x400000`. Game data = trailing blob (49,961,508 bytes) at file offset `0x0002E27A`; first 1,970,176 bytes = the loader PE. Evidence parsed via `tools/unshuffle_inventory.py` (`decode` = deflate each record, `read_sections` = split sections). Versions are u32.

## Container / section layout

`GMLoader` = `FUN_00544fa0` (calls every section loader). Each section = `version(800) u32` + `count u32` + `count` records. Each record = `[len32][zlib-decompressed payload]`. Payload = `present u32(0/1)` + `name_len u32` + `name bytes` + `record_version u32` + typed fields. Empty slots: present=0 (or zero data). Verified all sections consume to EOF (no trailing bytes).

| idx | section     | count | record_version | loader (FUN_)      | status                         |
|-----|-------------|-------|----------------|--------------------|--------------------------------|
| 0   | sounds      | 50    | 0x320 (800)    | 00486d5c           | EOF ✓ 46 real, 0 err           |
| 1   | sprites     | 984   | 0x320 (800)    | 004a6000           | EOF ✓ 907 real, 0 err          |
| 2   | backgrounds | 173   | 0x2c6 (710)    | 004a79c8 → 004a7ad0| EOF ✓ 154 real, 0 err          |
| 3   | fonts       | 4     | 0x320 (800)    | 004a8da0           | 3 real — **UNRESOLVED** (§Fonts)|
| 4   | scripts     | 16    | 0x320 (800)    | 004a8230? (GML)    | EOF ✓ 14 real, 0 err           |
| 6   | paths       | ?     | —              | —                  | section empty/empty slots      |
| 7   | objects     | 957   | 0x1ae (430)    | 004ae4ec           | EOF ✓ 878 real, 0 err          |
| 8   | rooms       | 86    | 0x21d (541)    | 004adf44           | EOF ✓ 78 real, 0 err           |

`records.rs` field offsets (e.g. `sprite +0xc`), and section indices: `[0] sounds, [1] sprites, [2] backgrounds, [3] fonts, [4] scripts, [5] fonts? [7] objects, [8] rooms`. Section `[5]/`[6]` (paths/timelines) — confirm exact mapping.

## Primitive readers (FUN_)

- `FUN_004812f0` — read u32 (length-prefixed count, used for sizes).
- `FUN_0048132c(stream, &out)` — read `len u32 + len bytes` → string `out` (`+`0x0 str in records.rs).
- `FUN_004813b8(stream)` — read u32, truthy = bool (`+bool`).
- `FUN_004814c0(stream, _hi)` — read `len u32 + len bytes` → raw blob (+0x10 blob in records.rs). The `_hi` arg = high 32 bits of a 64-bit length product; unused when product < 2^32.
- `FUN_00481304(stream)` — read 8-byte IEEE-754 double (`+0x20 double`). Ghidra names it `in_ST0` (x87 reg); actual width = 8 bytes, **not** 80-bit extended. (Confirmed: sound d1/d2 are 8-byte floats.)

## Bitmap (FUN_00488708) — shared by sprites + backgrounds

```
version u32 (0x320 = 800)
width  u32
height u32
if width*height > 0:
    length u32 (= width*height*4, RGBA)
    pixels  [length bytes]            # FUN_004814c0 len-prefixed blob
# if width*height == 0: NO length/pixels (empty bitmap, e.g. background148, 37 bytes)
```
**Bug fix:** `width*height=0` case has no length prefix. background148 = header(25) + ver(800)+w(0)+h(0) = 37 bytes, no pixel blob. Sprite Monkeyattack sub-image @48 = `c0390000` (0x39c0=14784=56·66·4) is the confirmed length prefix.

## Transparency mask (FUN_0048a38c)

```
version u32 (800)
cols      u32
rows      u32
+4 more u32  (16 bytes total after cols/rows: +0x10,+0x18,+0x1c,+0x14)
mask_data [cols*rows u32, NOT bools]
```
**Bug fix:** mask is `cols*rows` **u32** values (4 bytes each), not 1-byte bools. 16 bytes = 4 u32s + cols·rows·4. Sprite mask count: if transparent_flag==0 → 1 mask, else subimage_count masks (FUN_004a6000 line 37-43).

## Background record (0x2c6) — CBackground, FUN_004a7ad0 / FUN_004a79c8

```
present u32 + name str + record_version(0x2c6)
bitmap via FUN_00488708 (ver 800 + w + h + [len + rgba])
```
CBackground parser (FUN_004a79c8) calls FUN_00488708 at version-guarded 0x2c6 (line 12). 154 real backgrounds (background5 = 640×480, etc.).

## Sprite record (0x320) — CSprite, 907 real (FUN_004a6000)

```
present + name + version(800)
origin_x u32 (+0xc)
origin_y u32 (+0x10)
subimage_count u32 (+0x4)
subimage_count × bitmap(FUN_00488708)   (+0x8[] array)
transparent_flag u32 (+0x28 holds the bool; FUN_004813b8 reads 4 bytes)
if subimage_count > 0: mask(FUN_0048a38c) × (1 if transparent_flag==0 else subimage_count)
  mask: version 800, w u32, h u32, +0x10 u32, +0x18 u32, +0x1c u32, +0x14 u32,
        then w*h pixels, each read as a 4-byte dword through FUN_004813b8
        (a bool), so the file carries 4 bytes per mask pixel
```
Example: sprite[0] "Monkeyattack" = origin 0,0, 15 sub-images, transparent_flag=1 → 15 masks (count masks, not 1).

## Sound record (0x320) — CSound, FUN_00486d5c

FILE ORDER (verified by decoding two records against their bytes):
```
present + name + version(800)
field_0x4   u32        (=0 in Luckybanans and in both verified records)
field_0x8   str        (extension, ".wav"/".mp3")
field_0xc   str        (filename, e.g. "Game-Jump.wav")
raw_flag    u32        (4 bytes; 1 = the sample is embedded)
if raw_flag: blob(FUN_004814c0: len+bytes)   (+0x10)
field_0x18  u32
field_0x20  double     (8 bytes)
field_0x28  double     (8 bytes)
field_0x14  u32        (read as a bool; 1 in both verified records)
```
Verified: `Jump` = 0x320, 0, ".wav", "Game-Jump.wav", 1, 5818 bytes starting `RIFF`,
then 0, 0.9599…, 0.0, 1. `HenesysBGM` = 0x320, 0, ".mp3", "Bgm01-CavaBien.mp3", 1,
1284306 bytes starting `ID3`, then 0, 0.0, 1.0, 1. The two doubles are the class
fields +0x20/+0x28; their meaning is not yet settled, so the reader keeps them raw.
Example: sound[0] "Luckybanans": field4=0, str=".wav", str="Weapon-tGlove-Attack2.wav", raw_flag=1 (embedded sample). 46 real sounds; field semantics +0x8/+0xc (extension vs filename) need confirmation.

### Open: eleven BGM samples are not the container they claim

Eleven of the twelve `.mp3` sounds (`FlorinaBGM`, `LuonBGM`, `ShipBGM`,
`LeafreBGM`, `ZomblordsBGM`, `FangbladeBGM`, `DeepLeafBGM`, `RellikBGM`,
`YuriBGM`, `TreesBGM`, `CityBGM`) do not begin with `ID3` or an MPEG frame. They
share one identical 16-byte prefix (`02 83 eb 36 e4 4f 52 ce 11 9f 53 00 20 af
0b a7`), a 14-byte window that repeats from offset 2, and tails of repeated
`00 20` — the shape of raw 16-bit PCM at a fixed level, not compressed audio.
`HenesysBGM` is a well-formed ID3 MP3 and 34 other samples match their declared
container. The loader hands these bytes to MCI verbatim, so either MCI fails on
them (the game shipped without that music) or something outside the extracted
code transforms them before the temp file is written. Unresolved; the reader
keeps the bytes verbatim either way, and `gmsnd` must settle it before claiming
music parity.

## Script record (0x320) — CScript

```
present + name + version(800) + GML_code str (+code)
```
14 real scripts (GML runs verbatim). Example: script[0] "healthbar" (FUN_0041e238 reads GML).

## Object record (0x1ae) — CObject, 878 real (FUN_004ae4ec)

```
present + name + version(0x1ae=430)
+0x04 u32 + +0x08 bool + +0x0c bool + +0x10 u32 + +0x14 bool + +0x18 u32 + +0x1c u32
event_group_count u32   # N  (= CEvent array length minus 1; loop N+1 groups)
repeat (event_group_count+1):
    event_type s32       # key into CEvent list; -1 = terminator
    if event_type == -1: break
    assert version 0x190 (1000)
    action_count u32
    action_count × action:
        assert version 0x1b8 (440)
        reserved_0x04 u32
        reserved_0x08 u32
        reserved_0x0c u32
        bool_0x10 bool_0x14 bool_0x18
        unused_0x1c u32
        fn_name str (+fn_name)
        fn_code str (+fn_code)   # empty in all 20,627 actions: the game's GML is in the 14 scripts
        unused_0x24 u32
        int_param_count u32
        int_param_count × u32 (+int_params)
        unused_0x48 u32 + bool
        str_param_count u32
        str_param_count × str (+str_params)
        unused_0x150 bool
```

## Room record (0x21d) — CRoom, 78 real (FUN_004adf44)

**Room field map (byte-verified on room[0] "Monkey Cage", 17640 bytes → EOF):**
```
present + name + version(0x21d=541)
caption str           # "Monkey Cage: Nub Hunting Ground"
width  u32   (1300)
height u32   (550)
speed  u32   (30)
?? u32       (1)       # =1 always? maybe width*height flag
draw_color_color u32  (0xC0C0C0 silver)   # +0x14 area
bg_color u32  (0)
flag u32  (58)         # ??
code str               # room create GML
background_count u32 (8)
+ 8 × 40 bytes   # background layer: enabled, foreground, index, x, y, tile_h,
                 # tile_v, hspeed, vspeed, stretch (10 dwords)
views_enabled u32
view_count u32 (8)
+ view_count × 56 bytes  # view: visible + 13 dwords, in room_set_view's order
instance_count u32
+ instance_count × (4 u32 + code str)   # CInstance: x,y,obj,unk + name?
tile_count u32
+ tile_count × 36 bytes
```
**Bugs fixed:** the 40-byte block is the **background layer list**, not the
views (a mislabel that survived because both blocks are counts and EOF matches
either way); views are the 56-byte block after `views_enabled`; room header has
`caption` AFTER `width/height/speed`, and a `code str` + extra u32 between speed
and views; instances = 4u32+str (20 bytes, not 24); tiles = 36 bytes (9 u32).
All 78 rooms reach EOF at 0 leftover.

**View fields, confirmed:** `room_set_view` at `0x0057045c` writes the same
order the loader reads: visible, xview, yview, wview, hview, xport, yport,
wport, hport, hborder, vborder, hspeed, vspeed, object. Monkey Cage's view 0 is
640x550 at the origin, 200-pixel borders, hspeed/vspeed -1 (instant) and object
0 - the scrolling camera following object 0 (`Monkey`). Seven rooms leave
`views_enabled` false and show the whole room at 640x480.

**Background layers, confirmed:** eight entries; Monkey Cage turns on four -
background 21 tiled both ways (sky), 22 tiled horizontally, 23 at (70,250), 25
tiled horizontally - and leaves the rest disabled with index -1.

**Unresolved room fields:** the exact meaning of the `u32(1)` @70, the `0xC0C0C0`/`0`/`58` trio (draw flag + bg color + ?), and the precise view layout (40 bytes: bool+bool+7u32?); tile = 36 bytes (9 u32) confirmed by EOF. Needs runtime/struct-size confirmation vs CView(68)/CTile.

## Font records (0x320) — CFont, 3 real

Recovered from the record bytes; the earlier "unresolved" claim in this note was
wrong (it assumed the CFont deserializer's 0x1b8 guard applied to the stream, but
0x1b8 is the *action* record version). File order:

```
present + name + version(800)
face str                    ("Arial")
size u32, bold u32, italic u32
first_char u32 (32), last_char u32 (127)
6 × 256 × u32               glyph tables (6144 bytes)
width u32, height u32, length u32, length bytes    atlas, one byte per pixel,
                                                    NO version dword
```

font0: 33 + 6144 + 12 + 19456 = 25645 = the payload exactly. Atlas shapes:
font0 256×76, leveldrawer 256×115, Discriptionfont 128×102.

## Key constants (FUN_00482a08 table)

- Section version: `800` (0x320)
- Record versions: sprite/sound/script/font/background-section = `800`; background = `0x2c6` (710); object = `0x1ae` (430); room = `0x21d` (541)
- Event version: `0x190` (1000); Action version: `0x1b8` (440)

## GML / script execution

GML scripts run verbatim (no VM port needed — execute GML AST or string in a GML engine). Script + action code (`fn_code`) strings are the GML source. `FUN_00482a08` = bytecode compiler entry; `GMLoader` (FUN_00544fa0) loads resources and the embedded GML.

## Action items for the port

1. Use the **corrected** Bitmap/Mask formats (length-prefixed pixels when w·h>0; mask = 4u32 + cols·rows·u32). This fixes every sprite/background decode misalignment.
2. Room view=40B, instance=4u32+str(20B), tile=36B (NOT 36/24/40). All 78 rooms reach EOF at 0 leftover.
3. Fonts: defer — section-loader + FUN_004a8da0/0x1b8 mismatch unresolved; assign dedicated investigation.
4. Sound +0x8/+0xc two strings: confirm which is extension vs filename (currently ".wav" + full filename).

### Verdict on the eleven ambiguous BGM samples

The Roman-numeral question was whether something outside the extracted code
transforms these tracks before the temp file is written. The measurements now say
no:

* **No container.** None of the eleven starts with `ID3`, an MPEG frame sync,
  `RIFF`, `OggS` or `fLaC`.
* **A 14-byte period.** Byte `i` equals byte `i-14` (the first 32 bytes are two
  14-byte repetitions with two new leading bytes), which no lossy codec produces.
* **Full-range, high-entropy values.** Read as 16-bit samples they span the whole
  range, only 1.1% sit within +/-64, and both byte lanes carry 248+ distinct
  values in the first 2000 bytes: that is neither PCM silence nor a repeating
  tone.
* **The runner writes them verbatim.** Music is handed to MCI as a file with no
  transform anywhere on the path, so what MCI is given is these bytes.

So these eleven resources are not playable music in the original either: the
runner writes the bytes out and asks MCI to open them, and MCI cannot. `HenesysBGM`,
`SleepywoodBGM` and `DeepdungeonBGM` are genuine MP3s and do play. The port must
reproduce the *behaviour* — no music for these eleven — not invent audio for them.
