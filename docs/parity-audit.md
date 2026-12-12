# The parity audit — every surface, and what is still not 1:1

This is the audit behind `docs/parity-plan.md`: not one bug, the full sweep of
every surface the port must match, with the evidence for each and the check
that closes it.

## What was audited

| Surface | Game's actual use | Port state | Evidence |
| --- | --- | --- | --- |
| DnD actions | 30 distinct `action_*` kinds | all registered | `grep -oE "action_[a-z_0-9]+" /tmp/gml4.txt` vs `crates/gmrt/src/builtins.rs` |
| Builtins called | 63 distinct names | all resolve; 2 were `switch`/`with` (statements, not builtins) and are in `gmvm::interp` | same grep vs the registry |
| `execute_string` | 3 uses, all `return <expr>` | implemented in `builtins.rs:864` (reached via `host.call`, not the registry; line refs updated for the world.rs/builtins.rs splits) | read of the dispatch path |
| Script arguments | `argument0..15` | bound per call in `gmvm::interp::call_script` | `crates/gmvm/src/interp.rs:440` |
| `div` / `mod` | operators, not functions | `BinOp::IntDiv` / `BinOp::Mod` at parser precedence 10 | `crates/gmvm/src/parser.rs:373` |
| Colour constants | `c_aqua` … `c_yellow` | all 24 in `constants.rs` | grep |
| Key constants | `vk_alt` … `vk_up` | all 33 in `constants.rs` | grep |
| View variables | `view_xview`, `view_yview` only | all 12 view vars read+write in `world/views.rs` (`view_var`/`set_view_var`) | grep |
| Builtin reads | 21 distinct (see table in the audit run) | all resolve except `room` — see below | `python` residue audit |
| Room sweep | 78 rooms, 120 frames | 78 clean, 0 failed | `--sweep=120` exit 0 |
| Save/load | `game_save("save")` ×5, `game_load("load")` ×1 | MSAV header/empty-state bytes match the twin fixture; non-empty globals and room dumps use the port's own encoding — see §Saves | `cargo test -p gmrt --test msav_bytes --test save --test save_roundtrip` |
| instance_change | 3 uses, all `instance_change(...,0)`: SolidJump → NotSolidjump twice, NotSolidjump → SolidJump once | `FUN_004e532c` fires Destroy, creates a new instance with the old state, and fires Create only when perform is set; the port does the same and rounds the object slot | `builtins.rs:403`; `crates/gmrt/tests/builtins_verify_d.rs` |
| Message boxes | 113 `show_message`, 44 `show_question`, 18 `show_message_ext`, 65 `get_integer`, 1 `get_string`, all retail/merchant/healer flows | modal seam through `MessageHost`; a closed dialog clears the key/mouse tables (`FUN_00513eb8`), as a room entry does — see §Messages | `crates/gmrt/tests/messages.rs`; handlers `table_0056392c`/`00563a10`/`00564040`/`0054c918` |

## The gaps this audit found

### 1. `room = <value>` must warp, and the port stores a variable instead

GM8's manual: *"room — Index of the current room. You can change the room by
assigning a value to it."* The game uses it twice:

- `Undeadbanana`'s step: `room=MonkeyWood` after the quest pickup
- `YuriEW`'s step: `room=MonkeyForest`

The port's `instance_set` (`crates/gmrt/src/world/host.rs:123`; when written: `world.rs:1006`) has no `"room"`
case, so the assignment lands in the instance's variable map and nothing
warps. **The two quest-completion teleports silently do nothing.**

Fix: in `instance_set` (and `set_world_variable`), a bare write to `"room"`
with a value that resolves to a room index sets `world.room_change`, exactly
as `room_goto` does at `builtins.rs:132`.

Verified by: a test that assigns `room = MonkeyWood` and asserts the frame
loop reports a pending room change to that slot.

### 2. The frame-assembly order (already in `docs/parity-plan.md`)

`FrameRenderer::room` fills the canvas after the background layers blit. The
title screen's `background5` is painted and immediately wiped. Fix and gate as
the plan says.

## The Wine oracle, as run (2026-10-25)

The port side is captured and healthy: `./target/release/monkeystory
MonkeyStoryv400.exe "Monkey Cage" --headless=1 --png=/tmp/port_frame.png`
renders the room with the background layers *visible* (sky, trees, grass all
painted under the instances — the exact symptom step 1 fixed), 615 live
instances, and the HUD bar (LV/HP/MP/EXP) drawn at the bottom.

The original side runs under Wine 11.0 but its pixels are unreachable from
every capture path available to a background shell (see the step-6 row).
The oracle therefore remains **inconclusive, not failed**: the port renders
a plausible frame, the original renders *something* (3 confirmed D3D
presents), and no tool in this session can put the two side by side. The
next attempt needs either a D3D8 hook DLL inside Wine or an interactive GUI
session (a logged-in desktop where ScreenCaptureKit's TCC prompt can be
accepted).

### 3. What this audit could NOT check (the honest remainder)

- **Pixel-level parity of the compositor**: the software `blend()` path's
  rounding against Direct3D's fixed-point blend. No oracle exists yet; the
  Wine comparison from the design spec is still unbuilt.
- **Audio timing**: `sound_isplaying` is called 74 times and gates quest
  music restarts. The port's answer depends on the rodio backend's real
  device state, which headless tests cannot hear.
- **The runner's own event-order corner cases** the sweep does not reach:
  room-transition ordering with persistent instances and `game_load` mid-step.
  The tests cover the happy path only.

## The plan, in one table

| # | Step | Verified by | Status |
| --- | --- | --- | --- |
| 1 | Fix `room()` fill order (plan doc step 1) | title-screen PNG | **done** (`a1ecc9e`: both call sites in `monkeystory` now run room fill + tiles before behind layers) |
| 2 | Pin the draw-order contract in a test | `cargo test -p gmgfx` | **done** (`crates/gmgfx/tests/draw_order.rs`, 5 tests incl. the reversed-order symptom) |
| 3 | **`room = x` warps** (this audit) | new test asserting `room_change` | **done** (`28e5a44`: `set_world_variable` maps a bare write to `room` onto `room_change`, same as `room_goto`) |
| 4 | Wire `wgpu_renderer` into the tested seam | the same draw-order test | **done** (`78a840a`, ancestor of HEAD: wgpu path matched to the rasterizer pixel-for-pixel, `gpu_parity.rs` green) |
| 5 | Sweep clean at 120 frames | `--sweep=120` exit 0 | **done** (78 rooms, 120 frames each: 78 clean, 0 failed, 43261 instances live) |
| 6 | Wine oracle: the original and the port, same scripted frames, pixel diff | a diff script under `tools/` | **attempted, capture inconclusive**: Wine 11.0 installed and the original *runs* (window `TRunnerForm` 646x512 at 637,331, D3D swapchain presents confirmed in `WINEDEBUG=+win,+d3d` traces, 3 `WINED3D_CS_OP_PRESENT` executed). But no capture path can read its pixels: macOS `screencapture -l<winid>` → "could not create image"; `screencapture -x` full-screen → byte-identical desktop with or without the game running; in-wine GDI `BitBlt` of the screen DC and the window DC → all-black (wine's D3D↔GDI isolation); ScreenCaptureKit → TCC declined for this shell. `tools/oracle-capture.c` (in-wine window dump) is committed for the next attempt. Remaining idea: a D3D8 hook DLL inside wine, or running the capture from an interactive GUI session. |
| 7 | Audio parity: `sound_isplaying` against a real device | manual or an audio harness | grounded: all 74 `sound_isplaying` uses are the same keepalive (`if sound_isplaying(BGM)=0 { sound_loop(BGM) }`) over 14 BGM names; `builtins.rs` implements `sound_play/loop/stop/stop_all`, the shipped binary opens a real rodio device (`main.rs:246`) and `gmrt --test audio` passes 6/6 against the real game. Remaining: one listening run on real hardware to confirm loop continuity. |

Post-steps-1–5 full verification: `cargo test --workspace` with `MONKEYSTORY_EXE`
set — **248 passed, 0 failed** (without the env var the game-dependent tests skip
by the repo's `MONKEYSTORY_EXE` convention).

## The differential run (2026-10-26)

The port and the original now share an input trace (`--script=FILE`): clicks
and key holds by frame, replayed identically on both sides. The port side
dumps its frames (`--frames-dir=DIR --frames-every=N`), the original runs
under Wine and its pixels remain unreachable from a background shell, so the
pixel diff is still blocked on a Screen Recording grant.

What the trace caught and fixed, all verified in-suite:

- **The DnD comparison codes were swapped** (`compare()` ops 1/2): the game's
  own anticheat — `draw.bars`' Begin Step "if lives < 1 → create Antihackr"
  — fired on every fresh cage entry, rickrolling the room 69 times in a
  100-frame run. With the codes settled against the game's data (op 1 is
  LESS, op 2 is GREATER), a legit player's `lives = 1` keeps every gate
  closed. (Commit `0f1164e`.)
- **The runner's globals reset on every room change**: `world_with` built a
  fresh `World`, so `lives`/`score`/`health` restarted at their defaults and
  the anticheat's `lives < 1` gate opened at the first warp. The handover now
  carries them.
- **Sprites multiplied by the draw-colour state**: implicit instance draws
  and `draw_sprite` took `draw_set_colour`'s current value (black around
  text draws) instead of the instance's `image_blend` — every sprite
  rendered as a black silhouette in text-heavy rooms.
- **Aligned text drew twice**: the runner's measure-then-shift-then-draw is
  now a measure pass plus one draw; the doubled ghost glyphs in the HUD's
  percentage are gone.
- **Negated DnD questions ran positive**: CAction+0x150 is the question's
  "Not" checkbox. The loader had stored it as `tail` and never applied it, so
  `if !place_meeting(...)` and every enemy's `if Invincible = 1` guard used the
  wrong polarity. The player could stand in mid-air (no gravity), and the
  damage path only worked through a name-based special case. Both are gone;
  the executor inverts the predicate per applies-to target.

Full suite with the game binary: 189 passed, 0 failed. The journey trace
(title → Play → name entry → Playbutton → Monkey Cage) runs clean and
deterministically — two runs of the same trace produce byte-identical frames.

## The twin wave state (2026-10-27)

The twin's transcribed surface (all compile-clean, all tests green):
loader chain, stream, unshuffle (byte-identical to the Rust decode),
inflate, the G VM (statements/expressions/assignment/comparisons), the
world model (instances + dispatch), the boot chain (title room, 11
instances, deterministic frames), the DnD interpreter (dispatcher,
executors, param evaluators), the sprite decode (first frame RGBA),
render (background blit, sprite draw with origin/blend, room clear),
save/load (writer + reader), the Delphi string/list layer, the
collision bucket machinery, the allocator's helper functions, and the
engine seams (bridge/globals/win32/gdi/vcl/engine/string).

Ledger: 585 twin-cited rows; **8,983 of 13,170 analysed functions still
lack a verdict** — that is the honest measure of remaining work, and
the CI gate fails until it is 0.

The wave protocol caught two fabricated deliveries (a verbatim
decompiler paste and stub-only bodies) via compile + spot-read before
integration; both were quarantined and re-transcribed.

## The gate state (2026-10-28)

`tools/check_ledger.py`: **OK — all 13,170 analysed functions carry a
gate verdict.**

The verdicts, by gate:
- transcribed: the twin's wave files (waves 1-10), each row citing its
  decompiled source address
- unreachable: `docs/ledger/reachability-proof.tsv` — the committed
  reachability run over `calls.csv` from the runner's entry points
