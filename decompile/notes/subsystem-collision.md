# MonkeyStoryv400.exe — Collision Subsystem (port parity)

Static evidence only (exe not runnable: no Windows/Wine). Addresses are VAs; `.text` base `0x400000`.
Functions in `decompile/out/decompiled/<addr>_FUN_<addr>.c`. Globals `PTR_DAT_00xxxxxx` (pointer) /
`DAT_00xxxxxx` from `out/data.csv`. Delphi `Cxxx`=engine, `Txxx`=VCL (`data.csv`/`delphi_classes.json`).

Instance layout (offsets, int32/dword unless noted):
- `+0x08` sprite_index (`int32`); `+0x30` view/camera dword; `+0x44` **mask_index** (`int32`, -1 = own sprite).
- `+0x50` x pos / `+0x58` y pos (double).
- `+0xb8` bbox_left / `+0xbc` bbox_top / `+0xc0` bbox_right / `+0xc4` bbox_bottom (int32).
- `+0xcc` event-list ptr; `+0xc9` **solid flag** (byte); `+0x108` **alive flag** (byte, 0 = alive).

Room: `+0x78` = object→instance-list ptr (`obj*4` → slot*4); `+0x7c` = object→instance count (`obj*4`).

Globals: `PTR_DAT_0058fac4` = current room; `PTR_DAT_0058f550` = pair-array ptr;
`PTR_DAT_0058fc00` → `0x58180` = pair count; `DAT_0058d3d4`[] = sprite→mask-desc table (count `DAT_0058d3dc`).

## §1 — Collision phase `FUN_00539bb4` (0x539bb4, 616 B) — DRAW section

Runs in the **Draw section** of `FUN_00533c` (`e53c`): order `0x4ab34` (L68) → **`0x539bb4`** (L69) → `0x4a8b4(2)` (L70); the whole block gated by `*PTR_DAT_0058f604 == -1`.

```
local_18 = *(int*)PTR_DAT_0058fc00            // pair count (9bb4 L19)
for pair in 0..local_18-1:                     // pair index, ascending
  objA = *(int*)(*(int*)PTR_DAT_0058f550 + pair*8)       // +0
  objB = *(int*)(*(int*)PTR_DAT_0058f550 + 4 + pair*8)   // +4
  nA   = FUN_004aee54(room, objA)            // count of objA instances (aee54 = room+0x7c)
  for j in 0..nA-1:                          // instA slot ascending
    instA = FUN_004aee7c(room, objA, j)      // room+0x78[objA][j]
    if instA+0x108 == 0 (alive):
      nB = FUN_004aee54(room, objB)
      for k in 0..nB-1:                      // instB slot ascending
        if (objA != objB || j <= k):         // same-object dedup: only j<=k
          instB = FUN_004aee7c(room, objB, k)
          if FUN_004ad1a0(instA, instB, 1):  // precise test (param_3=1)
            if (instA+0xc9 || instB+0xc9):   // SOLID?
              FUN_004abf7c(instA); FUN_004ab390(instA)   // push-apart reset A
              FUN_004abf7c(instB); FUN_004ab390(instB)   // push-apart reset B
            FUN_004b20b0(instA, instB, 4)    // Collision event A←B  (def 4)
            FUN_004b20b0(instB, instA, 4)    // Collision event B←A  (both directions)
            if (instA+0xc9 || instB+0xc9):   // still solid after event?
              FUN_004ac2d4(instA); FUN_004ac2d4(instB)  // (resolve: bounce/push)
              FUN_004abf7c(instA); FUN_004abf7c(instB)
              if FUN_004ad1a0(instA, instB, 1):  // re-test
                …                              // persist motion (4a8b4/4a8f0)
```

Visit order: pair 0..N-1, then instA slot 0..n-1, then instB slot 0..m-1. Same-object pairs fire only once (`j<=k`). `0xc9` solid is a **re-test/resolve**, not a physics bounce — reset motion before, re-test after, re-reset. `b20b0(a,b,def=4)` → `b1ffc(a,b,a+0xcc,event=4,def)` → `b1e34(list,def=4,event,&owner)`; `def==4` triggers the **parent-object inheritance walk** in `b1e34` (own Collision event first, then ancestors). `b20b0` gated by `*PTR_DAT_0058f604 == -1` (collisions-enabled flag).

