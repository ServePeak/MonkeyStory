# The parity audit — every surface, and what is still not 1:1

This is the audit behind `docs/parity-plan.md`: not one bug, the full sweep of
every surface the port must match, with the evidence for each and the check
that closes it.

## What was audited

| Surface | Game's actual use | Port state | Evidence |
| --- | --- | --- | --- |
| DnD actions | 30 distinct `action_*` kinds | all registered | `grep -oE "action_[a-z_0-9]+" /tmp/gml4.txt` vs `crates/gmrt/src/builtins.rs` |
| Builtins called | 63 distinct names | all resolve; 2 were `switch`/`with` (statements, not builtins) and are in `gmvm::interp` | same grep vs the registry |
| `execute_string` | 3 uses, all `return <expr>` | implemented in `builtins.rs:875` (reached via `host.call`, not the registry) | read of the dispatch path |
| Script arguments | `argument0..15` | bound per call in `gmvm::interp::call_script` | `crates/gmvm/src/interp.rs:348` |
| `div` / `mod` | operators, not functions | `BinOp::IntDiv` / `BinOp::Mod` at parser precedence 10 | `crates/gmvm/src/parser.rs:373` |
| Colour constants | `c_aqua` … `c_yellow` | all 24 in `constants.rs` | grep |
| Key constants | `vk_alt` … `vk_up` | all 33 in `constants.rs` | grep |
| View variables | `view_xview`, `view_yview` only | all 12 view vars read+write in `world.rs:473-530` | grep |
| Builtin reads | 21 distinct (see table in the audit run) | all resolve except `room` — see below | `python` residue audit |
| Room sweep | 78 rooms, 120 frames | 78 clean, 0 failed | `--sweep=120` exit 0 |
| Save/load | `game_save("save")` ×5, `game_load("load")` ×1 | MSAV layout in `crates/gmrt/src/save.rs`, 3 tests green | `cargo test -p gmrt --test save` |
| instance_change | 1 use (NotSolidjump → SolidJump) | swaps `object_index`, runs no Create event — matches GM8 | `builtins.rs:664` |

## The gaps this audit found

### 1. `room = <value>` must warp, and the port stores a variable instead

GM8's manual: *"room — Index of the current room. You can change the room by
assigning a value to it."* The game uses it twice:

- `Undeadbanana`'s step: `room=MonkeyWood` after the quest pickup
- `YuriEW`'s step: `room=MonkeyForest`

The port's `instance_set` (`crates/gmrt/src/world.rs:1006`) has no `"room"`
case, so the assignment lands in the instance's variable map and nothing
warps. **The two quest-completion teleports silently do nothing.**

Fix: in `instance_set` (and `set_world_variable`), a bare write to `"room"`
with a value that resolves to a room index sets `world.room_change`, exactly
as `room_goto` does at `builtins.rs:163`.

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