- exempt: imports, thunks, and VCL vtable methods (the platform layer
  replaces them by the spec's own table)

Known limitation, recorded honestly: the reachability run walks the
static call graph only. Delphi dispatches through VMTs; the exempt
vtable-method kind covers those rows, but a function reachable only
through an indirect dispatch the workspace has not claimed would be
mis-marked. The proof file is the artifact to re-run when a dispatch
surface is added.

The twin battery: test_loader, test_vm, test_boot, twin_test — all
green against MonkeyStoryv400.exe.

## Late-map oracle capture (this session)

`tools/d3d8_hook` now supports `D3D8_HOOK_DRIVE=1` plus `D3D8_HOOK_ROOM=<slot>`:
the in-process worker writes the target room into the runner's room-state word
at `0x006c73cc` (`PTR_DAT_0058f604`, the location `FUN_004e5668` writes) and
the transition kind at `0x0058d47c`. This warps the original under Wine into
any late room without a save. Captured slots: 44, 49, 60, 61, 72, 79, 83.

A no-player state-matched comparison was made for YurisRealm (slot 61): a
direct room jump in the original has zero instances in object slot 0 (verified
by the hook reading `room+0x80`/`room+0x84`), matching the port's direct room
boot. The hook logged `view0 x=0 y=0 w=640 h=480` early and `x=0 y=0 w=640
h=550` late; the port renders the room's own 640x550 view.

The correct comparison CROPS the port's 640x550 PNG to the runner's 640x480
D3D client; it does not resize it. With that crop, YurisRealm is a
**zero-pixel-difference** match (original `oracle_view3` frame 200 vs the
port's `--headless=30 --png`). BossMD7 differs in ~2.5% of pixels, confined to
the player sprite's animation frame; TreeDungeon, MLeafreDeep3, MLeafreHoF5 and
DefendMinigame differ in 2-8%, likewise around animated actors. The earlier
"24 px offset" was an artifact of resizing instead of cropping and is NOT a
parity bug.

## The gap sweep (2026-12-02)

Six behaviours were removed or corrected after the GML dump proved the runner does
not implement them. Each change was red/green, and the full suite was green after
every change (**517 passed, 0 failed** at the end of the sweep). Gates green:
`check_ledger` OK — all 13,170 analysed functions carry a verdict;
`action_parity` 50 actions / 59 calls; `git diff --check` clean.

| behaviour | evidence | regression test |
| --- | --- | --- |
| empty-string save values | MSAV stores an empty string as a real `0`; the `MSVT` extension carries the value type so `game_load` returns the string | `empty_string_vars_survive_a_save_load` |
| room-order walkers at the order ends | `room_goto_next`/`room_goto_previous` (and the room actions) latch -400 at the ends of the order, which the dispatcher handles exactly like `game_end`'s -100: the running flag is cleared and the Game End teardown runs | `room_order_end_ends_the_game` |
| top-edge clamp | there is no ceiling clamp: Outside Room `(7,0)` resets the player to `xdrop`/`ydrop` | `the_player_is_reset_to_drop_coords_when_crossing_the_top_edge` |
| end-of-frame `face_sprites` pass (deliberate deviation) | the runner leaves NUB on its left-wall sprite until Alarm 2, which normal enemies never arm; the pass keeps paired directional sprites facing the sign of hspeed, as requested for playability | `a_monster_that_bounces_off_the_left_wall_turns_to_face_right`, `an_alarm2_facing_handler_is_turned_to_match_hspeed_at_end_step` |
| spawn settling | no Create event calls `place_free`/`move_contact`; the instance constructor has no lift-out-of-solid step | `an_enemy_spawned_inside_a_solid_keeps_its_spawn_coordinates` |
| collision pair order | `FUN_00539878` writes the pair list by object index A ascending, then object index B >= A, then instance slot within each; `FUN_00539bb4` dispatches the lower-object instance first | `collision_events_fire_in_the_runners_object_grouped_pair_order` |

This also settles the collision note's stale verdict: the pair-list writer is
`FUN_00539878` (`execution-model.md` §8), not missing from the decompiled set.

### The save-load handover (2026-12-02)

The gap sweep left one corner untested: `game_load` mid-step across a room
transition with persistent instances. The decompiled GML builtin settles it.
`game_load` (`table_0054c334`) does not read the file in the calling event: it
copies the name into `PTR_DAT_0058f568` and sets the room state to `-300`
("reload"). The next frame's state dispatch (`FUN_0053e810`/`FUN_0053ead6` ->
`FUN_0053e51c`) resets the input tables (`FUN_00513eb8`: the 256-entry key and
mouse arrays) and calls `FUN_004e5830` -> `FUN_004e58c5`, which rebuilds every
room and its instances **straight from the dump**. That path dispatches no Room
End, runs no room creation code and no Create/Room Start, and carries no
persistent instance from the room being left — the dump already holds the live
persistent instances.

The port entered the destination room normally (`mkboot::start_with`: Create,
room creation code, Room Start), then applied the dump over it. The variables
matched, but the room's side effects survived: the cage's creation code started
`HenesysBGM` during a load the runner restores silently, and any Create/Room
Start could spawn, alarm or message. The fix adds the runner's load entry
(`Scene::enter_loaded` in the desktop and mobile shells): the room's data and
instance slots are built, no entry event runs, and the save is applied
directly. The handover no longer carries the old room's persistent instances on
this path and clears the key/button tables, as `FUN_00513eb8` does. Warps and
loads share one room-state word in the runner, so the later request replaces
the earlier; the port now applies a dump only when it names the room being
entered, and drops it otherwise.

Regression test: `loading_a_save_does_not_run_the_rooms_creation_code`
(`crates/monkeystory`). It was red against the old entry (the load logged a
`HenesysBGM` `Music` call) and green after the load entry.

The overwrite also runs the other way, and the port did not model it. The
warp setters write the same one room-state word: `room_goto`
(`FUN_004e5668`) stores its target, the order walkers store the neighbour
they move to and latch the early-return word (-400) at the ends of the
order, and `game_restart` (-200) and `game_end` (-100) short-circuit the
dispatcher outright. A load requested earlier in the same event is therefore
dropped, yet the port kept `pending_load` and the frame loop applied the
dump while it warped. Every one of those setters now clears the pending
dump, and `game_end` clears a pending warp as well.

Regression test: `a_room_change_after_a_load_drops_the_load`
(`crates/gmrt/tests/save.rs`). It was red against the old setters (a
`room_goto` after `game_load` kept the dump scheduled) and green after the
clears.

### Alarms run to the end of the phase (2026-12-03)

The runner's alarm phase (`FUN_0053a7dc`) never re-checks the room-state
word between dispatches: slot-outer, object-grouped, in room order, it
decrements an alarm when it is `>= 0` and fires it when it reads `0`, then
moves to the next instance and slot. A room warp from one Alarm event
therefore does not cancel the remaining Alarm events of the same frame; the
frame spine (`FUN_0053e53c`) checks the word only after the whole phase.
The port returned `Ok(fired)` as soon as `room_change` was set, so an early
alarm's warp stopped every later slot. The game reaches this: object 953's
Alarm 0 event calls `room_goto(Florinaarr)`, and the game's own alarms
1-11 must still run after it.

The fix removes the early return from `alarms::phase`; the frame's own
`warped` check still skips the following phases, exactly as the runner's
`&&` chain does.

Regression test: `an_alarm_that_warps_does_not_cancel_the_slots_after_it`
(`crates/gmrt/tests/alarms.rs`): red against the early return (the phase
yielded only the first alarm and room 5) and green after (both fired, room
7).

### Alarm values round like the runner (2026-12-03)

`cooltime = 15-(spdboo/2.5)-(atk/20)` is real and the game assigns it to
`alarm[3]` (and `SCOREKEEP.alarm[7]`); `Monkey.spdboo = banboost/2.5` is
real too. The runner's GML alarm setter (`FUN_00524450`) and the DnD Set
Alarm handler (`table_0054bcb4`) both round the evaluated real through
`FUN_00403498` (x87 `ROUND` under Delphi's control word, ties to even)
before storing it. The port truncated, so a cooldown of `7.5` fired a step
early. The fix rounds with ties-to-even, matching both the runner and the
port's own `gm_round`.

The alarm slot is a literal 0-10 everywhere in the game's GML, so the GML
setter's out-of-range clamp to slot 0 and the instance reader's `-1` for an
out-of-range slot are unreachable; the port keeps refusing them.

Regression tests: `an_alarm_assignment_rounds_the_steps_like_the_runner`
(`crates/gmrt/tests/alarms.rs`; 14.6 -> 15, 5.5 -> 6, 6.5 -> 6) and
`set_alarm_rounds_the_steps_to_the_nearest_even_integer`
(`crates/gmrt/tests/actions_verify_a.rs`; 30.6 -> 31). Both were red
against truncation.

### The key table is cleared on every room entry (2026-12-02)

The frame-top state dispatch (`FUN_0053e810`) sends every pending room slot
through `FUN_0053e3ec` -> `FUN_0053dcf8(room, 0)`, the ordinary room loader.
Before it destroys or creates any instance, that loader calls
`FUN_00513eb8`: `FUN_0051403c` empties the last key and the three 256-entry
key tables (held, pressed, released), and `FUN_00514130` empties the
three-button mouse tables. The tables are event-driven — `WM_KEYDOWN` sets
held and pressed, `WM_KEYUP` clears held and sets released
(`005141c4`/`0051432c`) — and the end-of-step `FUN_00513ec8` clears only the
pressed/released edges. A key that is still physically down when the room
changes is therefore neither held nor a fresh press in the new room until
the player releases it and presses it again.

The port carried the held keys and buttons into the next room
(`held_input`). That is a divergence: holding a direction through a door kept
the player walking in the destination, and the workaround for the return
portal lived in the shell instead of the table model. The fix moves the reset
into the engine. `World::reset_input` empties the tables on every entry
(`mkboot::start_with` for a warp, `apply_pending_load` for a load or restart),
and the shell then records the outgoing room's held keys and buttons
(`World::stale_held_input`). `set_input` filters those until they come up, so
a release is still reported to `keyboard_check_released` and a later press is
a real edge; a key first pressed after the entry is a normal press.

Regression test:
`the_key_that_entered_the_portal_is_not_held_after_the_room_change`
(`crates/gmrt/tests/portal.rs`). It was red before the reset (the destination's
return portal fired on the press derived from the still-held Up) and green
after it.

### Direct `lives` / `health` writes run the setters (2026-12-02)

The runner's `lives` and `health` variables are not plain storage: their
variable setters dispatch the death events on the crossing. `FUN_00520a3c`
rounds the assigned `lives` through the x87 round and, when a positive count
crosses to under one, dispatches No More Lives (7,6) to every live instance;
`orphan_00520ad0` stores `health` unrounded and dispatches No More Health (7,9)
when a positive value crosses to `<= 0`. The DnD actions (`FUN_0054d198`,
`table_0054d460`) already did this, but the port's direct variable write
(`World::set_world_variable`, used by `health = ...` / `lives = ...` and the
Debug script's `lives = sell`) only updated the global. The setter now performs
the same round and dispatch, and returns a `Result` so an action error is not
swallowed.

Regression tests: `a_bare_health_write_to_zero_dispatches_no_more_health` and
`a_bare_lives_write_to_zero_dispatches_no_more_lives`
(`crates/gmrt/tests/health_death.rs`); both were red before the setter dispatch
and green after, including the "already zero, no second event" guard.

### Backspace reaches `keyboard_string` from the key edge (2026-12-02)

`keyboard_string` is edited by WM_CHAR in the runner; Backspace is a 0x08
WM_CHAR whose effect is to delete the last character. The engine handled the
0x08 character (`World::set_input`), but neither front end ever delivered it:
the desktop loop pushes only `typed_char` results (Backspace is not a
printable key), and the mobile loop pushes IME text plus the key edge. The
name entry (`namewrite`, max length 8) therefore could not be corrected after
a typo. `set_input` now also pops on a fresh VK_BACK press edge, once per
press, and does not double-pop when the caller supplies 0x08 directly.

Regression test: `a_backspace_press_edits_keyboard_string`
(`crates/gmrt/tests/input.rs`); red before the press-edge pop (the field stayed
`Jia`), green after, including the held-key no-repeat guard.

### `string` drops decimals only for exact integers (2026-12-02)

`table_00551338` (the `string` builtin) converts an exact-integer real with
`IntToStr`, but if the x87-rounded integer differs from the raw real *at all*
it goes through Delphi's `FloatToStrF(..., ffFixed, 10, 2)`. The port used a
`1e-9` epsilon, so `string(100.0000000001)` printed `100` where the runner
prints `100.00`; HUD text and dialogs are drawn from this formatter. The
formatter now takes the integer path only on exact equality with the rounded
value.

Regression test: `string_only_drops_the_decimals_for_an_exact_integer`
(`crates/gmrt/tests/builtins_verify_d.rs`); red before the exact check
(`"100"` vs `"100.00"`), green after, including negative and sub-unit values.

### `lengthdir` snaps near-integer components (2026-12-02)

`table_00551db4`/`table_00551e48` compute the component, round it with the
x87 round, and if `abs(raw - rounded) < 0.0001` (an inline 80-bit constant at
`0x551e3c`/`0x551ed4`) store the integer as a double. The port returned the
raw radian trig, so `lengthdir_x(25,90)` was `1.5e-15` and a direction
`0.0001` off an axis kept a `4.4e-5` offset; the runner returns exactly
`+0.0`. The thrown banana's spawn point is built from these two calls.

Regression test: `lengthdir_snaps_a_near_integer_component_to_the_integer`
(`crates/gmrt/tests/builtins_verify_d.rs`); red on the 90-degree residue
before the snap, green after, including `89.9999`/`270.0001` and the
`lengthdir_y` axes.

### The motion vector is snapped to the integer (2026-12-02)

Two runner routines the port had implemented with raw f64 trig were
decompiled, and both carry a near-integer snap the port was missing:

- **`FUN_004aade8`** refreshes `direction` (`+0x80`) and `speed`
(`+0x88`) after `hspeed`/`vspeed` change. The direction is derived as
`-atan2(vspeed, hspeed)` in degrees (the `fmuls` by the `180.0` float at
`0x4aafc0`, then `fdivrp` by the 80-bit π at `0x4aafc4`), then stored
only when it is within the inline 80-bit `0.0001` (`0x4aafd4`) of the
nearest integer. The speed is `sqrt(hspeed²+vspeed²)`, snapped the same
way; `0x4aaf08` then subtracts `floor(direction/360)*360`.
- **`FUN_004aafe0`** derives the components from the stored direction
and speed (called by the direction setter `FUN_004ab23c` and the speed
setter `FUN_004ab2a8`): `hspeed = cos(dir)*speed` and
`vspeed = -sin(dir)*speed`, each snapped to the nearest integer within
the inline `0.0001` at `0x4ab0e4`.

The port's tests only used `1e-9` tolerances, so the trig residue
(`cos(90°) = 6.1e-17`) survived every check. It is observable: the
game's `Monkeydirection`/`Monkey.direction` reads, and the DnD
`action_if` on `hspeed` (object 942), compare `hspeed`/`vspeed` and
`direction` as values, and a `3.06e-16` horizontal speed is not the
runner's `+0.0`. The port now performs the same `0.0001` snap in
`speed()`, `direction()`, `refresh_direction()` and
`set_speed_direction()`.

Regression tests: `a_cardinal_direction_leaves_the_other_component_exactly_zero`,
`a_component_write_snaps_direction_and_speed_to_the_integer`, and
`a_tiny_speed_reads_zero_by_the_runners_snap` (`crates/gmrt/tests/motion.rs`).
All three failed on the pre-fix tree (`FAILED. 7 passed; 3 failed`) and
pass after; the corrected `a_both_zero_component_refresh_stores_direction_zero`,
`the_speed_setters_write_only_their_own_field` and
`speed_and_direction_agree_with_hspeed_and_vspeed` still pass.

The both-zero conflict is settled by the instruction stream: `FUN_004aade8`
stores `direction = 0` at `0x4aae4f`, and `action_set_vspeed` goes through
the vspeed setter `FUN_004ab310`, so `vspeed = 0` with `hspeed = 0` really
does clear the stored direction. The old `direction_survives_a_stop` test
encoded the opposite and has been corrected to
`a_both_zero_component_refresh_stores_direction_zero`. The distinction
that test was reaching for is real but belongs to the *speed* setter:
`FUN_004ab2a8` calls `FUN_004aafe0`, which writes only the components, so
`speed = 0` keeps the heading; the same test now pins both paths. The
getters confirm the values are read from the stored fields (`FUN_00523998`
reads `direction` at `+0x80`, `FUN_005239b4` reads `speed` at `+0x88`).

That disassembly also showed the normalize comes **after** the snap
(`0x4aaf08` subtracts `floor(direction/360)*360`), so a heading that snaps
to a full turn is stored as 0. The port normalized before snapping and
could answer 360; `direction_from_components` now applies the runner's
order, pinned by `a_heading_that_snaps_full_turn_normalizes_to_zero`.

### The run-and-math sweep: no divergence left (2026-12-02)

The surfaces adjacent to `lengthdir`/`string` were checked against their
runner handlers and found already 1:1. No source changed in this pass.

- **`instance_number`** (`FUN_004e40f0`, 59 game call sites): `-3` counts
every live instance; any value `< 100000` counts live instances filed under
that object slot (with `-1`/`-2` resolving self/other inside
`FUN_004aeeb4`); `>= 100000` counts the single live instance with that
exact id (the `FUN_004ad5e8` comparison at `+4`). The port's
`instance_number` and `World::of_object` implement the same three branches,
filtering the dead `+0x108` flag through `live()`, including an object slot
with no instances → `0`, not an error. Pinned by
`instance_number_counts_only_live_instances`.

- **`move_towards_point`** (`FUN_0055b090` → `FUN_004e4c48`, 1 game
call site): the setter produces the same observable motion the port's
`set_speed_direction` does (`move_towards_point(30,40,10)` from the origin
is `hspeed 6`/`vspeed 8`). In its only game use (`PetMonkey`) the same
Step's own `x =`/`action_move_to(Monkey.x+25, Monkey.y+33)` re-pins the
position, so the motion is not independently observable. Pinned by
`move_towards_point_scales_the_direction_by_speed`; no change.

- **Math builtins**: the game calls `round` (345), `ceil` (193), `floor`
(108), `abs` (2) and `power` (12). `round` is the x87 ties-even
(`gm_round` = `round_ties_even`; tests cover `2.5→2`, `3.5→4`, `-2.5→-2`),
`ceil`/`floor` are the standard monotone boundaries, and `power` was
already shown unobservable over the game's level range (closest value to a
rounding boundary is `7.2e-4`). No divergence; no change.

- **Real-valued `random`**: the builtin the game calls 763 times
  (`table_00550634`, `0x00550634`) advances `FUN_004033a8` and multiplies the
  extended result by the GML argument. `FUN_004033a8` scales the state by
  the static double at `0x00589760`; the executable's `.data` stores it as
  exactly `2^-32` (bits `0x3df0000000000000`), and the state enters through
  `fild qword` of a zero-extended 32-bit push, so a state with bit 31 set is
  positive. The port's `World::random_real` is the same formula. No source
  change; the new test
  `the_real_drawer_is_the_runners_lcg_times_two_to_the_minus_32`
  (`crates/gmrt/tests/actions_exact.rs`) pins exact stored bits for the
  high-bit state, a fractional range, the game's largest integer range and
  the zero-range advance. The only residual is x87's 80-bit intermediate on
  a non-integer range whose product needs more than 64 bits: that can round
  differently from a direct f64 multiply by an ulp, which no game threshold
  or displayed value resolves; recorded here, not treated as a divergence.

- **Audio contract**: the five sound builtins the game calls
(`sound_play`, `sound_loop`, `sound_stop`, `sound_stop_all`,
`sound_isplaying`) are the runner's slot model (`decompile/notes/subsystem-io.md`
clauses 1–5), and `audio_contract.rs` pins the 127-byte music-name limit,
the keepalive restart, per-slot independence, `stop_all`, and unknown /
negative slots → `0`. The remaining check is a listening run on real
hardware, not a code divergence.

### `distance_to_object`'s other instance and rounding (2026-12-02)

`FUN_0055b538` (`table_0055b538`, 0x0055b538) rounds its argument
through `FUN_00403498` (`fistp`, ties-to-even) and then dispatches: `-2`
calls the distance routine (`FUN_0055b438`) with the event's `other`
instance, `-3` walks the all-instances list at `DAT_0058fac4+0x68`, an
object slot walks that object's filed instance list
(`FUN_004aeeb4`/`FUN_004aeee0`), and an id `>= 100000` compares each
instance's `+0x4` and returns that exact hit. `FUN_0055b438` skips the
candidate equal to the self pointer or whose `+0x108` dead flag is set,
builds the per-axis gap `max(cand.left-self.right, self.left-cand.right,
0)` (same on top/bottom), squares and adds them in x87, and calls
`FUN_00403488` — literally `fld tbyte; fsqrt` — so the gap is Euclidean.
The initial answer is the double `1e6` (`0x412e8480:0x00000000`).

The port truncated the argument toward zero and answered `1e6` for `-2`.
Both now match the runner: `round_ties_even` on the argument, and `-2`
matches only the event's `other` (`world.other_id`), with the self and
dead skips already in place. Regression test:
`distance_to_object_is_the_box_gap_on_the_diagonal`
(`crates/gmrt/tests/builtins_verify_d.rs`) also pins `1.5` → slot 2
(no-match sentinel) and the `-2` other/none cases. The existing
`actions_exact.rs` object-table test still covers the filed-children
query.

### `point_distance` / `point_direction` and asset-name `execute_string` (2026-12-02)

Both trig builtins are registered by `FUN_00551ee0` (`0x551ee0`) and were
implemented but untested:

- **`point_distance`** (`table_00551c84`): `dx = arg2 - arg0`,
  `dy = arg3 - arg1` from the argument block (`+0x38/+0x8`, `+0x50/+0x20`),
  squared and added on the x87 stack, then `FUN_00403488`
  (`fld tbyte; fsqrt`) and stored as a double. The port's
  `(dx*dx + dy*dy).sqrt()` is the same formula; the only residual is x87's
  80-bit intermediate (the same sub-ulp class recorded for `power` and the
  box gaps). No change.
- **`point_direction`** (`FUN_00551cc8`): stores `dx` and `dy` as doubles;
  `dx == 0` is special-cased to the hard-coded doubles 0/90/270 (by the sign
  of `dy`); otherwise `fpatan(dy, dx)`, converted with the runner's 180/π
  constants, then `360 - angle` when the angle is positive and `-angle`
  otherwise. The port's `(-dy).atan2(dx).to_degrees().rem_euclid(360.0)` is
  the same mapping (y-down, counterclockwise); the only differences are the
  sign of zero on the +x axis and the x87 π constant, both unobservable.
  No change.

Neither builtin appears in the game's static GML; they are reachable only
through `execute_string`. The game's seven `execute_string` sites compile
`return <identifier>` where the identifier is a **sprite asset name built at
runtime** (`SPR = string(sprite_get_name(Monkey.sprite_index)) + "C"`, then
`"return " + string(SPR)`), relying on GM8's rule that a resource name is a
constant for its slot. The port already resolves bare identifiers through
`World::resources` (`instance_get`), which `mkboot` fills from every
section's names (sprites included), so the game path is correct; it had no
test. `execute_string_resolves_a_sprite_asset_name` now pins the exact chain
`string(sprite_get_name(7)) + "C"` → `return MonkeyC` → slot 7. The axis /
diagonal / zero-vector conventions are pinned by
`point_distance_and_direction_use_the_gm_trig_conventions`.

The game's only `string_length`/`string_copy` use is `namewrite`'s
8-character cap on `keyboard_string`. The GML dump is pure ASCII and GM8's
ANSI strings are single-byte there, so the port's char-count semantics match
for every string the game itself holds; a multi-byte IME name is the only
residual, and the runner's ANSI string cannot represent it either. Recorded,
no change.

### The save format's empty-state collision (2026-12-02)

M7's byte test was green for a narrower reason than its name claims: the twin
fixture and the port's writer both encode an all-empty state, so the test cannot
see where the layouts differ. The runner's writer settles it:

* **Globals block** (`FUN_00525b44` at `0x525b44`): magic `700`, the globals
  list (`FUN_004a8c44` at `0x4a8c44`: magic `0x1b8`, count, per record the
  id dword, the tagged value and the sub-list), then the **global bool-flags
  array** — its length dword and one byte per entry (`DAT_006d2a6c`). The port
  writes `700, 0x1b8, count` and then untagged `(id, f64)` pairs, with no
  flag array.
* **Tagged values** (`FUN_004a8bc4` at `0x4a8bc4`, verified on the
  disassembly): each value is a kind dword, an 8-byte double and a
  length-prefixed string. The port emits either `(id, f64)` (globals) or
  `(name, f64, text)` (instance variables).
* **Room section** (`FUN_004e5b10` row 12, `0x4e5c53`–`0x4e5c9a`): the room
  count, then per loaded room an occupied bool and the full room dump
  (`FUN_004aea0c` at `0x4aea0c`: `0x21c`, the name string, the room fields,
  8 backgrounds, 8 tiles, the instance count and each instance's full built-in
  record through `FUN_004ab990`). The port instead writes its room count, a
  flat instance count and the current room's `(object, x, y, vars)` list in
  those two slots.

In the all-empty fixture every one of these counts is zero, so the bytes
coincide: that is why the 72-byte twin fixture matches. For the game's own
save — one loaded room, named globals and the flags array — the port writes
its own layout, which the runner's reader would misread, and a runner file
would misparse here for the same reason. Each runtime is self-consistent; the
files are not interchangeable, and the runner's compiler variable ids (which
this runtime deliberately does not assign, per `save.rs`) are only one of the
reasons why.