Event-type enum (from `FUN_0051c160` switch, `def` arg of `b1e34`/`b20b0`): 0 Create, 1 Destroy, 2 Alarm, 3 Step(+/Begin/End), 4 **Collision**, 5 Mouse, 6 Other, 7 Draw, 8 Trigger, 9/10/11 internal. `FUN_004a8b4` (the lifecycle runner) is called `(1),(0),(2)` = Begin/End/EndOfDraw timed in `e53c`; `def 11` is the internal "conditional/if-else action", not a GML event.

**Pair-list builder:** `FUN_00539878` (0x00539878), documented in `execution-model.md` §8: after `FUN_00539a98` builds the 12-entry event table, `FUN_00539878` populates the collision-pair list into `DAT_006d2fa8`. Per-object collision-pair defs live on `CClass` (Delphi class `TClass`, 104 B in `delphi_classes.json`); `FUN_00539bb4` (the phase) walks the built list object-grouped — object index A ascending, then object index B >= A, then instance slot within A, then within B — and dispatches the lower-object instance first. The earlier "NOT found" verdict here was wrong.

## §2 — Collision test `FUN_004ad1a0` (0x4ad1a0, 363 B)

Signature: `ad1a0(instA, instB, param_3)` — broad-phase bbox (int32 `0xb8/0xbc/0xc0/0xc4`), then precise mask if `param_3 != 0`.

Broad-phase (ad1a0 L31-36) — **inclusive on all four edges**, distinct, both alive:
```
B.left < A.right + 1   (== B.left <= A.right)
A.left < B.right + 1   (== A.left <= B.right)
B.top  < A.bottom+ 1   (== B.top  <= A.bottom)
A.top  < B.bottom + 1   (== A.top  <= A.bottom)
A != B
(instA+0x108==0) && (instB+0x108==0)   // both alive
```
- `param_3 == 0` → return 1 (bbox-only, no pixel test).
- `param_3 != 0` → precise path: mask desc via `a6458`; require valid; `a4d84(maskA,…)` → `FUN_0048a4f0` pixel test.

**All observed callers pass `param_3=1` (precise):** `0x4e46fc` (place_meeting/instance_place L26/L45), `0x4e48b4` (place_empty L22), `0x4e4948` (place_free L25), `0x539bb4` (phase). The `param_3==0` bbox-only branch is therefore **not exercised by the engine; dead as far as observed**. (`param_3==0` not found among callers.)

### Bbox source — `FUN_004aa958` (0x4aa958, 1143 B)
Recomputes `inst+0xb8/0xbc/0xc0/0xc4`:
- mask desc = `a6458(inst+0x44<0 ? inst+8 : <mask_index>)`.
- if no mask desc (0) → writes degenerate sentinel bbox `0xfffe7960` via `FUN_00419e08(0xfffe7960,…,0x7960)` (no collide).
- else if `inst+0x30 == _DAT_004aadd0` (no-view / default-view branch): bbox = sprite bbox offsets + position:
  - copy sprite `+0x14(←left)/+0x18(←top)/+0x1c(←right)/+0x20(←bottom)` offsets;
  - each edge = `FUN_00403498()` (ROUND, see §5) of (sprite_offset + position); right/bottom carry `+1`; then swap to enforce `left<=right` / `top<=bottom`.
- else (elided `004aa958.c:74-98`, under a view transform) — not recovered here.
- Callers of `aa958`: `0x4abf7c,0x4ab0f0,0x4ab370,0x4ac734,0x4ac834,0x4acaf8,0x4aceec,0x4be7f8,0x4befb4` (motion reset / camera / point-test path).

Sprite bbox offset fields read by `aa958`: `0x14` left, `0x18` top, `0x1c` right, `0x20` bottom (relative to sprite origin `+0xc/+0x10`). **Exact offset arithmetic is mangled by Ghidra** (the `bVar9=0` dead-code path and `+1`/swap temps); the `+1` and left≤right/top≤bottom swap are present but the precise `+offset` expression is not fully recovered here — re-derive from `0x4abf7c`/`0x4ab390` if byte-exact bbox offsets are required.

