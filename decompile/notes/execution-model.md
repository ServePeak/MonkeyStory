# Execution model: MonkeyStoryv400.exe (PE32, image base 0x400000)

Static-only evidence. The original Windows exe was not run here (no Windows; Wine not yet
installed), so every claim below is read from `out/decompiled/*.c` / `out/*.csv`.
Addresses are Ghidra VAs (RVAs with the 0x400000 base applied), matching the
`FUN_00xxxxxx`/`LAB_00xxxxxx` / `PTR_DAT_00xxxxxx` symbols in `out/decompiled/`.

All engine classes are the `CInstance`-families listed in the RTTI set
(`CInstance` 368B, `CRoom` 148B, `CSound` 56B, `CFont` 6188B, `C3D_Model` 12B, `CCode` 96B,
`CAction` 340B, `CDS_List` etc. — `out/delphi_classes.json`). Their methods are static, so
engine code appears as unnamed `FUN_xxxx`; only Delphi/VCL (`T`-prefixed) symbols are named.

## 0. Engine state (globals the runner threads by hand)

| Symbol | Role | Evidence |
| --- | --- | --- |
| `PTR_DAT_0058fac4` | current room (`CRoom *`) | `e53c L29/77/81` reads `room+0x68`; `b184 L20/24`, `a8b4 L55/69` |
| `PTR_DAT_0058f604` | room state; `== -1` = "in step/draw, no warp pending" | guard in `b20b0 L7`, `b1f34 L14`, `b1c0c L23/37`, `e53c L44-70` |
| `PTR_DAT_0058f708` | event-table struct; `struct+8` alarm-counts, `+0xc` lifecycle, `+0x1c` draw, `+0x2c` conditional | `a7dc L10/21`, `a8b4 L42/84`, `ab34 L22/62` |
| `PTR_DAT_0058f744` | parallel "event id list" struct; `+8/+0xc/+0x1c` | `a7dc L11/18`, `a8b4 L42/89`, `ab34 L22/62` |
| `PTR_DAT_0058f85c` | current action-list / `def` context (save/restore) | `b1f34 L22`, `b1ffc` sets it |
| `PTR_DAT_0058f588` | current `CAction *` / expr-result context | `b1f34 L25`, `b1ffc` sets it |
| `PTR_DAT_0058fb50` | current action index (the `idx` arg to `b1d8c`) | `b1c0c L24` |
| `PTR_DAT_0058fb98` | frame/step rate slot (set to `100000` by `b1f34 L23`) | `b1f34 L23` |
| `PTR_DAT_0058f9fc` | main-loop "running" flag (toggled by `eb88`) | `eb88 L7/11` |
| `PTR_DAT_0058fbf0` | stop flag (cleared by `eb88 L12`) | `eb88 L12` |
| `PTR_DAT_0058f6fc` | deferred-instance-create flag (set when `instance_create` queues) | `e53c L26`, `8f10 L98` |
| `PTR_DAT_0058f984` | draw-surface present flag (enables `bf830` overlay draw) | `e53c L73` |
| `PTR_DAT_0058f468` | step/frame counter (incremented per draw pass) | `e53c L97` |
| `PTR_DAT_0058fc00` | collision pair list (`CCollisionPair[]`) | `9bb4` |
| `PTR_DAT_0058f944` | `TApplication *` (Delphi) | `OnIdle L11`, `OnIdle L14/20` |
| `DAT_006d2a84` | GML VM context (`*ctx`; `ctx+0x380→+0x250` = format/table) | `8f10 L30/35` |
| `DAT_006d2a8c` | deferred-action array, `u32` stride `0xc`, count `0x58f178` | `8f10 L40-47` |
| `DAT_006dd034` | `IDirect3DDevice8 *` | `OnIdle L19` |

Globals I did **not** confirm the semantics of (usage seen, behavior unread): the room-number
and room-array slots (referenced by `FUN_0046e304`, `FUN_00547938`, `FUN_00545620`),
`PTR_DAT_0058f384`/`0x854`/`0x85c`/`0x41c`/`0x408` — record only where read.

## 1. Boot → main loop driver

`entry` → Delphi forms (`TSplashForm`/`TLoadForm`/`TRunForm`) → `TApplication->Run`
→ `TApplication::OnIdle` = `FUN_00546070` (0x546070, 114B):

```
OnIdle(self):
  FUN_00440f2c(self+0x360, 0)        // message pump / modal loop
  FUN_004690fc(self, 0)
  FUN_004709e4(FUN_00470e84, Application)   // Application->OnIdle broadcast
  ready = FUN_00545ee0()            // ready gate
  if !ready: FUN_0047111c(Application); return
  if PTR_DAT_0058f6fc == 0:          // not loading
       FUN_00545ec8();              // first room / D3D device init (49a514,4a2344,48541c,544d08)
       FUN_0046d3fc(DAT_006dd034)    // D3D present
       FUN_0047111c(Application)     // process pending messages
  else: FUN_00440f2c(self+0x364, 1)  // loading overlay tick
```

Readiness `FUN_00545ee0` (0x545ee0) = `FUN_00545620` (magic `0x12d591`, format `0x320`
— same constants as the game-data header at file `0x1E8480`, see `data-inventory.md`)
**then**, when ready, `FUN_0053eb88` (0x53eb88, 60B):

```
eb88():
  if *0x58f9fc == 0:  *0x58f9fc = 1; FUN_0053e404()     // first-frame init
  *0x58f9fc = 1
  *0x58fbf0 = 0
  FUN_0053e810()          // per-frame render (see §2)
  if *0x58f9fc == 0: FUN_0053e4c0()   // post-frame cleanup / room teardown
```

`FUN_0053e810` (0x53e810) is the per-frame render spine: it reads high-res time
(`FUN_004069fc`), drives the D3D device (`FUN_00470e84`, `FUN_0049a578/5c0/a64c`,
`FUN_004a26e8/08`, `FUN_004a2708`), runs the room-transition frame logic
(`FUN_0053e3ec`/`e404`/`e4c0`/`e51c`), then calls **FUN_0053e53c** — the step+draw — and
presents. `FUN_0053e53c` is the only place the engine dispatches events ( §2).

Init also registers the whole GML symbol table once (see §6).

## 2. The per-frame loop — FUN_0053e53c (0x53e53c, 722B)