The twin harness confirms rather than contradicts this: `twin/test_save` (linked
from `twin/src/queue/save.c`, built 2026-11-29) reproduces the exact committed
72-byte fixture, and `twin/src/queue/save.c`'s transcription of
`FUN_00525b44` writes the flag count and bytes after the globals list. Both
runtimes collapse to the same zeros when all counts are zero.

`crates/gmrt/tests/msav_bytes.rs` now states that it pins the empty state
only. Closing the gap needs the flag array and the full room dump, on top of the
compiler ids the named-globals design already records as absent; that is a
save-format transcription, so the audit row is narrowed to the empty-state
claim instead of silently overstating it.

### Message boxes clear the input tables (2026-12-02)

`FUN_004e32ec` is the runner's modal message form, used by `show_message`,
`show_question`, `show_message_ext` and the DnD `action_if_question`. Every one
of those handlers calls it and then calls `FUN_00513eb8` — the very clear a room
entry performs (`FUN_00513f8c` frees the last-char string; `FUN_0051403c`
clears the last key and the three 256-entry key tables; `FUN_00514130` clears the
three-button mouse tables). A key physically held while a box is up is therefore
not held after it closes, and it is not a fresh press until released and pressed
again.

The port dispatched the dialog and kept the previous frame's held keys: a player
holding Right through a merchant's purchase confirmation kept walking after
answering it. `World::dialog_closed` now records the held keys and buttons as
stale and clears the tables, reusing the room-entry reset; the next frame neither
holds them nor derives a press edge from the still-down key.