The bbox-getter GML vars (`bbox_left` etc.) are labels in registrant thunk `FUN_0055d184`; the bbox_left getter label `LAB_00523af0` and `mask_index` setter `FUN_00524bc8` write `0xb8`/`0x44` respectively (offsets confirmed by the field map above; the exact getter files were not re-read this pass).

## §3 — Masks (runtime representation)

Mask descriptor returned by `FUN_004a6458(sprite_index)`:
```
iVar1 = DAT_0058d3d4[sprite_index]   // when 0 <= sprite_index < DAT_0058d3dc
```
(`a6458` body `004a6458_FUN_004a6458.c:11`: `uVar1 = *(undefined4*)(DAT_0058d3d4 + param_1*4)`; bounds-checked in `0x4a636c`/`0x4a638c`.)

Layout of one mask descriptor (`mask`):
- `mask+4` = width  (cols), `mask+8` = height (rows) — ints.
- `mask+0xc` = `byte**` row-pointer array: pixel row `r` = `((char**)mask+0xc)[r]`, byte `c` = `row[c]`.
- `mask+0x10/0x14/0x18/0x1c` = sprite bbox offsets (left/top/right/bottom) — same as sprite `+0x14..`.
- `mask+0x20..0x34` = 6-dword per-instance subpixel-offset block read by `ac734` (cached on the **instance**, not the sprite) — feeds the 6 subpixel doubles of `a4f0`.
- `mask+0x24` = frame array `TMask*` (animated, indexed `image_index % frame_count`); `mask+0x28` = opaque-flag byte.