```
e53c():
  if D3D_lost(FUN_004cdff8) || FUN_00513cb4():     // device lost / modal -> skip
     guard
  if *0x58fbf4 && (FUN_0049af20()->0x276 == 0): return   // overlay form up, not loaded -> skip
  if FUN_0053daa4() == 0:                          // da a4 = "can step" (unpaused, loaded)
    # ---- PRE-STEP: motion history snapshot ----
    for i in 0..<room->instance_count (room+0x68):
        inst = ad5e8(room, i)
        *(u32*)(inst+0x70) = *(u32*)(inst+0x50)   // +0x74←0x54, +0x78←0x58, +0x7c←0x5c  (4×32-bit)
        FUN_004ab3e8()                            // motion update: hspeed/vspeed/direction+gravity/friction -> 0x50..0x5c

    FUN_0053a8b4(1)                              # ---- BEGIN STEP (def 3, event 1)
    if (*0x58f604 == -1
        && (FUN_0053b184(),  *0x58f604 == -1)    # ---- TIMELINE (b184)
        && (FUN_0053a7dc(),  *0x58f604 == -1)    # ---- ALARM (a7dc)
        && (FUN_0053a038(),  *0x58f604 == -1)    # ---- KEYBOARD (a038)
        && (FUN_0053a5cc(),  *0x58f604 == -1)    # ---- JOYSTICK (a5cc)
        && (FUN_0053a43c(),  *0x58f604 == -1)    # ---- MOUSE (a43c)
        && (FUN_0053a8b4(0),  *0x58f604 == -1)): # ---- END STEP (def 3, event 0)
      # --- DRAW PHASE (only reached if no phase warped the room) ---
      for i in 0..<room->instance_count:
        inst = ad5e8(room, i)
        FUN_004ac034(inst)            // apply motion (finalise 0x10/0x18)
        if FUN_004ac2d4(inst):         // moved this step?
            FUN_004b20b0(inst, inst, 7, 8)   // def 7 — motion/draw sub-event
        FUN_004abf7c(inst)            // end-of-motion cleanup
      FUN_0053ab34()                  # ---- DRAW BEGIN + DRAW (8 views)
      if (*0x58f604 == -1
          && (FUN_00539bb4(), *0x58f604 == -1)   # ---- COLLISION (def 4)
          && (FUN_0053a8b4(2), *0x58f604 == -1)): # ---- END OF DRAW (def 3, event 2)
        FUN_004be7bc()
        FUN_004aefb0(room)
        if *0x58f984: FUN_004bf830()      // draw overlay/surface
        FUN_004af130(room)
        for i in 0..<room->instance_count:
            inst = ad5e8(room, i)
            *(double*)(inst+0x10) += *(double*)(inst+0x18)   // x += hspeed (draw-phase nudging)
            if ad5e8/0x18 bound check ...:  // camera via FUN_004ab370
                 *(double*)(inst+0x10) -= camera_delta
                 FUN_004b20b0(inst, inst, 7, 8)
        *(u32*)0x58f468 += 1                 // frame counter
        if *0x58f6fc: FUN_00538f10()         // deferred-create debug overlay
        FUN_00513ec8()                        // D3D present
```

**`state==-1` gating = instant warp.** Every phase re-checks `PTR_DAT_0058f604 == -1`; the
first phase that changes it (a room goto / transition) short-circuits the `&&` chain, so the
remaining step events **and the entire draw phase are skipped** — that is the "instant
warp" behaviour. The transition frame work itself lives in `e3ec`/`e404`/`e4c0`/`e51c`
(called by `e810`, unanalysed here).

Room lookup helpers (all index `room+0x7c`):
- `FUN_004aee54(room, object_id)` -> element of the object table (`room+0x7c`,
  length via `FUN_00406d64`).
- `FUN_004aee7c(room, object_id, idx)` -> the `CInstance` for that object at slot `idx`.
- `FUN_004ad5e8(room, slot)` -> instance at slot `slot` (the slot loop above).

## 3. Event dispatch — CAction.type switch

Every phase calls `FUN_004b20b0(inst_a, inst_b, def, event)`:

```
b20b0(a, b, def, event):
  if *0x58f604 == -1 && a != 0:
     b1ffc(a, b, *(u32*)(a + 0xcc), event, def)     // 0xcc = CActionList ptr of inst a
```

`b1ffc(a, b, CActionList, event, def)` (0x4b1ffc):
- saves context (`0x85c`,`0x988`,`0x588`),
- `array = b1e34(CActionList, def, event, &owner_inst)`,  // resolve the action sub-array
- if `owner_inst != 0`: `b1d8c(a, b, array, 0)` — dispatch actions; then restores context.

`b1e34(CActionList, def, event, &out)` (0x4b1e34): walks the instance's `CAction` tree
linked by `action+0x14`; **if `def == 4` it walks parent objects first (inheritance)** —
that is the only structural rule the runner applies to `def`. Returns the matching action
array; `out = owner_inst` (may be `a` or a parent, for inheritance).

`b1d8c(a, b, array, idx)` (0x4b1d8c): dispatch `array[idx]` by `CAction.type` (`+0xc`):

| CAction.type | Handler | Behaviour |
| --- | --- | --- |
| 1 | `FUN_004b1d30` | container — recurse into sub-actions |
| 5 | `FUN_004b1c0c` | GML code — eval code, continue to next |
| 6 | (in `b1d8c`) | continue / next action |
| 7 | (in `b1d8c`) | break / stop (`10000000` sentinel) |
| *(other)* | default | skip |
| `+0x11` flag set | `FUN_004b1910` / `FUN_004b1a60` | DnA / conditional action |

(`b1d8c` body is in context; the exact cases 6/7 and the `0x11` branch were read but are
small — see `004b1d8c_FUN_004b1d8c.c`.)

`FUN_004b1c0c(a, b, array, idx)` (type 5, 272B) — the GML-statement driver:
```
if idx < array->count && *0x58f604 == -1:
  *0x58fb50 = idx
  a = b04d8(array, idx)                 // fetch CAction at idx
  if a->code == -1:                      // +0x28 == -1  -> no expression
     b04d8(array, idx); n = FUN_00403498()
  else:
     n = FUN_00528cbc(a, b, a->codeptr/*+0x130*/, ctx)   // eval GML code blob
  if *0x58f604 == -1:
     if n > 0:
        repeat n:                       // run n subsequent actions
          r = b1d8c(a, b, array, idx+1)
          if r == 10000000 || *0x58f604 != -1: break
     b18a4(array, idx+1)               // run the rest of the list sequentially
```
`10000000` (0x00989680) is the "break/stop" sentinel returned by control-flow actions.
`FUN_004b18a4(a,b,array,idx)` (0x4b18a4) is the plain sequential `b1d8c(array, idx..)`
loop used for the normal action run.