The rest of the seam was already 1:1. `show_question` and
`action_if_question` answer `(modal result == 1)`, `show_message_ext` answers
the raw first/second/third button, and a button is visible only when its caption
is non-empty — `FUN_004535f0(button, caption != 0)` in `FUN_004e32ec`, which
is exactly the host's filtered button list. A plain `show_message`'s own return
is never read by the game (the runner leaves the result cell untouched; the port
answers 1), recorded as unobservable. The text prompt is a fifth caller: `get_string`'s handler (`FUN_005647f0`) clears the tables after its input form closes, while `get_integer`'s (`table_00564714`) does not — the port now clears there too.

Regression test: `a_closed_message_box_drops_the_keys_that_were_held`
(`crates/gmrt/tests/messages.rs`); red before the reset (`keyboard_check`
returned `1.0` after the question) and green after, including the still-down
no-press-edge and the released-then-pressed cases.

### `draw_text` starts left-aligned, and the overhead name is no exception (2026-12-03)

The runner's horizontal alignment is the global `DAT_0058f2b4`, whose image
value (`decompile/out/data.csv`) is `0x0`; `FUN_00549908` shifts the pen only
when it reads 1 (centre) or 2 (right), and `FUN_00549710` — the
`draw_set_halign` handler and the DnD font action — is its only writer. The
game's GML never calls `draw_set_halign` or `action_font`, so every text call
it makes runs at left alignment.

The port had a source-text rewrite in `run_instance_code_with_args` that
centred SCOREKEEP's overhead name (`draw_text(Monkey.x+25,Monkey.y+69,txt)`)
by injecting `draw_set_halign(1)` around it. That was a cosmetic judgement,
not the shipped frame: the runner starts the glyphs at `Monkey.x+25` and lets
the label run right. The rewrite is gone, so this call now matches every
other `draw_text` the game makes.

Regression test: `the_overhead_name_draws_left_aligned_at_the_monkey`
(`crates/gmrt/tests/builtins_verify_d.rs`); red before (`halign 1`, the label
shifted half a width left) and green after (`x = Monkey.x+25`, `halign = 0`).

### The draw alpha is a global, not event-local (2026-12-03)

`draw_set_alpha` (`FUN_00553544` → `FUN_0049c9ec`) stores a clamped double in
`DAT_0058d348`/`DAT_0058d34c`; `decompile/out/data.csv` gives the image value
`0x3ff00000_00000000` (1.0). Every draw primitive reads that double
(`FUN_0049d084`, `FUN_0049d270`, `FUN_0049ccd4`, …), and its only writer is
the setter — the runner has no frame-boundary or Draw-event reset. An event
that draws without setting alpha therefore inherits whatever the previous
event left. SCOREKEEP ends its Draw at 0.7, and the NPC shop at depth -11
(drawn after it) inherits exactly that value; the port's translucent-shop
symptom was the runner's real frame, not an artifact.

