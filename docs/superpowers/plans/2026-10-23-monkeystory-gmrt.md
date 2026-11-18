# MonkeyStory `gmrt` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** run the game — instances with the runner's own variables, the per-frame loop in its verified order, event and action dispatch, alarms, and collision on the mask data `gmdata` already reads.

**Architecture:** one crate, `gmrt`: an `Instance` with the runner's fields, a `World` that owns the instance lists and implements `gmvm::host::Host`, and a `Frame` routine that is a direct transcription of `FUN_0053e53c`. No drawing: the draw phase's hooks are called through a `Renderer` trait so `gmgfx` can supply them later. The headless tests run the frame loop with a recording renderer and assert state dumps.

**Tech Stack:** Rust 2021, `thiserror`. Depends on `gmdata` (resources, masks) and `gmvm` (values, scripts, the builtin table).

**Spec:** `docs/superpowers/specs/2026-10-23-monkeystory-1to1-rust-port-design.md`.
**Evidence:** `decompile/notes/execution-model.md` (the frame loop, the def map, the room machine), `decompile/notes/instance-fields.md` (variable offsets via the runner's own accessors), `decompile/notes/subsystem-collision.md`.

## Global Constraints

- The frame order is the runner's, not a plausible one: pre-step motion, Begin Step (event 1 of def 3), timeline, alarm, keyboard, joystick, mouse, Step (event 0), motion and boundary events, then collision (def 4), End Step (event 2), the Draw events through the current view, the view follow, presentation through the followed view, and animation advance.
- A room change in any phase short-circuits the rest of the chain and the whole draw phase: that is the runner's instant-warp behaviour, and it is checked after every phase.
- Alarms decay and fire on the runner's schedule, clamped to 0..11.
- Collision uses the bounding box first and the sprite's mask only when the box overlaps, exactly as `FUN_004ad1a0` does; the bbox is inclusive.
- `image_index += image_speed` happens after Draw events, camera follow and presentation, and wraps at the frame count, running the Animation End event.
- Determinism: the same room, the same scripted inputs and the same seeds produce byte-identical state dumps.

## File Structure

| File | Responsibility |
| --- | --- |
| `crates/gmrt/src/instance.rs` | the instance and its runner fields |
| `crates/gmrt/src/world.rs` | instance lists, ids, `Host` for GML, object lookups |
| `crates/gmrt/src/motion.rs` | the pre-step update and the apply step |
| `crates/gmrt/src/frame.rs` | the per-frame loop, phase by phase |
| `crates/gmrt/src/events.rs` | event/action dispatch, the kind 1/5 action kinds |
| `crates/gmrt/src/alarms.rs` | decay and fire |
| `crates/gmrt/src/collision.rs` | bbox and mask tests, `place_meeting` |
| `crates/gmrt/src/render.rs` | the `Renderer` trait, the draw-hook seam |

## Task 1: The instance and its fields

**Files:** `instance.rs`; test `tests/instance.rs`.

**Interfaces:** `Instance { id: i32, object: usize, x: f64, y: f64, xprevious: f64, yprevious: f64, hspeed: f64, vspeed: f64, direction: f64, speed: f64, gravity: f64, gravity_direction: f64, friction: f64, image_index: f64, image_speed: f64, depth: f64, visible: bool, solid: bool, persistent: bool, alarms: [i32; 12], destroyed: bool, vars: BTreeMap<String, Value> }`.

- [ ] **Step 1: Write the failing tests** — a fresh instance has `x == 0`, `image_speed == 1`, twelve alarms of `-1`, and is alive; `direction`/`speed` and `hspeed`/`vspeed` agree at 0°; `alarm[12]` is out of range and refused; the field names the runner's accessors use (`x`, `y`, `hspeed`, `vspeed`, `image_index`, `image_speed`, `alarm`) all read and write.
- [ ] **Step 2: Run** — expect a compile error: no crate.
- [ ] **Step 3: Implement.** The accessor map comes from `instance-fields.md`: x +0x50, y +0x58, xprevious +0x70, yprevious +0x78, image_index +0x10, image_speed +0x18, alarms +0xd4, destroyed +0x108.
- [ ] **Step 4: Run** — expect PASS.
- [ ] **Step 5: Commit** — `gmrt: the instance`.

## Task 2: World, ids and the Host

**Files:** `world.rs`; test `tests/world.rs`.

**Interfaces:** `World { instances: Vec<Instance>, next_id: i32, objects: Vec<ObjectDef>, clock: u64 }`, `World::create(object) -> i32`, `World::destroy(id)`, `World::get(id)`, `impl Host for World`.

- [ ] **Step 1: Write the failing tests** — ids are never reused; a destroyed instance is removed from iteration but its id stays invalid; a missing instance is a typed error; `x` read through the `Host` reflects the field; an unknown user variable reads 0 and is created on write; `object_index` and `id` are readable.
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Implement.** **Step 4: Run.** **Step 5: Commit** — `gmrt: world and the GML host`.

## Task 3: Motion

**Files:** `motion.rs`; test `tests/motion.rs`.

**Interfaces:** `fn pre_step(inst: &mut Instance)`, `fn apply(inst: &mut Instance)`.

- [ ] **Step 1: Write the failing tests** — friction runs before gravity and decays speed without flipping its sign; gravity along `gravity_direction` changes `hspeed`/`vspeed`; `direction`/`speed` map to `hspeed`/`vspeed` and back; `apply` moves `x` by `hspeed` and `y` by `vspeed` and leaves `xprevious` alone; a zero-`hspeed` instance does not move.
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Implement** the motion pass (`FUN_004ac034`): friction first, then `FUN_004abfbc`'s gravity vector, after Step and before `x/y` are applied. The old plan put this in the pre-step; `FUN_0053e53c` applies it only in the post-Step motion loop. **Step 4: Run.** **Step 5: Commit** — `gmrt: motion`.

## Task 4: Events and actions

**Files:** `events.rs`; test `tests/events.rs`.

**Interfaces:** `fn dispatch(world: &mut World, id: i32, def: u32, event: u32) -> Result<(), Error>`; action kinds 1 (begin) and 5 (repeat count) handled structurally.

- [ ] **Step 1: Write the failing tests** — a Create event's actions run in order; an inherited event is the first matching event up the parent chain, not the child's and the parent's actions concatenated (`FUN_004b1e34`); a kind-1 action runs its block; a kind-5 action repeats its body the count its expression gives; a condition is selected by CAction+0x11 (`bool20`), not by its name; a Not checkbox (`negate`) inverts per applies-to target; an action name the registry does not know is a typed error naming the action; the action dispatch passes `call_type = 6`.
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Implement.** **Step 4: Run.** **Step 5: Commit** — `gmrt: event and action dispatch`.

## Task 5: The frame

**Files:** `frame.rs`, `render.rs`; test `tests/frame.rs`.

**Interfaces:** `fn frame(world: &mut World, renderer: &mut dyn Renderer) -> Result<(), Error>`; `trait Renderer { fn begin(&mut self, ...); fn draw(&mut self, ...); fn end(&mut self, ...); }`.

- [ ] **Step 1: Write the failing tests** — with a recording renderer, one frame runs: pre-step snapshot, Begin Step, alarm/keyboard/mouse phases, Step, friction/gravity and motion, boundary events, collision, End Step, then the Draw events; they read the camera from before this frame's follow; the view follows after the Draw events and the list is presented through the followed camera; `image_index` advances by `image_speed` after presentation, not during the Draw events; a `room_goto` in Begin Step skips the remaining phases and the whole draw phase.
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Implement** as a literal transcription of `FUN_0053e53c`, with the `state == -1` short-circuit after every phase. **Step 4: Run.** **Step 5: Commit** — `gmrt: the frame loop`.

## Task 6: Alarms

**Files:** `alarms.rs`; test `tests/alarms.rs`.

- [ ] **Step 1: Write the failing tests** — an alarm set to 3 fires on the third alarm phase, not the fourth; setting it to 0 does not fire until assigned again; setting it to −1 disables it; twelve alarms only; the alarm event body runs with `self` bound to its instance.
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Implement** per `FUN_0053a7dc`. **Step 4: Run.** **Step 5: Commit** — `gmrt: alarms`.

## Task 7: Collision

**Files:** `collision.rs`; test `tests/collision.rs`.

- [ ] **Step 1: Write the failing tests** — two overlapping boxes collide; boxes that touch on an edge collide (inclusive bounds); a mask index selects which instance's mask is used; two masks whose boxes overlap but whose opaque pixels do not, do not collide; a sprite with no mask falls back to its bounding box; a destroyed instance is not collided with.
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Implement** per `FUN_004ad1a0` and the mask format `gmdata` reads. **Step 4: Run.** **Step 5: Commit** — `gmrt: collision`.

## Task 8: A headless scene

**Files:** test `tests/scene.rs`.

- [ ] **Step 1: Write the failing test** — load a real room's instances from `gmdata` (Monkey Cage), create the world from them, run ten frames with a scripted input log and a recording renderer, and assert a state dump: instance count, the player's `x`/`y` after each frame, the renderer's draw order. Run it twice and require identical dumps.
- [ ] **Step 2: Run** — expect FAIL. **Step 3: Fix** whatever the real data exposes. **Step 4: Run.** **Step 5: Commit** — `gmrt: a headless scene`.

## Review Focus

- The `state == -1` check after every phase: one missing check makes a warp run a half-frame. Pinned in Task 5.
- `image_index` advances after Draw events, camera follow and presentation, not in Step: the wrong phase makes animation run at the wrong rate. Pinned in Task 5.
- Alarms fire on the decrement that reaches their value, not the next one. Pinned in Task 6.
- Bounding boxes are inclusive at both edges. Pinned in Task 7.
- An inherited event is the FIRST match up the parent chain; it does not run the child's and the parent's actions together. Pinned in Task 4.