**CAction fields observed** (0x4d1d8c / 0x4d1c0c / 0x4d1ffc): `+0xc`=type, `+0x11`=DnA/flag
byte, `+0x14`=next (linked list), `+0x28`=code slot (`-1` = none), `+0x130`=GML code blob
pointer (the `CCode` evaluated by the VM), `+8`=sub-action count.

## 4. GML execution — the bytecode VM (the game's GML runs verbatim)

A GML action is a `CCode` blob at `CAction+0x130`. It is interpreted, not recompiled.

```
b1c0c (type 5) ──action[0x130]──▶  FUN_00528cbc(CCode)                 (304B, 0x528cbc)
                                              │  CCode+8 == 0? "Internal Error: Executing non-compiled code"
                                              │  CCode+4 == 3? copy CCode+0x48 (bytecode) into ctx
                                              ├─ type 2 ─▶ FUN_0052786c(ctx)        // expression
                                              └─ other   ─▶ FUN_00528ae8(ctx)      // statement loop (opcode switch)
```
`FUN_00528cbc` also calls the error dialog `FUN_0053f44c`.

Supporting clusters (all reached from the VM above):
- **Variable access:** `FUN_0052786c` → `FUN_00527530` (get) / `FUN_00527920` (set).
  `FUN_00526fc0` (622B) holds a **384-byte / 60-dword value stack**
  (`local_184[384]`, `0x526fc0`), reads `CCode+0x28` = argument count
  (`iVar3 < 500000`), copies the const-pool from `CCode+0x10` (`FUN_0040674c`) — this is
  the function-call argument evaluator.
- **Function/script call:** `FUN_00543b38(0x543b38)` → `FUN_005417c0(0x5417c0)` →
  `FUN_00541100(0x541100)` → `FUN_00540d00(0x540d00)` (name→handler in the builtin table,
  argc conversion via `FUN_005412f4`/`FUN_005417c0`, execute).
- **CCode layout (inferred):** `+4`=kind (2 expression / 3 script / other statement),
  `+8`=compiled-flag, `+0x10`=constant pool, `+0x48`=bytecode buffer, `+0x28`=arg count
  (read by `526fc0`), accessed through `DAT_006d2a84` (the VM context; `ctx+0x380→+0x250`
  is its string/format table, seen in `8f10`).

The GML opcodes themselves (`FUN_00528ae8` statement switch, `FUN_0052786c` expression
switch) are not tabulated here — that is a data-format/decompiler task. What matters for the
port: **the runner ships a CCode interpreter; MonkeyStory's GML is loaded as CCode blobs
and executed verbatim by `FUN_00528cbc`→`FUN_00528ae8`, with variable and function
resolution going through the same tables the port must rebuild.**

## 5. Per-instance fields (CInstance, 368B) — what the runner touches

**Correction:** the offsets in the first two rows below were read from the step
loop and are wrong as *variable* offsets, and the draw-phase code they came from
was misread. The authority is the accessors GameMaker itself calls for each
variable — `decompile/notes/instance-fields.md`, derived by
`tools/instance_fields.py` — which puts `x` at +0x50, `hspeed` at +0xa8,
`image_index` at +0x10 and `image_speed` at +0x18. So the draw-phase tail is the
**animation advance** (`image_index += image_speed`, wrapping and running the
Animation End event), not `x += hspeed` with camera clamping, and the "camera"
reading of `FUN_004ab370` was wrong. Where `x += hspeed` happens is still
unlocated.

| Off | Type | Meaning (observed) | Where |
| --- | --- | --- | --- |
| 0x10 | double | `image_index` — the draw phase adds 0x18 into it | `e53c L82`, accessor 0x00523b50 |
| 0x18 | double | `image_speed` — added into 0x10 by the draw phase | `e53c L82`, accessor 0x00523d28 |
| 0x50..0x5c | double×2 | `x` and `y` (0x50 and 0x58; the accessors at 0x005238e8/0x005238fc read exactly here) | `e53c L34-37` |
| 0x70..0x7c | double×2 | `xprevious` and `yprevious`, the snapshot taken before the motion update | `e53c L34-37` (`0x70=xprevious`) |
| 0x68 | u32 | (per-room, not inst) instance count | `e53c L29`, `b184 L20` |
| 0xcc | u32 | `CActionList *` (instance action tree root) | `b20b0 L8` |
| 0xd4[0..11] | s32×12 | `alarm[0..11]` | setter `FUN_00524450 L28-33` clamps idx 0..11, writes 0xd4; decayed+fire by `a7dc` |
| 0x108 | u8 | destroyed/alive flag (`0` = alive) | `e53c L60`, `b184 L25`, `a8b4 L60` |
| 0x150 | s32 | timeline moments-list index (CDS_List id) | `b184 L20/25`, `b1f34 L8/15` |
| 0x158 | double | `timeline_position` | `b184 L32/54/70` (accumulator `+= 0x160`) |
| 0x160 | double | `timeline_speed` | `b184 L30/32/54` |
| 0x168 | u8 | `timeline_running` | `b184 L28` |
| 0x169 | u8 | `timeline_loop` | `b184 L47/68` |
| 0x276 | u8 | "loaded" flag (form state; `49af20` reads it) | `e53c L20/26` |

`ab3e8` (0x4ab3e8) = per-step motion update (gravity/friction/direction → hspeed/vspeed),
called once per instance in the pre-step. `ac034` (0x4ac034) = apply motion; `ac2d4`
(0x4ac2d4) = "moved?" bool; `ab370` (0x4ab370) = camera/view bound.

## 6. GML symbol registration (init, runs once after game data loads)

Registered via `FUN_00525c08(name, getter, setter, writable=1)` (vars) and
`FUN_0052939c(name, handler, argc, flags)` (functions):

- `FUN_005226c4` (0x5226c4, 2231B) — GML **built-in / global variables** (107 entries):
  `argument_relative`, `argument`, `argument0..15`, `room_first`, `room_last`,
  `transition_kind`, `transition_steps`, `score`, `lives`, `health`, `game_id`,
  `working_directory`, `temp_directory`, `program_directory`, `instance_count`,
  `instance_id`, `room_width`, `room_height`, `room_caption`, `room_speed`,
  `room_persistent`, `background_*` (index/x/y/w/h/htiled/vtiled/xscale/yscale/
    hspeed/vspeed/blend/alpha/visible/foreground/color/showcolor),
  `view_enabled`, `view_current`, `view_visible`, `view_xview..view_hport`,
  `view_angle`, `view_hborder`, `view_vborder`, `view_hspeed`, `view_vspeed`,
  `view_object`, `mouse_x`, `mouse_y`, `mouse_button`, `mouse_lastbutton`,
  `keyboard_key`, `keyboard_lastkey`, `keyboard_lastchar`, `keyboard_string`,
  `cursor_sprite`, `show_score/lives/health`, `caption_score/lives/health`,
  `current_time` + `current_year/month/day/weekday/hour/minute/second`,
  `event_type`, `event_number`, `event_object`, `event_action`,
  `secure_mode`, `debug_mode`, `error_occurred`, `error_last`,
  `gamemaker_registered`, `gamemaker_pro`, `gamemaker_version`.
  (writable=0 ⇒ read-only; read from the `FUN_00525c08` calls in `005226c4_FUN_005226c4.c`.)