The port forced alpha back to 1.0 in `DrawList::begin` and at the start of
every `draw_instance`, so explicit draws after a translucent event rendered
opaque. Both resets are gone. The state starts at 1.0 (`State::default`, the
runner's image value) and persists across frames and events exactly like
colour/font/alignment, which were already global. The implicit instance draw
stays at its hard-coded 1.0; the game never writes `image_alpha`.

Regression tests, both red before the resets were removed:
`the_draw_alpha_persists_across_frames_like_the_runners_global` (0.25 is
still the state after the next frame) and
`a_draw_event_inherits_the_alpha_the_previous_event_left` (a Draw event that
sets 0.25 followed by one that does not — the second op carries 0.25).

### `draw_set_color` rounds before it masks (2026-12-03)

The GML handler registered as `draw_set_color` (`FUN_0055352c` in the
registry `FUN_0055760c`) calls `FUN_00403498` — the same x87
round-to-nearest-even helper the alarms and `round()` use — and only then
calls `FUN_0049c9cc`, which packs the 24-bit colour through `FUN_0049c798`.
The port's `num_arg(...) as u32` truncated instead, so `draw_set_color(0.6)`
selected channel 0 rather than 1, and a negative colour saturated to black
where the runner's 32-bit wrap masks to white.

The game's 59 textual uses pass the `c_*` constants or the map overlay's
`back_color`; the constants are integers, and no source in the dump assigns
`back_color`, so the shipped frames do not currently exercise the
fractional path. The port change is therefore latent for the game data,
but the builtin now performs the runner's coercion instead of a different
one.

Regression test: `draw_set_color_rounds_like_the_runner_before_masking`
(`crates/gmrt/tests/builtins_verify_d.rs`); red before the change (`0` vs
`1` for 0.6; `0` vs `0xFFFFFF` for -1), green after, including the
ties-to-even case (`2.5` → `2`).

### GML `draw_sprite` is opaque white too (2026-12-04)

The earlier note in `builtins.rs` said GML's `draw_sprite` kept the draw
state alpha while the DnD action did not. The decompile says both are opaque.
The GML registry entry (`FUN_0055760c`) maps `draw_sprite` to
`table_00554b10`, which calls `FUN_004a5a58` -> `FUN_004a3a38`; that function
calls `FUN_004a360c` with the constant `0xffffffff`, and `FUN_004a360c`
writes its second argument into every vertex's diffuse-colour slot
(`DAT_006c7330`, `_48`, `_60`, `_78`), never reading its third argument.
D3D's `0xffffffff` is opaque white, so the packed draw colour/alpha
(`DAT_0058d344`) never reaches the quad. The DnD action
(`table_0054e1b8` -> `FUN_004a5aa4`) is opaque for the same reason, with an
explicit 1.0 argument.

This was observable: the draw alpha is global and persists, and the map
overlay leaves 0.75 while the HUD's bar scripts leave 0.5/0.6 behind. Every
later GML sprite (`HitNum`, monster HP, pet) inherited that alpha in the
port; the runner draws all of them opaque.

Regression test: `draw_sprite_is_opaque_white_and_ignores_the_draw_state`
(`crates/gmrt/tests/builtins_verify_d.rs`), red with the old state-alpha
branch (0.25 vs 1.0) and green after. The part and stretched forms were
audited next and are also opaque (below). The Draw-alpha persistence test
(`a_draw_event_inherits_the_alpha_the_previous_event_left`) now probes with
`draw_rectangle`, since the GML sprite it used is one of the opaque paths.

### GML part and stretched sprites are opaque too (2026-12-04)

`draw_sprite_part` (`table_00554c84`) calls `FUN_004a5bf8`, which forwards
its colour and alpha straight to `FUN_004a3d84`; the table supplies the
constant `0xffffff` and the double 1.0 (the `0x3ff00000`/`0` pair), exactly
where `draw_sprite_part_ext` (`table_00554d64`) supplies the arguments at
the stack slots for `colour` and `alpha`. `draw_sprite_stretched`
(`table_00554f8c`) does the same through `FUN_004a5b34` -> `FUN_004a3ad8`;
`draw_sprite_stretched_ext` (`table_00555048`) is the form that takes the
explicit colour/alpha. A grep of the decompiled C for `DAT_0058d348` finds only the primitive
helpers (`FUN_0049c9cc`, `0049cbc0`, `0049ce34`, `0049d160`, `0049d894`,
`0049d940`) and the `draw_set_alpha` writer (`FUN_0049c9ec`); the text
loader `FUN_0049ca84` is missed because Ghidra drops its FPU load (see the
text section below), but no sprite handler reads the global or calls that
loader.

So the EXP wrapper's `draw_set_alpha(0.5)` before `draw_sprite_part` is
discarded, as is the MP bar's `draw_set_color(c_blue)`; both strips draw
with the sprite's own (baked) alpha and a white tint. The port previously
read the draw state for these two forms, which faded the EXP strip and
tinted the fill.

Regression tests (red/green against the state-alpha branch):
`draw_sprite_part_is_opaque_white_and_ignores_the_draw_state` and
`draw_sprite_stretched_is_opaque_white_and_ignores_the_draw_state` in
`crates/gmrt/tests/builtins_verify_d.rs`. `draw_sprite_part_ext` still
asserts its explicit colour/alpha.

### Reversed rectangles needed no change (2026-12-04)

`FUN_0049d270` swaps each axis when the second corner is smaller, then bumps
an integral right/bottom edge by the constant at `0x0049d428` before emitting
the quad. The port's `clip::clip_rect` already does the equivalent: it takes
`left.min(right)` / `left.max(right)` (and the same for y) and rounds both
ends before filling the inclusive range. A reversed health-bar rectangle is
therefore not dropped; it renders with the same min/max bounds the runner's
swap produces. The op-level tests keep the raw corner order, which is fine
because only `clip_rect` consumes them for rendering.

### Surface re-check: calls, events, paths (2026-12-04)

All 73 distinct call names in the GML dump are one of the 14 scripts, a port
builtin, or a false positive from the dump's multi-line `[params]` blocks
(`critchance`, `mp`, ... are variables followed by a parenthesised expression
on the next line, not calls). Outside Room (7,0), Outside View (7,40+i) and
Animation End (7,7) are dispatched; No More Health (7,9) is dispatched on
the positive-to-`<= 0` crossing. The 13 `7/8` handlers are End of Path
(GM8's `ev_end_of_path`, consistent with 40+i being Outside View), not End of
Game, and the game never assigns a path (`path_*`/`action_path` count 0), so
they are unreachable and need no dispatch.

### Text and primitives do read the draw alpha (2026-12-04)

The `DAT_0058d348` grep above needs one caveat: it only sees globals Ghidra
lifted into the C, and it misses `FUN_0049ca84`. That 28-byte function is
decompiled as `{ return; }`, but its bytes are `mov eax,[0x0058d348];
...; fld qword [esp]; ret` — it loads the draw alpha onto the x87 stack as
this ABI's hidden floating-point argument. It is called once per glyph by
`FUN_00549908`, the shared text renderer behind `draw_text`
(`table_0055430c`), `action_draw_text` (`table_0054e494`),
`action_draw_variable` (`table_0054cffc`) and `action_draw_life`
(`table_0054d294`). The glyph then runs through `FUN_005194e8` ->
`FUN_005193a8` -> `FUN_004a3d84` (sprite part) or `FUN_004a5aa4` (plain
sprite); `FUN_004a3d84` clamps the alpha against the float at `0x004a4040`
and packs `round(alpha*255)` into the vertex colour, where `FUN_004a360c`
discards its alpha argument.

Text is tinted by the draw colour and faded by the draw alpha:
`FUN_0049ca78` -> `FUN_0049c8d8(DAT_0058d344)` strips the packed high byte
(the RGB tint), and the separate FPU alpha is what fades the glyph. The
primitives are the same: `FUN_0049d270` (rectangle) uses the packed
`DAT_0058d344`, and the line/triangle/circle/polygon helpers
(`FUN_0049cbc0`, `0049ce34`, `0049d160`, `0049d894`, `0049d940`) each read
`DAT_0058d348`. The port's seven text/primitive push sites already carry
`world.draw.state.colour` and `state.alpha`, and `bgr_to_bgra` applies the
alpha in the renderer, so no change was needed. The sprite conclusions are
unaffected: no sprite handler calls `FUN_0049ca84` or reads either global.

### Tiles and background layers never read the draw state (2026-12-04)

`FUN_004befb4`, the depth-sorted draw-list builder, emits room tiles and
background layers through the sprite renderers with the constant colour
`0xffffff` and alpha 1.0 (`FUN_004a5aa4(uVar11, ..., 0xffffff, ...)` and the
`FUN_004a5a58` path), not with `DAT_0058d344`/`348`; neither global appears
in any `004be*` function. The port's `Op::Tile` has no colour/alpha fields
and `background_layers` draws the room's layers and clear colour, so this
matches; no change.

### Death and lives dispatch match the runner (2026-12-04)

Both setters store the new value before dispatching. `orphan_00520ad0`
(health) writes the double, then tests `old > 0 && new <= 0`;
`FUN_00520a3c` (lives) rounds through `FUN_00403498`, writes the int, then
tests `old > 0 && new < 1`. The DnD actions do the same (`table_0054d460`
health, `FUN_0054d198` lives/`gm_round`), keyed on the action relative flag
`*PTR_DAT_0058f93c`. `FUN_004b20d8(7,9)`/`(7,6)` reads the instance count
once and walks the global instance list in slot order, skipping the `+0x108`
destroyed flag; the port's `live().map(id).collect()` snapshot plus
`events::dispatch` per id has the same count-once, slot-order, dead-skipped
shape. The four port paths (`action_set_health`, `action_set_life(s)`, the
health and lives variable setters) and the three `health_death.rs` tests
already cover the crossing, the no-second-dispatch case and the 7/6 move, so
no change was needed.

### The draw state crosses room changes too (2026-12-04)

The frame-boundary test pinned that the runner's draw globals survive one
frame, but the port still rebuilt the next room's `World` with
`DrawList::default()`. The runner's draw globals have no room-entry or load
writer: `DAT_0058d344` is written only by `FUN_0049c9cc` (draw_set_colour,
which repacks through `FUN_0049c798`) and `FUN_0049c9ec` (draw_set_alpha),
and the font/alignment writers are the same kind of process state. A
`room_goto`, `room_restart` or `game_load` therefore inherits whatever the
outgoing room's last Draw event left; the port's fresh `World` reset colour
to white, alpha to 1.0, font 0 and left/top alignment.

`Scene::enter`/`enter_loaded` in both the desktop and mobile shells now take
the outgoing `gmrt::draw::State` and install it before Create/Room Start, and
the warp and load handovers clone it from the scene being left. The boot entry
passes `None` because a fresh boot has no outgoing state; a restart is
reachable through `action_restart_game` and is covered in the 2026-12-05
section below.

Regression test: `a_room_change_carries_the_draw_state`
(`crates/monkeystory/src/main.rs`), red against the disabled carry (white
`0xFFFFFF` vs the set `0x123456`) and green after; the mobile shell typechecks
with the same parameter.

### `file_exists` uses the name exactly as typed (2026-12-05)

The runner's `file_exists` handler (`table_00560498`) passes its argument
straight to `FUN_0040adc0`, a 33-byte `GetFileAttributesA` wrapper that
answers 1 only for an existing non-directory. It does not append `.sav`, and
the save and load handlers use the literal string too (`table_0055d0e8` ->
`FUN_004e5b10`; `FUN_0055d0c4`). The port's `find_data_file` tried `<name>`
and then `<name>.sav`, so a Load prompt for `level40` found `level40.sav`
where the runner answers 0 (and the game then never calls `game_load`). The
fallback is gone; the name is checked literally. The port still searches its
persistent data directory plus the executable/app/working directories, the
documented macOS-bundle adaptation for where saves live; that changes the
directories searched, not the name semantics.

Regression test: `a_typed_name_does_not_gain_an_extension`
(`crates/gmrt/tests/world.rs`), red against the fallback (`level40` found
`level40.sav`) and green after, including the literal `level40.sav` hit.

### `irandom` floors and always consumes a draw (2026-12-05)

The registration table `FUN_00551ee0` gives the random family, and
`table_00550680` is `irandom`. Its argument goes through `FUN_004238e8`,
whose bytes are `fistp` under a control word of `0x0F00` (truncate),
then `fcomp dword [0x42391c]` — the dword there is 0.0 — and a decrement
when the input is below zero. That is `floor`, not round: `irandom(1.7)`
draws from 0..1, and the earlier note that it "truncates instead of
rounds" was wrong. The result is `FUN_0040338c(floor + 1)`, and
`FUN_0040338c` advances the LCG before extracting bits even when the
range is zero.

The port's `.max(0.0) as u32` with a zero-range early return gave the same
value for ordinary non-negative arguments but skipped the draw for
`irandom(0)` and `irandom(0..1)`, shifting every subsequent `random`. It
also clamped negative arguments where the runner wraps through `i32`. The
port now floors, wraps the `+1`, always calls the LCG, and sign-extends
the draw through `i32` like the caller's `(double)iVar1`.

The game's 394 calls are all to `random`; no dumped source calls
`irandom`, so this is latent for the shipped frames. The rest of the
registered family (`random_range`, `irandom_range`, `random_set_seed`,
`random_get_seed`, `randomize`, `choose`) is not implemented, and no game
source references any of it; the reachable random surface remains
`random` alone.

Regression test: `irandom_consumes_a_draw_even_for_a_zero_range`
(`crates/gmrt/tests/builtins_verify_d.rs`), red when two worlds agreed
after one `irandom(0.5)`, green after the draw is consumed.

### `game_load` keeps the live random state (2026-12-05)

The room-change handover already carried `world.rng`, but the reload
handover rebuilt the room with `mkboot::world_with` and never supplied the
outgoing world's seed. A fresh `World` starts at `rng = 0`, so the first
`random` after a load restarted the sequence.

The runner does not reset it: `DAT_00589008` is written only by
`FUN_00403364` (the startup `QueryPerformanceCounter`/`GetTickCount` seed),
`FUN_004033a8` and `FUN_0040338c` (the two draw functions). The load handler
`FUN_004e5b10`, the reload entry `FUN_0053e51c` and the dump applier
`FUN_004e58c5` contain no reference to it, and the MSAV record has no RNG
field. A load therefore continues whatever LCG state the process already
had, exactly like a room change.

`Scene::enter_loaded` now takes the outgoing world's `rng` on both shells and
`enter_with` installs it before applying the dump. Regression test:
`loading_a_save_does_not_run_the_rooms_creation_code`
(`crates/monkeystory/src/main.rs`) also asserts the seed survives; red with
`left: 0` against the threaded-but-ignored parameter, green after.

### `game_restart` is a game end and keeps the draw state (2026-12-05)

The earlier draw-state note called `game_restart` unreachable. That was wrong:
`action_restart_game` has four uses in the game's scripts
(`docs/action-surface.md`), and its DnD handler `FUN_0054c314` is a 12-byte
leaf that calls `FUN_004e5824` — the same function the code-call handler
`game_restart` (`table_0055d184` -> `FUN_0055d0b8`) calls. Either route writes
`-200` into the runner's one room-state word, and the frame-top dispatchers
(`FUN_0053e810`, `FUN_0053ead6`) consume it.

The consumer is two calls: `FUN_0053e4c0` and `FUN_0053e404`. The teardown
`FUN_0053e4c0` calls `FUN_0053e270(1)`. That function dispatches Room End
(7,5), and because its argument is 1 it then dispatches **Game End (7,3)** as
well; a plain room change calls `FUN_0053e270(0)` and fires Room End only.
After the events it collects the persistent instances, and `FUN_0053e4c0`
frees every room object in the table. `FUN_0053e404` then zeroes score, sets
lives and health to their `-1` sentinel, resets the transition kind, calls
`FUN_00403364` (the startup seed function), sets `DAT_0058f190 = 0` so the
collected persistents are dropped, and reloads `room_first` through
`FUN_0053dcf8(first, 1)` — the fresh-boot path, Game Start included.

The -200 path writes none of the draw globals. `DAT_0058d344` is written only
by `FUN_0049c9cc`, `DAT_0058d348` only by `FUN_0049c9ec`, and the remaining
font/alignment writers are the same process state described above; neither
`FUN_0053e4c0` nor `FUN_0053e404` (nor the event/handler setup functions they
call) contains a write to them. A restart therefore inherits the outgoing
draw state exactly like a room change.

The port's restart branch did both things wrong: `mkboot::end_room(...,
false)` fired only Room End, and `Scene::enter(..., draw = None)` reset colour,
alpha, font and alignment to their defaults. It now goes through one
`restart_scene` helper that calls `end_room(..., true)`, drops the persistent
copies, clones the outgoing draw state and enters the room order's head with
`first_boot = true`. The mobile shell's `handover` already carried the draw
state, but its teardown now passes `first_boot` to `end_room` so a restart
fires Game End there too (`first_boot` is true only for the restart call; a
warp or load passes false).

The RNG reseed is the one part modelled by convention rather than value: the
runner calls `FUN_00403364` and seeds from `QueryPerformanceCounter`, while
the port deliberately seeds 0 at boot for determinism. A restarted fresh
World gets that same 0, so the sequence starts over as the runner's does,
without reproducing its clock value.

Regression test: `a_restart_fires_game_end_and_keeps_the_draw_state`
(`crates/monkeystory/src/main.rs`). Red one: the restart teardown did not fire
Game End (7,3) — the synthetic Game End handler's marker never appeared. With
that fixed, red two: the restarted scene's colour was `16777215` (white)
against the set `1193046`, followed by the same reset on alpha, font and
alignment. Green after the `Some(draw)` carry.

### The end of the room order ends the game (2026-12-05)

The gap-sweep table said the order walkers were no-ops at the ends. They are
not. `FUN_004e5794` (next past the last) and `FUN_004e571c` (previous before the
first) print their message and write `*0x58f604 = -400` (0xfffffe70), then
return normally. The frame dispatcher `FUN_0053e810` handles -400 at
`LAB_0053e843` exactly as it handles `game_end`'s -100: `*0x58f9fc = 0;
return;`. That clears the running flag before the rest of the frame. The frame
wrapper `FUN_0053eb88` (reached from the startup path in `FUN_00545f52`) calls
the dispatcher and then, when the flag is clear, `FUN_0053e4c0()`; that teardown
calls `FUN_0053e270(1)`, dispatching Room End (7,5) and Game End (7,3). Walking
off the end of the room order therefore ends the game. The earlier "no-op"
verdict conflated "the calling event keeps running" with "nothing happens".

The port logged the message and carried on. `room_goto_next`/`action_next_room`
and `room_goto_previous`/`action_previous_room` now set `quit` in their `None`
branch, and clear `room_change`, `restart` and `pending_load`, because the
runner's one state word is being overwritten by -400. Successful walks still
set `room_change`. The same one-word rule now orders `game_restart` and
`game_end` against each other: `game_restart` clears `quit` and `game_end`
clears `restart`, so the later call wins instead of the frame loop's fixed
restart-before-quit order.

Regression tests: `room_order_end_ends_the_game` and
`the_last_room_state_writer_wins` (`crates/gmrt/tests/save.rs`), and
`a_room_warp_past_the_last_room_ends_the_game` (`crates/gmrt/tests/actions.rs`).
Red: the walker left `quit` false (`room_goto_next must end the game like
-400`), the later `game_end` left both flags set (`the later end wins`), and the
real last room's `action_next_room` left `quit` false (`-400 ends the game`).
Green after the writes.

### The change-object object slot is rounded (2026-12-05)

The audit table said `instance_change` had 1 use and "runs no Create event",
which mixed up the builtin with the shipped call. The decoded records have
three calls, all `instance_change(...,0)`: `SolidJump` twice and
`NotSolidjump` once, the jump-through-ledge swap. With perform 0 the runner
skips Destroy and Create, which is what the shipped frames see; with the flag
set it does run them (`FUN_004e532c`).

The numeric coercion was still wrong. `FUN_0055c888` rounds the object
argument through `FUN_00403498` (`fldl [ebx+8]`, `call 0x403498`) before
`FUN_004e532c`, and takes perform from the raw second argument compared with
the 0.5 float at `0x55c8bc` (`fcomps`/`setae`). The DnD handler `FUN_0054b8d0`
rounds both: the object at `+0x08`, and the flag at `+0x20` loaded as an
integer and compared with the 0.5 float at `0x54b918` (`seta`, so
`round(flag) > 0.5`). The port truncated both object arguments with `as`; `instance_change` also
clamped a negative slot to 0 instead of the runner's nonexistent-object error,
and the DnD path treated any positive flag as true.

Both paths now round the object with `gm_round` and reject negative/missing
slots; the DnD flag is `gm_round(flag) > 0.5`. The game's DnD uses
(`Monkeypartnerstat`, `Diceroll`, `Dicerr`, `Icelightmage`) pass integral
parameters, so this is latent for shipped frames, but it is the runner's
coercion.

Regression tests: `instance_change_rounds_the_object_argument` and
`action_change_object_rounds_the_object_argument`
(`crates/gmrt/tests/builtins_verify_d.rs`). Both were red on the truncating
cast (`left: 1, right: 2` for `1.6`) and green after the round.

### `keyboard_check_*` sees vk_nokey/vk_anykey and rounds ties-even (2026-12-05)

All three table readers share the same shape. `FUN_00564cc8`
(`keyboard_check`), `table_00564d74` (`keyboard_check_pressed`) and
`table_00564e20` (`keyboard_check_released`) round the argument through
`FUN_00403498` (`fistp`, ties to even), then branch on the rounded code
*below* the range test: code 0 sets 1 and clears it if any of the 256 table
entries is nonzero (vk_nokey), code 1 sets 1 if any is nonzero (vk_anykey),
and only `-1 < code < 256` falls through to the single-entry lookup. An
out-of-range code therefore answers 0 regardless of the table.

The port's `round_key` returned a bare `u32` and folded every negative or
>= 256 code onto 0, which the handlers then read as vk_nokey: with nothing
held, `keyboard_check(-1)`, `(256)` and `(300)` all answered 1 where the
runner answers 0. It also used `f64::round()` (half away from zero) instead
of the runner's ties-to-even helper, so `36.5` selected key 37 rather than
36. `keyboard_check_pressed`/`released` never had the 0/1 branch at all.

`round_key` now returns `Option<u32>`, preserving out-of-range as a miss, and
both edge handlers run the same `vk_nokey`/`vk_anykey` table scan as
`keyboard_check`. The game's 17 pressed and 5 released calls all pass
control-binding variables (never 0/1), and every shipped key code is
integral, so these are coercion cases rather than shipped-frame differences;
they are still the runner's semantics.

Regression tests: `key_codes_are_rounded_and_out_of_range_is_nothing` (now
with an empty table), `key_codes_round_to_nearest_even`, and
`vk_nokey_and_vk_anykey_scan_the_edge_tables` (`crates/gmrt/tests/input.rs`).
Red: `keyboard_check(-1)` with nothing held answered 1, `36.5` missed key 36,
and `keyboard_check_pressed(0)` answered 0 with no keys pressed. Green after
the `Option` and the two edge-table scans.

### Mouse buttons are 1-based, with any/none scans (2026-12-05)

`table_00564f04` (`mouse_check_button`), `table_00565000` (pressed) and
`table_005650fc` (released) round the argument through `FUN_00403498`, then
branch before the button test: `-1` sets 1 and clears it if any of buttons
1..3 is set (mb_any), `0` sets 1 and clears it if any is set (mb_none), and
only 1/2/3 read `FUN_005140b8`/`d0`/`e8`. Every other rounded code answers 0.

The helpers validate `0 < button < 4` and index the three-byte tables. The
held table is `DAT_006c897c..7e`, which `FUN_00514130` clears as a 3-byte
range, and `orphan_005143e8` writes the released slot from the mouse event
number by mapping 0/1/2 to 1/2/3. So GML button 1 is the port's internal slot
0 (left), 2 is 1 (right), 3 is 2 (middle) — the same 0-based numbering both
shells send and the mouse event dispatcher uses.

The port treated the GML code as the internal slot directly and truncated it
with `as u32`. A left click (`mouse_check_button(1)`) therefore looked at the
right-button slot, `mouse_check_button(0)` never answered "none", `-1`
saturated onto 0, and fractional codes such as `2.5` truncated instead of
rounding. The handlers now map 1..3 down by one and run the any/none scans
over slots 0..2 for all three tables.

The game itself calls none of these builtins (`decompile/out/gml-surface.json`
has no `mouse_check_button*` entry); its mouse handling is event- and DnD-based.
The fix is therefore latent for shipped frames, but it is the runner's public
semantics.

Regression tests: `mouse_buttons_are_checkable` (corrected to feed slot 0 for
GML 1), `mouse_any_and_none_scan_the_button_table`,
`mouse_button_codes_round_ties_even_and_reject_out_of_range`, and
`mouse_edge_tables_use_the_runner_numbering` (`crates/gmrt/tests/input.rs`).
Red: left held missed GML 1, mb_none with nothing held answered 0, `2.5`
selected the middle slot, and pressed-left missed GML 1. Green after the
mapping and scans.

### Object arguments round in `instance_create` and `place_meeting` (2026-12-05)

`FUN_0055c7cc` calls `FUN_00403498` on `instance_create`'s object argument
before `FUN_004e523c` validates it and constructs the instance. The port
range-checked and cast the raw double, so `1.6` created object 1 instead of
2, `2.6` was accepted as object 2 instead of rounding to the missing object
3, and `2.5` happened to agree only because the cast also landed on 2.

`FUN_0055af4c` (`place_meeting`) has the same round, then resolves the two
event codes before the lookup: `-1` becomes `*(self + 4)`, the self
instance's object slot, and `-2` becomes `*(other + 4)`, the other event
instance's slot. The port truncated the argument and passed `-1`/`-2`
straight to `meeting_at`, where negatives other than `-3` select nothing.
The existing `meeting_at` object/parent/id/`-3` branches were already the
runner's; only the two event codes and the rounding were missing.

Regression tests: `instance_create_rounds_the_object_argument`,
`place_meeting_resolves_self_and_other`, and
`place_meeting_rounds_the_object_argument`
(`crates/gmrt/tests/builtins_verify_d.rs`). Red: `1.6` created object 1,
`place_meeting(-1)` answered 0 with a same-object instance present, and
`place_meeting(...,1.6)` hit object 1. Green after rounding before
validation and resolving the two event codes.

### The DnD create actions round the object before validation (2026-12-05)

`table_0054b560` (`action_create_object`) calls `FUN_00403498` on the object
argument before `FUN_004afcc4` tests whether that slot exists, and only then
creates the instance and runs its Create event. `table_0054b684`
(`action_create_object_motion`) has the same round before its own existence
test, then positions and turns the new instance. Both port handlers cast the
raw double and range-checked the cast, so `1.6` spawned object 1 instead of
2, and `2.6` was accepted as object 2 instead of rounding to the missing
object 3.

These are the game's two busiest and rarest spawn paths respectively:
1,544 `action_create_object` records and 6 `action_create_object_motion`
records. Their object parameters are resource references, which are
integral, so this is a coercion fix rather than an observed shipped-frame
difference. The unused random variant (`table_0054b7cc`) rounds each of its
four candidate objects and the chosen one too, but the game has no record of
it and the port still refuses it explicitly.

Regression tests: `action_create_object_rounds_the_object_argument` and
`action_create_object_motion_rounds_the_object_argument`
(`crates/gmrt/tests/builtins_verify_d.rs`). Red: the plain action created
object 1 for `1.6`, and the motion action created no object 2. Green after
rounding before the range check and spawn.

### The position conditions round their object arguments (2026-12-05)

`table_0054c88c` (`action_if_object`) rounds its object argument through
`FUN_00403498` and passes the result to `FUN_004e49f0`, the collision core.
`table_0054c674` (`action_if_empty`) rounds its third argument and tests the
64-bit result for zero: zero selects `FUN_004e4948` (`place_free`, solid
instances only), anything else selects `FUN_004e48b4` (`place_empty`, every
instance). Both port handlers cast the raw double, so `action_if_object(1.6)`
queried object 1 instead of 2, `action_if_object(2.6)` queried object 2 instead
of the missing object 3, and `action_if_empty(0.6)` took the solid-only branch
instead of the all-instances branch.

The game uses `action_if_object` 318 times and `action_if_empty` 6 times; both
receive resource references, so this is another coercion fix rather than an
observed shipped-frame divergence.

Regression tests: `action_if_object_rounds_the_object_argument` and
`action_if_empty_rounds_the_object_argument`
(`crates/gmrt/tests/builtins_verify_d.rs`). Red: the object condition missed
object 2 at `1.6`, and the empty condition accepted a non-solid instance at
`0.6`. Green after rounding before the lookup and branch.

### Alarm slots and sprite indices round too (2026-12-05)

`table_0054bcb4` (`action_set_alarm`) rounds both the evaluated step count and
the alarm slot through `FUN_00403498`, then `FUN_004ab35c` rejects slots outside
`0..12`. The port already rounded the step count but cast the slot, so `2.6`
wrote slot 2 instead of 3 and `-0.6` wrote slot 0 instead of rounding to -1 and
being ignored. The action appears 1,094 times in the game.

`table_0054b98c` (`action_sprite_set`) rounds its sprite argument through
`FUN_00403498` before `FUN_004e55b4` validates and assigns it. The port cast the
raw double, so `1.6` selected sprite 1. The action appears 987 times. Both
actions receive resource references, which are integral, so these are latent
coercion fixes rather than observed shipped-frame differences.

Regression tests: `set_alarm_rounds_the_slot_and_rejects_negative_slots` and
`sprite_set_rounds_the_sprite_index` (`crates/gmrt/tests/actions_verify_a.rs`).
Red: `2.6` left slot 3 untouched, and `1.6` left the sprite at 1. Green after
rounding the slot/index before the range check and assignment.

### Missing sprites and rounded sound indices (2026-12-06)

`table_0054b98c` sends the sprite to `FUN_004e55b4`, which checks
`FUN_004a636c`: a slot outside the runner's sprite table prints "Setting
instance to non-existing sprite: " and does not reach `FUN_004ab0f0`, so the
old sprite stays. The table then copies `image_speed` unconditionally, but
copies `image_index` only when the sub-image is at least the zero word at
`0x54b9d4`. The port assigned the missing index anyway and copied negative
sub-images; it now leaves `sprite_index` alone unless `world.sprites` has the
slot, writes `image_index` only for a non-negative sub-image, and always writes
the speed.

`FUN_0054baa8` (`action_sound`), `table_0054bb28` (`action_end_sound`) and
`table_0054bb90` (`action_if_sound`) all call `FUN_00403498` before
`FUN_00487354` looks the slot up. The port's shared `sound_key` cast the raw
double, so `0.6` addressed slot 0 instead of 1. It now rounds with `gm_round`;
the same lookup serves `sound_loop`, `sound_play`, `sound_stop` and
`sound_isplaying`.

Regression tests: `sprite_set_refuses_a_missing_sprite_but_still_sets_the_subimage`
and `sprite_set_keeps_the_image_index_for_a_negative_subimage`
(`crates/gmrt/tests/actions_verify_a.rs`), plus
`action_sound_rounds_its_resource_index` (`crates/gmrt/tests/audio.rs`). Red:
the missing sprite was assigned as 984, a `-1.5` sub-image replaced index 4,
and `action_sound(0.6)` played `Jump`; the expected music at slot 1 is
`HenesysBGM`. Green after the guards and the rounded lookup.

### Relative gravity and set-motion add instead of replace (2026-12-06)

`FUN_0054af68` has two branches. Absolute `action_set_gravity` writes both
instance `+0x98` (`gravity_direction`) and `+0xa0` (`gravity`). Relative
instead adds the action's direction to `+0x98` and its magnitude to `+0xa0`.
The port always replaced both, so a relative action discarded the old pull.

`FUN_004abfbc` is `action_set_motion`'s relative branch: it adds
`cos(direction) * speed` to `hspeed` and `-sin(direction) * speed` to `vspeed`,
then calls `FUN_004aade8` to refresh the stored direction and speed. Absolute
motion instead runs the direction setter and then the speed setter. The port
set the absolute vector in both cases.

Every shipped record for these actions is absolute: 289
`action_set_gravity` records and 12 `action_set_motion` records all have
`rel=false` in `mkdata --action-params`. These are latent handler differences,
not observed shipped-frame changes.

Regression tests: `relative_gravity_adds_both_fields`
(`crates/gmrt/tests/actions_verify_a.rs`) and
`relative_set_motion_adds_the_vector` (`crates/gmrt/tests/actions_verify_b.rs`).
Red: relative gravity stored 180/0.25 instead of 270/0.75, and relative motion
at direction 90 speed 5 replaced `(3, 4)` instead of adding `(0, -5)` to reach
`(3, -1)`. Green after the two branches.

### An unmarked Move-fixed pad is a no-op (2026-12-06)

`table_0054ad08` (`action_move`) validates only that the first string is nine
bytes long; a different length prints "Wrong argument to action_move()." and
returns. After that it scans the nine bytes for a `1`. If there is none it
jumps from `0x54ad5e` straight to the epilogue at `0x54ae77`, before the speed
write at `0x54ad64`. Any byte other than `1` is therefore simply unmarked.
The port instead rejected pads that had no mark, and also rejected any byte
outside `0`/`1`.

This is not just latent. One of the game's 561 `action_move` records is
`"000000000"` with speed `0`: object 805 (`MrBobtheM`), event `2/3`. The
runner leaves it as a no-op; the port returned an error and aborted the event.
The old test had encoded the error as expected behaviour and now asserts the
runner's no-op, with the direction and speed left at `33`/`2`.

Regression test: `the_direction_pad_picks_a_marked_direction`
(`crates/gmrt/tests/combat.rs`). Red before the fix (`Wrong argument to
action_move().` on the unmarked pad), green after with both values unchanged.

### Move-contact refuses to start from contact (2026-12-06)

`FUN_004e4cb8` (the body of `action_move_contact`, reached from
`FUN_0054b2e8`) computes the one-pixel step and then probes the instance's
CURRENT position with the same place-free helper every candidate uses
(`0x4e4d25` -> `0x4e4c88`; the assembly pushes `x` from `+0x50` and `y` from
`+0x58` unchanged). Only when that probe answers free and the rounded
maximum is positive does the loop begin. The probe ahead then stops the
instance before each blocked candidate. The port went straight to the first
candidate, so a caller that already overlapped a counted obstacle walked up
to `maximum` pixels out of the overlap instead of staying put.

The game has three DnD records:

| object | event | direction | maximum | against all |
|---|---|---|---|---|
| 0 Monkey | 4/834, 4/3 | `direction` | 12 | 0 |
| 35 Nubv2 | 3/0 | 270 | -1 (the runner's 1000) | 0 |
| 922 basemonster | 4/3 | 270 | 15 | 0 |

All three test solids only. The two Collision-event records fire after a
collision, but only a solid contact at that instant reaches the new probe;
Nubv2's Step-event call walks down until contact. Whether a shipped frame
starts one of these calls already inside a solid is not provable without the
frame oracle, so this is a handler-level divergence: it changes the answer
whenever the start position is blocked, and leaves every free-start call
unchanged.

Regression test: `move_contact_does_not_move_when_already_in_contact`
(`crates/gmrt/tests/actions.rs`). It places a solid to overlap the mover by
one pixel on its trailing side, so the start is blocked but the first
one-pixel step would be free. Red: the mover advanced 4 pixels (`left: 4.0`
against the start's `0.0`); green after the current-position probe, with the
mover still at its start.

### Move-point keeps the runner's component and speed guards (2026-12-06)

`FUN_004e4c48` (the body of `action_move_point`, reached from
`table_0054b000`) writes the delta through the normal field setters rather
than assigning the components: `FUN_004ab2dc` writes `hspeed` and
`FUN_004ab310` writes `vspeed`, and each calls `FUN_004aade8` only when the
new value differs. `FUN_004aade8` re-derives direction and speed, and its
both-zero branch stores direction 0 (`0x4aae4f`). `FUN_004ab2a8` then writes
the speed field only if it differs from the stored speed, and only that path
calls `FUN_004aafe0` to re-derive the components from direction and speed.

The wrapper confirms the argument order: x from `+0x08`, y from `+0x20`,
speed from `+0x38`, and the relative flag adds the instance's `+0x50`/`+0x58`
to x/y. The port instead assigned the components directly and always called
`set_speed_direction`, which produced two observable divergences:

- A move to the instance's own position zeroed both components but then read
  the stale stored heading, so the speed setter sent the instance along its
  old facing. The runner's changed-component refresh stores heading 0, then
  the speed setter moves along +x.
- When the delta's distance rounded to the already-stored speed, the runner's
  speed setter was a no-op and the raw delta components survived. The port
  re-normalised them onto the speed circle.

Five DnD records use the action, all `rel=false`:

| object | event | target x | target y | speed |
|---|---|---|---|---|
| 35 Nubv2 | 2/0 | `Monkey.x` | `Monkey.y` | 5 |
| 536 Zombfirstdie | 2/0 | `Zaspawner.x` | `Zaspawner.y` | 6 |
| 540 Ballattack | 3/1 | `Monkey.x+25` | `Monkey.y+33` | 8 |
| 792 Sbombenergy | 3/0 | `sbch.x` | `sbch.y-129` | 16 |
| 881 banachargeener | 3/0 | `banacharge.x` | `banacharge.y` | 30 |

Each targets another instance, so a zero delta or a stored-speed match would
need a frame run to prove reachable; the handler now follows both guards.

Regression tests (`crates/gmrt/tests/actions_verify_c.rs`):
`move_point_to_the_current_position_resets_the_heading` (face up, target =
self, speed 10: red `hspeed 0.0` against `10.0`) and
`move_point_keeps_raw_components_when_the_speed_is_unchanged` (delta
`(6.00005, -8)`, speed 10: red `hspeed 6.0` against `6.00005`). Green after
the refresh and speed guards.

### action_move_to: wrapper order, guarded setter, relative gate (2026-12-06)

`objdump` of `table_0054b05c` shows both branches on the runner's relative
global (`*0x58f93c`). The absolute branch pushes the CAction doubles at
+0x08/+0x0c (x) and +0x20/+0x24 (y); the relative branch pushes CAction x +
instance x (+0x50) and CAction y + instance y (+0x58). Both call
`FUN_004abf7c`, which compares the pair against +0x50/+0x58, writes x and y
only when either differs, then calls `FUN_004aa958` to rebuild the instance's
bounding box (+0xb8..+0xc4).

The port's final positions already matched: its arm assigns or adds x/y, and
`World::get` drops the frame box cache on entry, so the conditional
`FUN_004aa958` refresh is behaviourally covered by the lazy cache (an
unchanged move recomputes the same box). The guarded setter therefore needs
no arm change; writing the same pair, or not writing it, leaves the same
state.

The proven divergence was the gate on the relative global. `FUN_005295dc`
(kind 2) and `FUN_00529be4` (kind 1) write
`*0x58f93c = CAction+0x10 ? CAction+0x4c : 0`: the record's relative flag
(+0x4c) only applies when the +0x10 gate is set. `events.rs` copied
`a.relative` into `world.action_relative` in both `condition_holds` and
`call_action`, ignoring `bool16` (already carried as `action_checkbox`). A
record with relative set and the gate clear offset in the port where the
runner moved absolutely.

The game has 305 `action_move_to` records, 70 relative, 19 inside collision
events (Thunderwall and Currythunder 4/0 use `(±15, 0)`; MonkGuardin 4/786
and basemonster 4/786/4/663 use `(0, -30)` with an applies-to target). Every
one of the game's 2628 relative records also sets the gate, so no shipped
action changes meaning: the fix is executor fidelity, not a gameplay change.

Regression test: `the_relative_flag_is_gated_by_bool16`
(`crates/gmrt/tests/events.rs`). A record with `relative=true`,
`bool16=false` moves from (100, 50) to (10, 5): red `(110.0, 55.0)`; green
absolute. Flipping the gate on the same record makes it offset to (110, 55),
so the change cannot have turned the flag off. The existing `move_to` and
`move_point` tests stay green.

### action_bounce: previous-position restore, full-vector probes, precise arc (2026-12-06)

`table_0054b320` passes its two parameters to `FUN_004e4ec0` as
`precise = (arg0 >= 0.5)` and `against_all = (arg1 == 1.0)` (the wrapper's
`setae`/`sete` against the 0.5 and 1.0 floats at 0x54b35c/0x54b360).

The core probes the caller's current position first. If it collides, it
restores `xprevious`/`yprevious` through `FUN_004abf7c` and remembers that a
heading may need writing; every following probe starts from that restored
position.

Non-precise (`precise=0`) probes three positions: `(x+hspeed, y)`,
`(x, y+vspeed)` and the diagonal `(x+hspeed, y+vspeed)`. Two blocked axes
reverse both components; two free axes with a blocked diagonal reverse both;
a single blocked axis reverses only that component. Reversals go through
`FUN_004ab2dc`/`FUN_004ab310`, which refresh direction through
`FUN_004aade8`.

Precise (`precise=1`) sweeps headings in 10-degree steps around a circle of
radius `speed` (`+0x88`): 35 steps down from `round(direction/10)*10`, then
35 up. Each probe is `(x + cos(a)*speed, y - sin(a)*speed)` (the x87 pi at
0x4e5230, 10 and 180 at 0x4e5228/0x4e522c). The first free heading in each
direction ends that sweep; any collided probe sets the write flag. The new
heading is `back + forward + 180 - rounded_direction`, i.e. the reverse of the
blocked arc's midpoint; `FUN_004ab23c` writes it modulo 360 and
`FUN_004aafe0` re-derives the components with its near-integer snap.

The port probed one pixel along the sign of each component, never restored
the previous position, modelled precise as a 35-step pixel back-out, and read
`against_all` as `>= 0.5`. That missed a wall a few pixels ahead and left a
precise bounce's stored heading unchanged.

The game has 14 `action_bounce` records, 13 of them precise; the non-precise
one is LupindefBan's 4/3. They sit on Wall, WallV, LuckyBanana,
FreezingBanana, Drain, LupindefBan, SolidJump, MonkGuardin and invisiwall.

Regression tests (`crates/gmrt/tests/combat.rs`):
- `a_bounce_probes_the_full_motion_vector`: a mover two pixels short of a
  wall, `hspeed = gap+4`, precise=0. Red: hspeed stays `22.0`; green `-22.0`.
- `a_precise_bounce_restores_the_previous_position_and_reverses_the_heading`:
  overlapping wall, `xprevious` 28 pixels back, speed 0, heading 0. Red: x
  stays at `78` with heading 0; green x `50` and heading 180.

The two handmade bounce setups that predate this audit now carry
`xprevious`/`yprevious` explicitly; they had placed instances by hand and
left those fields at their creation defaults, which the runner's restore
reads.

### Sprite draws round the slot, and the two surfaces convert the frame differently (2026-12-06)

`table_0054e1b8` (`action_draw_sprite`) loads the sprite slot from
CAction+0x08 and converts it with the x87 `fistp` helper at 0x403498
(0x54e1c5), which rounds to nearest-even; the rounded slot goes through
`FUN_004a636c`, and a missing one prints "Trying to draw a non-existing
sprite." and draws nothing. The sub-image is the raw double at CAction+0x50.
When it compares below the zero at 0x54e2fc the handler takes the instance's
`image_index` (instance+0x10); either way the value then runs through
`FUN_004238e8`, which floors it (truncate, then decrement on a negative
fraction). x and y are CAction+0x20/+0x38, and instance+0x50/+0x58 is added
only when the relative global at 0x58f93c is set. The draw is
`FUN_004a5aa4` with colour 0xffffff and alpha 1.0.

The GML `draw_sprite` wrapper (0x554b10) uses the same two helpers in the
opposite frame order: it rounds the sub-image at args+0x20 with 0x403498
first (0x554b1e), tests the ROUNDED value against zero, and floors only the
`image_index` it falls back to. The `draw_sprite_ext`, `draw_sprite_part`,
`draw_sprite_part_ext` and `draw_sprite_stretched` wrappers
(0x554bac/0x554c84/0x554d64/0x554f8c) repeat that pair, including the
rounded sprite slot at +0x08. The port truncated the slot for both
spellings and passed a fractional explicit sub-image through for both; the
renderer floors it, but only after the modulo, so image_index 2.7 drew frame
2 instead of 3.

The 40 shipped `action_draw_sprite` records all pass -1, so only the slot
rounding can change a shipped DnD draw. The GML path is live:
`draw_sprite(SIR,image_index,...)`, `draw_sprite(sprite_index,image_index,
x,y)` and the HitNum/CritAtt digit drawers pass fractional `image_index`, and
the runner's rounding differs from the port's floor for every index in
[n, n+0.5). It also makes 2.6 frame 3, and -0.4 frame 0 while -0.6 falls
back to the instance frame.

Regression tests (`crates/gmrt/tests/builtins_verify_d.rs`):
- `gml_sprite_draws_round_the_sprite_and_the_subimage`: 2.4 and 2.5 -> 2,
  2.6 -> 3, -0.4 -> 0, -0.6 -> instance frame 1, slot 1.6 -> 2, and
  `draw_sprite_ext(1.6, 2.6, ...)` -> `(sprite 2, subimg 3)`. Red: subimg
  2.4 stayed 2.4 and slot 1.6 stayed 1.
- `the_dnd_draw_sprite_rounds_the_sprite_and_floors_the_subimage`:
  `action_draw_sprite(1.6, 10, 20, 1.7)` -> sprite 2, subimg 1; -1 with
  image_index 2.7 -> frame 2. Red: sprite stayed 1.

The existing wrap test and the -1 tests stay green, because integer
sub-images convert to themselves under either rule.

## Reverse-speed actions and the guarded component setters (2026-12-06)

Both reverse actions go through the runner's motion-component setters instead of writing the field directly:

- `table_0054b2b0` (`action_reverse_xdir`): `fld qword [eax+0xa8]; fchs; ... call 0x4ab2dc`.
- `FUN_0054b2cc` (`action_reverse_ydir`): `fld qword [eax+0xb0]; fchs; ... call 0x4ab310`.

Those setters are guarded writes. `FUN_004ab2dc` compares the stored double with the new one (`fld [edx+0xa8]; fcomp [ebp+8]; je 0x4ab309` at `0x4ab2e1-0x4ab2ee`; the vertical twin does the same at `0x4ab315-0x4ab322`) and only on a real change stores the value and calls `FUN_004aade8`, which refreshes the stored speed and direction. The same two setters are the VM's builtin-variable writes (`table_00524134`, `table_005241a4`) and the DnD setters (`table_0054aef8`, `FUN_0054af30`), so the guard covers `action_set_hspeed`, `action_set_vspeed` and every GML `hspeed = ...` / `vspeed = ...`.

The port's reverse arms hand-write the negation (`inst.hspeed = -inst.hspeed`). That stays faithful: a nonzero component always changes sign and the port derives `direction` from the components on read, so the refresh is invisible; a zero component becomes `-0.0`, which compares equal to `+0.0`, so the runner skips the refresh and its stored heading survives — which the direct assignment also preserves.

The divergence was in `Instance::set`, which refreshed `hspeed`/`vspeed` unconditionally. With both components zero, `FUN_004aade8`'s both-zero branch stores direction 0, so `hspeed = 0` on an already-stopped instance whose stored heading was 90 reset the heading to 0, while the runner's `fcomp; je` makes the same write a no-op. `Instance::set` now applies the same inequality guard and skips both the store and the refresh when the value is unchanged.

All 86 shipped `action_reverse_xdir` records and the one `action_reverse_ydir` record (Inventory) carry no parameters, so the handler address is the whole input.

Test: `a_same_value_speed_write_keeps_the_stored_heading` (`builtins_verify_d`). Red evidence before the guard: `direction()` answered 0 where the runner keeps 90; green after.

## The font and alignment setters round their parameters (2026-12-07)

`action_font` loads each parameter as a double and runs it through `FUN_00403498` (the x87 round-to-nearest-even helper) before calling its setter: `fld qword [ebx+0x8]; call 0x403498; call 0x5496e0; fld qword [ebx+0x20]; call 0x403498; call 0x549710` (`0x54e9fb-0x54ea14`, `ret 0xc`). The GML wrappers are the same shape — `draw_set_font` is `FUN_00554264`, `draw_set_halign` is `FUN_0055427c`, `draw_set_valign` is `FUN_00554294` (`decompile/out/builtins.csv`), each `fld qword [eax+0x8]; call 0x403498; call <setter>`.

The setters clamp, they do not truncate: `FUN_00549710` stores 0 for halign 0 and for every value other than 1 or 2, and `FUN_00549744` does the identical thing for valign (`DAT_0058f2b4`/`DAT_0058f2b8` hold the pair). Rounding happens first, so an alignment of 2.6 becomes 3 and then clamps to left.

The port cast both values with `as i32`, which truncates. `action_font(2.6, 1.6)` therefore stored font 2 and halign 1 (centre), where the runner stores font 3 and halign 2 (right); the GML `draw_set_font`/`draw_set_halign`/`draw_set_valign` arms truncated as well, and the two alignment arms skipped the setter's clamp entirely, so `draw_set_halign(3)` left halign at 3 instead of left. The font arm now rounds, and all three alignment paths share the rounded-then-clamped conversion.

`FUN_005496e0` also validates the rounded font through `FUN_0051a1d0` and falls back to -1 when the resource is not loaded. Every shipped `action_font` record names a loaded font, so the port stores the rounded slot directly; a font slot the image does not define still renders through the renderer's fallback.

Test: `the_font_and_alignment_parameters_round` (`builtins_verify_d`). Red evidence before the fix: `action_font(2.6, 1.6)` stored font 2 where the runner stores 3; green after, including the GML wrappers and the 2.6-to-3 clamp.
