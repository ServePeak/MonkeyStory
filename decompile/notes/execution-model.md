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
loop and are wrong as *variable* offsets. The authority is the accessors GameMaker
itself calls for each variable — `decompile/notes/instance-fields.md`, derived by
`tools/instance_fields.py` — which puts `x` at +0x50, `hspeed` at +0xa8 and
`xprevious` at +0x70. What the step loop integrates at +0x10/+0x18 is therefore
still unidentified; see that note's closing section.

| Off | Type | Meaning (observed) | Where |
| --- | --- | --- | --- |
| 0x10 | double | unidentified: the draw phase adds 0x18 into it as if it were a position, but the accessors do not put `x` here | `e53c L82/83/87`, `e53c L89` |
| 0x18 | double | unidentified, added into 0x10 by the draw phase | `e53c L82` |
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

## 8. Open questions / not yet read

- `b1d8c` (0x4b1d8c) full type table — cases 6/7 and the `+0x11` DnA branch confirmed
  present but not tabulated; needed to know the 3rd/4th action types precisely.
- `FUN_00528ae8` (statement opcode switch) and `FUN_0052786c` (expression opcode switch)
  — the actual GML bytecode → behaviour. This is the port's biggest remaining surface.
- `def` vs GML-event-type int: `def` aligns with the enum for 2/3/4/7 (Alarm/Step/
  Collision/Draw) but `def 11` (conditional) is internal and `def 7 event 8` is
  ambiguous (Draw vs. motion). The exact semantics of `def 7`/`event 8` in the draw-phase
  motion loop is unresolved.
- Room-number / room-array slots, and the transition frame functions `e3ec`/`e404`/`e4c0`/
  `e51c` / `545620` / `545ec8` — read to lock instant-warp + persistent-instance semantics.
- Where the regular (non-Begin/End) **Step Event** is dispatched — `a8b4` is only ever
  called with `1/0/2`; the Step Event may be folded into the `def 7` motion sub-event or
  absent from this build.