- `FUN_00525154` (0x525154) — per-instance **self variables** (the CInstance fields):
  `xprevious`, `yprevious`, `xstart`, `ystart`, `hspeed`, `vspeed`, `direction`,
  `speed`, `friction`, `gravity`, `gravity_direction`, `object_index`, `alarm`
  (setter `FUN_00524450` → `inst+0xd4[clamp(idx,0,11)]`), `solid`, `visible`,
  `persistent`, `depth`, `bbox_*`, `sprite_index`, `image_*`, `mask_index`,
  `path_*`, `timeline_*`. This is the source of the field offsets in §5.
- `FUN_0054eb34` (0x54eb34, 2902B) — GML **functions** (→ `out/builtins.csv`, 535 of them;
  examples: `action_set_alarm`→`LAB_0054bcb4`, `action_move`, `action_set_motion`, …).
  e.g. `action_set_alarm,0x54eb34,&LAB_0054bcb4,2,2,0`.

The GML event-type enum (the value of the `event_type` variable / used in error messages)
is switch'd in `FUN_0051c160` (0x51c160):
`0 Create, 1 Destroy, 2 Alarm, 3 Step, 4 Collision, 5 Mouse, 6 Other, 7 Draw,
8 Trigger, 9/10/0xb (elided)`. Note the runner dispatches via the **separate** `def`
selectors below, not these ints directly.

## 7. `def` selector map (what each phase passes to `b20b0`)

`b20b0(inst_a, inst_b, def, event)`; `b1e34(CActionList, def, event)` — `def==4` ⇒
inheritance. The runner only enforces `def==4` structurally; the rest is the call-site map:

| Phase | `def` | `event` | Meaning |
| --- | --- | --- | --- |
| `a7dc` (Alarm) | 2 | `k` (0..11) | Alarm Event k (matches GML enum 2) |
| `a8b4` phase 1 (cond.) | 11 (0xb) | sub-idx | conditional / if-else actions |
| `a8b4` phase 2 | 3 | 1 (Begin), 0 (End), 2 (End-Of-Draw) | lifecycle Step-family (GML enum 3 = Step) |
| `9bb4` (Collision) | 4 | — (default) | Collision Event, **with parent-object inheritance** |
| motion loop / `ab34` | 7 | 8 or view | Draw-family / moved sub-event (GML enum 7 = Draw) |

## 8. Room machine — room numbers, room-order arrays, warps, and transitions

### 8.1 Room indexing

Room numbers are **0-based indices** into the room table. `FUN_004b0aa0` (0x004b0aa0,
`004b0aa0_FUN_004b0aa0.c`) validates `0 ≤ idx < DAT_0058d4d4` (room count) and
rejects out-of-bounds; `FUN_004b0b8c` (0x004b0b8c) returns `DAT_0058d4cc[idx]`
(the room pointer) and 0 outside the range. `DAT_0058d4cc` is the `CRoom **` array
(room records by index); `DAT_0058d4d0` is the parallel `char **` name array;
`DAT_0058d4d4` is the room count (all three zero-initialised in `.data` and
populated by `FUN_004b0938` during the "Loading rooms" step of `FUN_00544fa0`,
`00544fa0_FUN_00544fa0.c` L98).

Room name lookup goes through `FUN_004b0b10` (0x004b0b10, `004b0b10_FUN_004b0b10.c`)
— a linear scan of `DAT_0058d4d0` using `FUN_00405d44` (string compare), returning
the matching index. `FUN_004b0ac0` (0x004b0ac0) writes the room name string to an
output pointer (from `DAT_0058d4d0[current_room]`), used in error messages like
" in room ".

### 8.2 The room-order array (DAT_006c73f4)

The room-order array is **separate** from the room table. It holds the sequence
`room_goto_previous` / `room_goto_next` walk, and is populated by `FUN_004b0e04`
(0x004b0e04, `004b0e04_FUN_004b0e04.c`) from the data stream with magic `700`.
It is stored through `DAT_006c73f4` (a `.bss` pointer slot, all-zeros init) with
element count in `DAT_0058d4d8`. `FUN_004b0ef4` (0x004b0ef4) frees it on
teardown via `FUN_00406f2c`.

| Helper | Index | Reads | Meaning |
| --- | --- | --- | --- |
| `orphan_0051f25c` (0x0051f25c) | `0` | `*DAT_006c73f4` | `room_first` = `array[0]` |
| `LAB_0051f278` (0x0051f278) | `1` | `*(DAT_006c73f4 − 4 + DAT_0058d4d8*4)` | `room_last` = `array[count-1]` |
| `FUN_004b0e90` (0x004b0e90) | — | scans forward | index of `current_room`, return next element (for `room_previous`) |
| `FUN_004b0ec4` (0x004b0ec4) | — | scans backward | index of `current_room`, return prior element (for `room_next`) |

Each element is a room ID read as a 4-byte value from the data stream via
`FUN_004812f0`. Because `FUN_004b0aa0` validates against `DAT_0058d4d4` (room
count) and `FUN_004b0b8c` returns `DAT_0058d4cc[idx]`, the array elements are
0-based room indices. **Inference: the array contains the same sequential
sequence `[0, 1, ..., count-1]`** as the room table order, so `room_first = 0`
and `room_last = count-1` (count = 78 for this game, per `data-inventory.md` §2).
This is not yet confirmed against the raw data stream bytes (the room-order
section with magic 700 has not been decoded byte-by-byte from the shuffled
asset stream, and no `rooms.csv` exists in the repository).

### 8.3 Room state word and the warp gate

The room-state word lives indirectly. `PTR_DAT_0058f604` (VA 0x0058f604,
data.csv:17419) is a pointer to `0x006c73cc` (in `.bss`); the actual integer is
written/read through it: `*(int *)PTR_DAT_0058f604`. The values, from
`FUN_0053e810` (0x0053e810, `0053e810_FUN_0053e810.c` L9-30):