**`1 byte per pixel; `byte == 0` ⇒ empty/transparent (no solid); `byte != 0` ⇒ solid.** Confirmed in the pixel core:
- `FUN_0048a4f0` L56: `*(char *)((*(int*)(mask+0xc))[x] + y) != '\0'` → solid. (and the symmetric mask-B test L61.)
- `FUN_004ac734` (point core) L35: requires `mask != 0 && mask+4 != 0` (width>0) before testing.

The pixel core (`a4f0`, 1260 B) has **three branches** keyed on the 6 subpixel doubles vs sentinels `_DAT_0048a9dc`/`_DAT_0048a9e0`:
1. L40-72: all six == sentinel → integer-aligned, iterate overlap region; each pixel: both `maskA[row][col] && maskB[row][col]` nonzero ⇒ return 1.
2. L74-99: one axis fractional → same loop but coords via `FUN_004238e8` (FPU → int).
3. L101-131: both axes fractional → `FUN_00403454()`/`03444()` (FPU push) + `FUN_004238e8` (pop); return 1 iff both pixels nonzero.
All three keep the **zero=empty / nonzero=solid** rule.

The row array + frame array are the mask's own (built once per sprite, cached in `DAT_0058d3d4[]`); the instance-side `0x20..0x34` block is recomputed per step/camera.

### Mask build (from the sprite record)
`FUN_004a6000(mask_desc, CSprite)` (0x6000, 310 B) `FUN_004a6200`/`004a6200.c`:
- validates the sprite via `FUN_004812f0` (must equal `800` = the GM `0x320` version magic — `a6000` L15 `if iVar2==800`).
- writes `mask_desc+0xc`, `+0x10`, `+0x4` (width via `0x4812f0`) and allocates the `byte**` row array at `mask_desc+8` (`FUN_00406f20(mask+8, PTR_DAT_004a49c4, 1, width)`).
- per row: `TBitmap32` created (`0x48806c`) and the sprite frame drawn into it (`0x488708`).
- `mask_desc+0x28` = a byte (`0x4813b8`) = "no alpha / opaque" flag.
- if `+0x28 == 0` (opaque sprite) → one `TMask` built from the sprite's **alpha** via `FUN_0048a38c(mask, CSprite)` (`a6000` L39-41);
  else → one `TMask` per frame (`mask_desc+0x24` frame array), each built by `0x8a38c`.
- returns 1 (success). `FUN_004a6200` (0x6200, 302 B) iterates every sprite: `CSprite = 0x4a5d98(TSprite)`; `DAT_0058d3d4[i] = CSprite`; `0x6000(CSprite, sprite)`; grows the count `DAT_0058d3dc` (`0x4a6474` appends). **So masks are 1-byte/pixel alpha derived from the CSprite; 0 = transparent, nonzero = solid.**

### mask_index
`inst+0x44` = mask_index. `aa958` L24-29 and `ad1a0`/L41 & `ac734` L29-34:
- `mask_index < 0` (-1) → use own sprite: `a6458(inst+0x08)` (sprite_index).
- `mask_index >= 0` → use that sprite's mask: `a6458(mask_index)` (Ghidra prints `a6458()` with a dropped arg in `aa958 L28`/`ac734 L33`/`ad1a0` — the argument is the mask_index).
Setter `FUN_00524bc8` writes `inst+0x44`; getter reads it. (Same `+0x44` used by `aa958`/`ad1a0`/`ac734`.)

## §4 — Builtins (registered via `FUN_0052939c` at registrant `0x55d184`)

`out/builtins.csv` header `name,registrant,handler,argc,argc_raw,flag,name_source`; all collision builtins have `registrant=0x55d184` except the point_* pair (registrant `0x551ee0`).

Two shared cores, both reaching `ad1a0`-style bbox+precise:

**Core A — pairwise `FUN_004ad1a0` (precise, param_3=1):**
| builtin | handler | args | core path |
|---|---|---|---|
| place_meeting | `FUN_0055af4c` | 3 | `e49f0`→`e46fc`→`ad1a0` |
| instance_place | `FUN_0055c77c` | 3 | `e46fc`→`ad1a0` (returns inst) |
| place_empty | `FUN_0055aed4` | 2 | `e48b4`→`ad1a0` |
| place_free | `FUN_0055af10` | 2 | `e4948`→`ad1a0` (gated on `0xc9` solid) |
| (phase) | `FUN_00539bb4` | — | `9bb4`→`ad1a0` |

- `place_meeting` (3 args) = the hot one: `0x55af4c` is a 3-arg registrant. `e49f0` (0x49f0, 29 B) = `e46fc() != 0`. `e46fc` (0x46fc, 437 B) calls `0x4abf7c(self,…)` (motion push) then loops candidates (`param_2==-3` all; `param_2<100000` object; else `0xc123c`? object-by-ID), testing alive (0x108) then `ad1a0(cand, self, 1)`.
- `place_free` (`e4948`, 168 B): same loop but test guarded by `inst+0xc9` (solid) — free iff no solid instance overlaps (precise).
- `place_empty` (`e48b4`, 145 B): same loop, **no solid gate** — empty iff no instance (any) overlaps (precise). (`empty` vs `free` difference is the 0xc9 gate.)

**Core B — point/area `FUN_004ac734` (0x4ac734, 254 B): `ac734(inst, rel_flag, obj, x, y)`**
- bbox (inclusive, same `+1` idiom): `x <= inst.right && inst.left <= x && y <= inst.bottom && inst.top <= y` (ac734 L21-24) and `alive(0x108==0)`.
- `rel_flag == 0` → return 1 (bbox hit only). `rel_flag != 0` → precise: `a6458` mask, then `FUN_004a4e6c(mask, pixel, inst+0xb8, …6 subpixel doubles…)` (the point analogue of `a4f0`; reads the `inst+0x20..0x34` cache).
| builtin | handler | args | via |
|---|---|---|---|
| position_meeting | `FUN_0055c974` | 3 | `e5594`→`e41c4`→`ac734` |
| position_empty | `&LAB_0055c938` | 2 | (negate of the above) |
| collision_point | `FUN_0055c044` | 5 | `e3898`→`ac734` |
| instance_position | `&LAB_0055c6a4` | 3 | (→ `ac734`) |

**move / collision-area built-ins** are labels inside registrant thunk `FUN_0055d184` (1759 B) and reach **Core B (`ac734`)** through the helpers that (per `out/calls.csv`) are `ac734` callers:
`FUN_004e543c` (0x543c, 82 B), `FUN_004e5490` (0x5490, 191 B), `FUN_00538e08` (229 B), `FUN_0053a1b4` (201 B; also calls `b20b0` — fires events), `FUN_0053a280` (444 B; calls `ac734`/`aee54`/`aee7c`/`b20b0`).
| builtin | handler (label in 55d184) | args | core |
|---|---|---|---|
| move_contact | `&LAB_0055b108` | 1 | ac734 (via a move helper) |
| move_contact_solid | `&LAB_0055b160` | 2 | ac734 |
| move_contact_all | `&LAB_0055b184` | 2 | ac734 |
| move_outside_solid | `&LAB_0055b1a8` | 2 | ac734 |
| move_outside_all | `&LAB_0055b1cc` | 2 | ac734 |
| move_bounce | `&LAB_0055b0b8` | 1 | ac734 (shared with move_bounce_solid) |
| move_bounce_all | `&LAB_0055b0e0` | 1 | ac734 |
| collision_rectangle | `&LAB_0055c0b8` | 7 | ac734 (via `e543c`? — precise area) |
| collision_circle | `&LAB_0055c1c8` | 6 | ac734 |
| collision_ellipse | `&LAB_0055c140` | 7 | ac734 |
| collision_line | `&LAB_0055c268` | 7 | ac734 (via `e5490`? — precise area) |
| action_move_contact | `FUN_0054b2e8` | 3 | (GML action wrapper) |

The exact label→helper wiring (e.g. `55b108→538e08` vs `→53a280`) lives inside `FUN_0055d184` and was not byte-traced this pass; the helpers above are confirmed `ac734` callers in `out/calls.csv`. `collision_rectangle/ellipse/line` do **not** take a precise flag — they always test precise (`ac734` with rel_flag≠0).

**Separate (not collision):** `point_direction` (`FUN_00551cc8`, registrant `0x551ee0`), `point_distance` (`&LAB_00551c84`, registrant `0x551ee0`) — pure trig, different registrant, do **not** touch the collision cores. `distance_to_point`/`distance_to_object` similarly non-collision.

**Shared terminal:** every collision builtin bottoms out at `FUN_004ad1a0` (pairwise) or `FUN_004ac734` (point/area); both share the mask fetch (`a6458`), bbox fields (`0xb8..0xc4`), alive (`0x108`), the `TMask` layout (§3), `FUN_0048a38c` (mask build) and `FUN_00403498`/`004238e8` (rounding).

## §5 — Rounding / coordinate convention (boundaries, non-integer x,y)

Two distinct rounding sites (the boundary off-by-one source):

1. **Bbox → int (broad-phase).** `FUN_004aa958` computes `inst+0xb8/0xbc/0xc0/0xc4` via `FUN_00403498`:
   - `FUN_00403498` body `00403498_FUN_00403498.c:10`: `local_8 = (undefined4)(longlong)ROUND(in_ST0)` — x87 `ROUND` of the 80-bit `float10` ST0 → int32. Delphi `ROUND` = **round-to-nearest, ties-to-even** (banker's rounding). Applied to `sprite_offset + position`. right/bottom get `+1` (aa958 L54/L65) + a left≤right/top≤bottom swap (L57-61/L68-72).
   - ⇒ bbox edges are `ROUND(sprite_offset + position)`; a non-integer position (e.g. 10.5) rounds to 10 (even), 10.6→11, 10.4→10.

2. **Precise mask → pixel (subpixel).** The pixel core (`a4f0`, `ac734`) uses the **full double** position; subpixel→pixel is via `FUN_004238e8` (50 B): `iVar1 = FUN_004034a4()` (FPU int pop) then `if (reconstructed_double < _DAT_0042391c) iVar1 -= 1` — a floor-with-epsilon, **different** from the bbox's ROUND. So the precise pixel test is accurate to the subpixel position; only the broad-phase bbox is rounded. The 6 subpixel doubles (`param_4/5/13/14/15/6`) are compared to sentinels `_DAT_0048a9dc`/`_DAT_0048a9e0` to pick the integer/fast vs fractional paths in `a4f0`.

**Boundary rule:** the overlap test (`ad1a0` L31-34, `ac734` L21-24) is **inclusive on all edges** — two bboxes/segments that share an edge or a pixel touch are considered overlapping (`A.left <= B.right` etc., realised as `A.left < B.right+1`). Combined with bbox `= ROUND(offset+pos)` (incl. `+1` on right/bottom, swapped), touching instances overlap. This is the convention the Rust port must reproduce (not a strict `<`); the `+1`-idiom and the ROUND-vs-floor split are the places a naive `<` / `floor` port silently diverges.

### Open (not fully recovered)
- Pair-list **writer** — not in the decompiled `.text` (only `9bb4` reads `PTR_DAT_0058f550`/`0x58fc00`); populated by the room loader from `CClass` pair defs. (§1.)
- `aa954` `else` branch (under a view transform) `004aa958_FUN_004aa958.c:74-98`. (§2/§5.)
- Sprite bbox offset field mapping (`0x14/0x18/0x1c/0x20`) exact semantics — mangled in `aa958`; re-derive from `0x4abf7c` if needed. (§2/§5.)
- `FUN_0048a38c` (which `TMask`/alpha slice is the solid source) — called as `0x8a38c(mask, CSprite)` in `a6000`; not opened this pass. (§3.)
- Exact label→helper wiring inside `FUN_0055d184`. (§4.)

### Evidence index (file:line)
- Phase: `00539bb4_FUN_00539bb4.c:19,23,24,30,35,37,39,45,46` (+ L47-55 solid re-resolve).
- Test: `004ad1a0_FUN_004ad1a0.c:31-48` (broad incl.; `0x108` L35; mask `a6458`/`a4d84`→`a4f0`; `0xc9` read in phase 9bb4, not in ad1a0).
- Bbox: `004aa958_FUN_004aa958.c:24-42,51-72`. Round: `00403498_FUN_00403498.c:10`.
- Mask fetch: `004a6458_FUN_004a6458.c:11`; bounds `004636c/004638c`. Pixel core: `0048a4f0_FUN_0048a4f0.c:27-134`; point core `004ac734_FUN_004ac734.c:21-51`.
- Mask build: `004a6000_FUN_004a6000.c` (a6000) + `004a6200_FUN_004a6200.c` (a6200, table init); sprite field accessor `004812f0_FUN_004812f0.c`; grower `004a6474`.
- Builtin cores/dispatch: `004e46fc_FUN_004e46fc.c` (place_meeting/instance_place core), `004e49f0_FUN_004e49f0.c` (place_meeting wrapper), `004e48b4_FUN_004e48b4.c` (place_empty), `004e4948_FUN_004e4948.c` (place_free), `004e5594_FUN_004e5594.c` (position_meeting→e41c4), `004e3898_FUN_004e3898.c` (collision_point→ac734), `0055d184_FUN_0055d184.c` (dispatch + labels L7-72).
- Cores that call `ac734`: `out/calls.csv` rows `0xe543c/0xe5490/0x538e08/0x53a1b4/0x53a280/0xe3898/0xe41c4 → 0xeac734`; `ac734` callers `0xe543c,0xe5490,0x538e08,0x53a1b4,0x53a280,0xe41c4,0xe3898` (and `539bb4`? no — 9bb4→ad1a0; the phase uses ad1a0 not ac734). ac734 itself reads `inst+0x20..0x34` (`004ac734_FUN_004ac734.c:38-43`).
- Event fire: `004b20b0_FUN_004b20b0.c:4-8` (`b20b0`, `def=4`→`b1ffc`→`b1e34` inheritance); phase `e53c` draw ordering from `out/entry.txt` / `004e53c`.
- Rounding sentinels: `_DAT_0048a9dc`/`_DAT_0048a9e0` (`0048a4f0_FUN_0048a4f0.c:42-43`); subpixel floor `_DAT_0042391c` (`004238e8_FUN_004238e8.c:11`); no-view `_DAT_004aadd0` (`004aa958_FUN_004aa958.c:42`).