| Value | Meaning | Who sets it |
| --- | --- | --- |
| `-1` (`0xFFFFFFFF`) | running normally — no warp pending | `FUN_0053e51c` L7, `FUN_0053e270` L16, `FUN_0053dcf8` L43 |
| `≥ 0` (a room index) | warp pending to this room; `FUN_0053e810` calls `FUN_0053e3ec(room)` | `FUN_004e5668` (sets to room num, or `0xFFFFFE70` on error) |
| `-100` (`0xFFFFFF9C`) | stop / game-end | `FUN_004e5818` (via `game_end` / `game_restart` handlers at 0x0055d0ac / 0x0055d0b8; `0055d0ac_FUN_0055d0ac.c` L7, `0055d0b8_FUN_0055d0b8.c` L7) |
| `-200` (`0xFFFFFF38`) | full game restart | `FUN_004e5824` (via `game_restart` handler at 0x0055d0b8 → `FUN_004e5824`; `004e5824_FUN_004e5824.c`) |
| `-300` (`0xFFFFFED4`) | room-cleanup-then-reload | `FUN_0053daa4` (the "can step" gate, `0053daa4_FUN_0053daa4.c` L80) sets this indirectly via `FUN_0053e51c` → `FUN_004e5830` |
| `-400` (`0xFFFFFE70`) | error sentinel — invalid room, or boundary violation | `FUN_004e5668` L29, `FUN_004e571c` L13, `FUN_004e5794` L13 |

The current room index is held indirectly too: `PTR_DAT_0058f408` (VA 0x0058f408,
data.csv:17295) → `0x006c73c8`. The current room `CRoom *` is held at
`PTR_DAT_0058fac4` (VA 0x0058fac4, data.csv:17709) → `0x006c73c4`. The
transition-kind variable is `DAT_0058d47c` (data.csv:17004), reached via
`PTR_DAT_0058f43c` (VA 0x0058f43c) → `0x0058d47c`; it is `0` by default
(instant cut, no transition).

The `.bss` room-state block (data.csv:18127-18138):

| Address | Symbol | Held via pointer | Meaning |
| --- | --- | --- | --- |
| 0x006c73c0 | `DAT_006c73c0` | `PTR_DAT_0058f5f8` (`0058f5f8`) | room-pointer array base (`CRoom *` per room index) |
| 0x006c73c4 | `DAT_006c73c4` | `PTR_DAT_0058fac4` (`0058fac4`) | current room `CRoom *` |
| 0x006c73c8 | `DAT_006c73c8` | `PTR_DAT_0058f408` (`0058f408`) | current room index |
| 0x006c73cc | `DAT_006c73cc` | `PTR_DAT_0058f604` (`0058f604`) | room-state word (see table above) |
| 0x006c73d0 | `DAT_006c73d0` (byte) | `PTR_DAT_0058f6fc` (`0058f6fc`) | deferred-instance-create flag |
| 0x006c73f4 | `DAT_006c73f4` | (direct) | room-order array pointer (§8.2) |

### 8.4 Room transition / warp handlers (GML built-ins)

Each handler is a stdcall leaf of the GML interpreter. The room index argument is
the variant at `argstruct+8`, loaded via `fld qword`, rounded to int by
`FUN_00403498` (0x00403498, `00403498_FUN_00403498.c`) — x87 `fistp` of the
ST0 value.

| Handler | VA | Calls | Behaviour |
| --- | --- | --- | --- |
| `table_0055cf78` (room_goto) | 0x0055cf78 | `FUN_00403498` → `FUN_004e5668` | reads room num from arg, passes `PTR_DAT_0058f43c` as transition kind, validates, warps |
| `FUN_0055cf98` (room_goto_previous) | 0x0055cf98 | `FUN_004e571c` | if `current == room_first`, errors "Moving to previous room before the first room." and sets state `-400`; else `FUN_004b0e90(current)` → `FUN_004e5668(prev, kind)` |
| `FUN_0055cfac` (room_goto_next) | 0x0055cfac | `FUN_004e5794` | if `current == room_last`, errors "Moving to next room after the last room." and sets state `-400`; else `FUN_004b0ec4(current)` → `FUN_004e5668(next, kind)` |
| `table_0055d098` (room_restart) | 0x0055d098 | `FUN_004e5808` | calls `FUN_004e5668(current_room, PTR_DAT_0058f43c)` — restarts the current room |
| `table_0055cfc0` (room_previous) | 0x0055cfc0 | `FUN_00403498`, `FUN_004b0aa0`, `FUN_004b0e90` | validates arg; if `current == room_first` or invalid, returns `0` and `-0.5`; else returns `FUN_004b0e90(arg)` |
| `table_0055d02c` (room_next) | 0x0055d02c | `FUN_00403498`, `FUN_004b0aa0`, `FUN_004b0ec4` | same pattern but uses `FUN_004b0e80` (room_last) and `FUN_004b0ec4` |

`FUN_004e5668` (0x004e5668, `004e5668_FUN_004e5668.c`) is the single warp gate:
it sets `*(int *)PTR_DAT_0058f604 = room_num`, writes `param_2` (transition kind)
to `DAT_0058d47c` through `PTR_DAT_0058f43c`, then calls `FUN_004b0aa0(room_num)`.
If validation fails, it prints "Unexisting room number: " (string at 0x004e5700,
strings.csv:1137) and sets state to `0xFFFFFE70` (`-400`).

`room_goto` does **not** accept string room names: the handler at 0x0055cf78
loads the argument via `fld qword [eax+8]` + `call FUN_00403498` (float-to-int
ROUND), with no string path. String name resolution goes through `room_name()`
(FUN_0051cad0 → `FUN_004b0b10`), which is a separate GML function, not the
`room_goto` argument path.

`room_restart` reads `transition_kind` from `PTR_DAT_0058f43c` directly (the GML
`room_restart()` takes no arguments, so the kind is whatever the last
`room_goto` / `room_goto_*` call left). `FUN_0053e270` (0x0053e270,
`0053e270_FUN_0053e270.c`) is the cleanup-before-reload entry: it saves
persistent instances, dispatches the Destroy Event for all instances, then on
non-persistent rooms frees the room pointer and zeroes its slot in the
room-pointer array. `FUN_0053e3ec` (0x0053e3ec, `0053e3ec_FUN_0053e3ec.c`)
is the restart body — it calls `FUN_0053e270(0)` then `FUN_0053dcf8(current_room, 0)`.

### 8.6 Room loading — FUN_0053dcf8

`FUN_0053dcf8(room_idx, create_instances_p)` (0x0053dcf8, 1132 bytes;
`0053dcf8_FUN_0053dcf8.c`) does the actual room switch. Its flow:

1. Sets `*(int *)PTR_DAT_0058f604 = 0xFFFFFFFF` (state → running) — L43.
2. `FUN_00513eb8()` (audio stop) + `FUN_0053da8c()` — L46-48.
3. Bounds check: if `param_1 >= FUN_00406d64(*PTR_DAT_0058f5f8)` (room-pointer
   array length), extends the array by zeroing trailing slots — L50-67.
4. `*(int *)PTR_DAT_0058f408 = param_1` (current room index) — L68.
5. `*(int *)PTR_DAT_0058fac4 = *(int *)(*PTR_DAT_0058f5f8 + param_1*4)`
   (current room `CRoom *`) — L70.
6. If the room pointer was null (new room): creates a `CInstance` via
   `FUN_004ada00`, reads room data via `FUN_004b0b8c(param_1)` (returns
   `DAT_0058d4cc[param_1]`) + `FUN_004adc48` — L72-81.
7. `FUN_004bf774()` — L83.
8. **Persistent-instance restore** (§8.9): if `DAT_0058f190 > 0`, re-attaches
   saved persistent instances to the new room by matching object index
   (`inst+4`) — L88-121.
9. **Leftover-instance kill**: any room slots not covered by persistent saves
   get `inst+0x108 = 1` (marked destroyed) — L122-185. `FUN_004b0ac0` writes
   the room name into error messages (" in room "), and `FUN_00543b38` checks
   GML compile status before dispatching instance-creation code via
   `FUN_00528cec` / `FUN_004b1ffc`.
10. If `param_2` (create_instances_p) is set: `FUN_004b20d8(7, 2)` — Creation
    Event (def 7, event 2) — L189.
11. Room-creation code: if the room record's creation-code length field is
    non-zero, compile and run it — L191-238.
12. `FUN_004b20d8(7, 4)` — Game Start event (def 7, event 4) — L240.
13. If state still `-1` and draw surface present: `FUN_004bf830()` (overlay
    draw setup), `FUN_0051ee6c()`, `FUN_004a26e8()`, reset
    `PTR_DAT_0058f43c = 0` — L241-249.

### 8.7 Room teardown and the transition-frame functions

`FUN_0053e270(char param_1)` (0x0053e270, `0053e270_FUN_0053e270.c`):

1. Saves transition kind via `FUN_0051ed9c(PTR_DAT_0058f43c)`.
2. `FUN_004aefb0(*PTR_DAT_0058fac4)` — deinit current room's instances.
3. `uVar3 = *PTR_DAT_0058f604`; set state to `0xFFFFFFFF` (running) temporarily.
4. `FUN_004b20d8(7, 5)` — Destroy Event for all instances (def 7, event 5).
5. If `param_1`: `FUN_004b20d8(7, 3)` — Game End event (def 7, event 3).
6. Restores `*PTR_DAT_0058f604 = uVar3`.
7. `DAT_0058f190 = 0` — reset persistent-instance count.
8. Allocates `DAT_006d3050` (persistent-instance save buffer) and iterates
   instances: if `inst+0x108 == 0` (alive) and `inst+0xca != 0` (persistent),
   copies it into the buffer and marks `inst+0x108 = 1` (destroyed) — L29-46.
9. If the room is not persistent (`room+0x14 == 0`): calls
   `FUN_00404a30(*PTR_DAT_0058fac4)` (destroy room) and zeroes the slot in the
   room-pointer array — L47-50.

`FUN_0053e404` (0x0053e404, `0053e404_FUN_0053e404.c`) runs on the first frame:
called by `FUN_0053eb88` when `*PTR_DAT_0058f9fc == 0` (not yet initialised).
It calls `FUN_00539a98` (event table init), resets room-state variables
(`PTR_DAT_0058f800=0`, `PTR_DAT_0058f56c=0xffffffff`, `PTR_DAT_0058f838=0xffffffff`,
`PTR_DAT_0058f468=0`, `PTR_DAT_0058f43c=0`), then loads the first room via
`FUN_0053dcf8(FUN_004b0e78(), 1)`.

`FUN_0053e4c0` (0x0053e4c0, `0053e4c0_FUN_0053e4c0.c`) runs when
`*PTR_DAT_0058f9fc == 0` at end of frame: calls `FUN_0053e270(1)` (destroy +
Game End), frees all room pointers in the room-pointer array, re-allocates it,
and loads `room_first` again.

`FUN_0053e810` (0x0053e810, `0053e810_FUN_0053e810.c`) is the per-frame render
spine. It dispatches room-state at the top of each frame:

```
e810():
  state = *PTR_DAT_0058f604
  if state < -199:
    if state == -200:  FUN_0053e4c0(); FUN_0053e404(); goto render
    if state == -400:  goto skip          # error sentinel, -100 path
    if state == -300:  FUN_0053e51c()     # room start + reload
  else:
    if state == -100:  *PTR_DAT_0058f9fc = 0; return  # stop
    if state == -1:     goto render       # normal running
  FUN_0053e3ec(state)   # state ≥ 0: warp to room `state`
render:
  FUN_0049a578() / FUN_0049a5c0()   # D3D render begin / clock tick
  *(int *)PTR_DAT_0058f3d8 = 0
  FUN_00470e84(*PTR_DAT_0058f944)   # D3D begin scene
  FUN_0053ead6()                   # draw (calls FUN_0053e53c)
  FUN_00513ec8()                  # D3D present
```

`FUN_0053e51c` (0x0053e51c, `0053e51c_FUN_0053e51c.c`) handles the `-300`
(reload) state: sets state to `-1`, calls `FUN_00513eb8()`, then
`FUN_004e5830(PTR_DAT_0058f568)` — which loads the save file (magic `0x21c`,
see §8.8). The `-300` state is set by `FUN_0053daa4` (0x0053daa4,
`0053daa4_FUN_0053daa4.c`, the "can-step" gate) when it detects a save-load
(`FUN_004e5830` → `FUN_004e58c5` path; `004e58c5_FUN_004e58c5.c`).

### 8.8 Save / load game (`.MSAV` files)

`FUN_004e58c5` (0x004e58c5, `004e58c5_FUN_004e58c5.c`) loads a saved game from
`PTR_DAT_0058f568` (save-file path at `0x006c73bc`). The format begins with a
`0x21c` magic dword, then the game version (`PTR_DAT_0058f764`), then the room
state fields in order:

1. Current room index (`*(int *)PTR_DAT_0058f408`) — L10.
2. Transition kind (`*(int *)PTR_DAT_0058f43c`) — L16.
3. Room-state word (`*(int *)PTR_DAT_0058f800`) — L23.
4. `PTR_DAT_0058f56c` — L29.
5. Room float (`PTR_DAT_0058f5fc`) — L35.
6. `PTR_DAT_0058f838`, `PTR_DAT_0058f468` — L41, L47.
7. Booleans — L53.
8. Instance list (count + per-instance fields) — L59-137.
9. `PTR_DAT_0058f948`, `PTR_DAT_0058f4b8` — trailing state.

`FUN_004e5b10` (0x004e5b10, `004e5b10_FUN_004e5b10.c`) writes the same fields
in the same order (magic → version → room fields → instances). On load, after
reading the current room, it re-derives `PTR_DAT_0058fac4` (the `CRoom *`
pointer) from the room-pointer array: `*(int *)PTR_DAT_0058fac4 =
*(int *)(*PTR_DAT_0058f5f8 + room_idx * 4)` (`004e58c5_FUN_004e58c5.c` L23).

### 8.9 Persistent instances

`DAT_0058f190` is the count of persistent instances saved during teardown
(`FUN_0053e270` L30: increments for each alive+persistent instance). The save
buffer is `DAT_006d3050` (allocated in `FUN_0053e270` L23, reused in
`FUN_0053dcf8` L88-121). On room load, `FUN_0053dcf8` walks the save buffer and,
for each entry, finds the matching object index in the new room and re-parents
the persistent instance (copies position/state from the save buffer into the new
room's instance slots). Once `DAT_0058f190` entries have been matched, remaining
room slots beyond them are marked destroyed (`inst+0x108 = 1`).

A room is persistent if `*(char *)(room + 0xca) != 0` (checked in
`FUN_0053e270` L30 — the `+0xca` check, and `room+0x14` for room-level
persistence at L48). `DAT_006d3050` is freed in `FUN_00406f2c` on event-table
teardown (`FUN_00539b48` L23).

### 8.10 Event table structure (FUN_00539a98 → FUN_00539b48)

The event dispatch tables are allocated once; a refcount guard (`DAT_006d2fac`
in `.bss`, incremented in `FUN_00539b48` L18, freed when it wraps to 0 via
`FUN_00406f2c` on `DAT_006d2fa8`) ensures init runs exactly once.

- `PTR_DAT_0058f708` (VA 0x0058f708, data.csv:17484) → `0x006d2f78` — the
  12-entry event-table pointer array.
- `PTR_DAT_0058f744` (VA 0x0058f744, data.csv:17499) → `0x006d2f48` — the
  parallel 12-entry count array.
- `DAT_006d2fa8` (freed/init by `FUN_00406f2c` in `FUN_00539b48` L22) —
  additional collision-pair array.

`FUN_00539a98` (0x00539a98, `00539a98_FUN_00539a98.c`) builds the 12 entries by
calling `FUN_00539974(index, count)` for each; the second argument is
`count - 1` (max sub-event index, or `0xFFFFFFFF` for "unlimited"). Each entry
in `DAT_006d2f78` holds a pointer to an array of object-IDs that have actions
for that event type; `DAT_006d2f48` parallels it with per-object action-pointer
arrays. After building all 12, `FUN_00539878` (0x00539878) populates the
collision-pair list into `DAT_006d2fa8`.

The GML event-type enum (0 Create, 1 Destroy, 2 Alarm, 3 Step, 4 Collision,
5 Mouse, 6 Other, 7 Draw, 8 Trigger — confirmed by the string table in
`FUN_0051c160` at 0x0051c160, `0051c160_FUN_0051c160.c`, and the `ev_step` /
`ev_step_normal` / `ev_step_begin` / `ev_step_end` string constants at 0x005874b8 /
0x00587d58 / 0x00587d70 / 0x00587d88 in strings.csv:3733, 3821-3823):

| Index | `count` arg | GML event | Sub-events | Used by |
| --- | --- | --- | --- | --- |
| 0 | 0 | Create | — | `FUN_0053dcf8` L189: `FUN_004b20d8(7,2)` |
| 1 | 0 | Destroy | — | `FUN_0053e270` L17: `FUN_004b20d8(7,5)` |
| 2 | 0x0c (12) | Alarm | 0..11 | `FUN_0053a7dc` (loops `iVar6 = 0..0xc`) |
| 3 | 0x10 (16) | Step | 0=End, 1=Begin, 2=End-Of-Draw | `FUN_0053a8b4(0/1/2)` |
| 4 | 0xFFFFFFFF | Collision | — (parent inheritance) | `FUN_00539bb4` |
| 5 | 0x80 (128) | Keyboard | 0..127 | `FUN_0053a038` (key presse/release) |
| 6 | 0x0e | Mouse | 0/1/2 held, 4/5/6 pressed, 7/8/9 released, 10 enter, 11 leave, 50.. global | `FUN_0053a43c` |
| 7 | 0x2b (43) | Other | 0 Outside Room, 1 Intersect Boundary, 2 Game Start, 3 Game End, 4 Room Start, 5 Room End, 6 No More Lives, 7 Animation End, 8 End Of Path, 9 No More Health, 10-25 User Defined, 26 Close Button, 27-34 Outside View, 35-42 Boundary View | inner dispatch |
| 8 | 0 | Draw | — | `FUN_0053ab34` (draw pass) |
| 9 | 0x80 (128) | Key Press | 0..127 | `FUN_0053a038` |
| 10 | 0x80 (128) | Key Release | 0..127 | `FUN_0053a038` |
| 10 | 0x80 (128) | Other | — | inner dispatch via `PTR_DAT_0058f708+0x18` / `+0x24` |
| 11 | `count-1` | Trigger | 0..count-1 | `FUN_0051a9cc` returns `DAT_0058f104` (trigger count) |

### 8.11 Step sub-event dispatch (FUN_0053a8b4)

`FUN_0053a8b4(def)` (0x0053a8b4, `0053a8b4_FUN_0053a8b4.c`) dispatches the Step
event-table slot (index 3) to all instances. It reads the object count via
`FUN_0051a9cc` (returns `DAT_0058f104`), then iterates objects at
`PTR_DAT_0058f708+0x2c` (the `+0x2c` slot in the event table). For each object
with a matching event-action tree (`FUN_0051a9d4` / `FUN_0051a9f4`), it walks
the action array and dispatches via `FUN_004b20b0(inst, inst, def, event)` where
`def = param_1` (the argument passed to `a8b4`: 0, 1, or 2) and `event` is the
sub-event index extracted from the action tree.

The regular (non-Begin/End) Step Event **is dispatched inside `a8b4`**: call-site
analysis shows `a8b4` is invoked with `1` (Begin), `0` (End/Normal), and `2`
(End-Of-Draw) — and the Step Event lives entirely within `a8b4`, which is gated
by room state (§2: `a8b4(1)` before Begin/End/Keypad/Mouse/Joystick phases,
`a8b4(0)` after all input phases, `a8b4(2)` after the draw pass). The Step
Event is **not** folded into the `def 7` motion sub-event; the
`a8b4(param_1)` walk of the Step slot (table entry 3) passes `param_1` as the
sub-event selector. GML builtins `room_first`, `room_last`, `transition_kind`,
`transition_steps`, `score` are registered at 0x00523104, 0x00523118, 0x0052312c,
0x00523144, 0x00523160 (strings.csv:1459-1463).

## 9. Open questions / not yet read

- `b1d8c` (0x4b1d8c) full type table — cases 6/7 and the `+0x11` DnA branch confirmed
  present but not tabulated; needed to know the 3rd/4th action types precisely.
- `FUN_00528ae8` (statement opcode switch) and `FUN_0052786c` (expression opcode switch)
  — the actual GML bytecode → behaviour. This is the port's biggest remaining surface.
- `def` vs GML-event-type int: `def` aligns with the enum for 2/3/4/7 (Alarm/Step/
  Collision/Draw) but `def 11` (conditional) is internal. The exact semantics of
  `def 7`/`event 8` in the draw-phase motion loop is unresolved.
- The exact byte contents of the room-order data section (magic `700`) have not been
  decoded to confirm that `DAT_006c73f4` holds `[0, 1, ..., 77]` — see §8.2 inference.
- `FUN_004ab670` and `FUN_004ab45c` (persistent-instance copy/restore) — the full
  field-by-field struct copy semantics are not yet documented.
## 10. The action record, as the port now reads it

Three facts settled by reading the handlers and the stored records, each of which
the port relied on to run the game's own events:

**A DnD action's parameters are text, and the runner evaluates them.** The record
stores up to eight parameters as strings (`Monkey.x+25`, `view_xview[0]+15`,
`129`). `action_move_point`'s handler (`0x0054b000` -> `0x004e4c48`) reads its
three parameters from the action's *evaluated* slots (+0x08, +0x20, +0x38, one
24-byte value each) and sets hspeed/vspeed to the delta to the point, then sets
speed, which re-derives both from the direction it just computed. A constant in
the record stays a literal; anything else is a `CCode` (CAction+0x130) evaluated
in the instance's scope at run time.

**A code action's GML is in `str_params[0]`, and its kind is 7.** The record's
`code` field is empty; the statements the runner compiles and runs are the first
text parameter. `Monkey`'s Draw event is exactly this: it builds a sprite name,
`execute_string`s a lookup of it, and draws.

**The event numbers the loader and the phase use** (def, sub-event):

| call | meaning | site |
| --- | --- | --- |
| (7, 2) | Create | `FUN_0053dcf8` L189, and `instance_create` |
| (7, 3) | Game End | `FUN_0053e270` L17 |
| (7, 4) | Game Start | `FUN_0053dcf8` L240 |
| (7, 5) | Destroy | `FUN_0053e270` L17 |
| (7, 8) | Moved | draw-phase motion loop |
| (8, 0) | Draw | `FUN_0053ab34` |

Room start order is therefore: every instance's Create event in slot order, then
the room's creation code, then Game Start. The port's `mkboot::start` does
exactly that, and the sweep fails a room that raises inside any of them.

**Drawing is recorded, not immediate.** The Draw event's actions call the draw_*
builtins in order; the port appends them to a `DrawList` and the renderer replays
it, which keeps the runner's order (depth descending, creation order breaking
ties, implicit sprite only for objects with no Draw event) and makes the
sequence testable without a device.

## 11. Corrections this pass forced

**Event ids.** `FUN_004b0234(node, group, kind)` indexes an array at node+0x1c by
`group` 0..11 and then by `kind`, so the `def`/`event` pair the dispatcher takes
*is* GM's event enum:

| def | family | the calls the loader and the loop make |
| --- | --- | --- |
| 0 | Create | every instance as it is created (`FUN_004adc48`), and `instance_create` |
| 1 | Destroy | every instance at room end (`FUN_0053e270`), and `instance_destroy` |
| 2 | Alarm | 0..11, each step |
| 3 | Step | 1 Begin, 0 Normal, 2 End (`FUN_0053a8b4(1/0/2)`) |
| 4 | Collision | per overlapping pair |
| 5 | Keyboard | held, sub-event = key code |
| 6 | Mouse | see the table above |
| 7 | Other | (7,2) Game Start, (7,4) Room Start, (7,5) Room End, (7,3) Game End, (7,8) End Of Path |
| 8 | Draw | (8,0), depth order |
| 9 | Key Press | sub-event = key code |
| 10 | Key Release | sub-event = key code |
| 11 | Trigger | the game has none |

An earlier reading of this note labelled (7,2) "Creation Event" and (7,4) "Game
Start"; the matcher says they are Game Start and Room Start, and
`FUN_0053dcf8` runs them at exactly those points: Game Start only when it is
creating the first room's instances, Room Start after the room's creation code.

**The action record, field for field.** `FUN_0052a240` reads CAction (version
0x1b8): +4 f04, +8 f08, +0xc kind, +0x10 bool (gates the relative flag), +0x11
bool, +0x12 bool, +0x14 field, +0x18 resolved function id, +0x1c code, +0x24 arg
count, +0x28 arg_refs, +0x48 field, **+0x4c relative**, +0x50.. argument strings,
+0x150 tail. The port had dropped the +0x4c bool, so every position action was
absolute: the walking events (`action_move_to("4+(spdb/5)", "0")`, relative set)
teleported the player to x=4 instead of stepping him. Reading the flag and
applying it in `action_move_to`, `action_move_point`, `action_create_object` and
`instance_create` is what makes the player walk.

`FUN_005295dc` is the executor: for each argument, `arg_refs[i] == -1` copies the
literal from +0x70, otherwise it interprets the CCode at +0x130; it sets the
runner's relative global from +0x4c when +0x10 is set, runs the action's own
CCode at +0x20, then restores the global.

**Block structure.** A condition's body is the *next action*; when that action is
a begin (kind 1) the body runs to its matching end. Conditions with a single
action have no begin/end, so assuming a block attaches the following condition's
block to them, which ran the level-up path on every frame.

**Kinds the executor sees**: 1 begin, 2 end, 3 else, 5 repeat (count from its own
value), 6 assignment (`target = value` from the first two text parameters), 7
code (GML in the first text parameter).

**The room order.** The section after the room table is magic `700`, a count, and
that many room indices. Its count is the number of *real* rooms (78), and the
entries are room *slots*. The first entry is **1**, "Monkey Story" - the title
screen. `FUN_004b0e78` returns `*DAT_006c73f4`, so that is where the game starts.
