//! The builtins the runtime implements itself, reached through the GML host.
//!
//! Each plan adds what its tests exercise; everything else is an explicit error
//! carrying the name, never a silent zero.

use crate::events::dispatch;
use crate::instance::Instance;
use crate::world::World;
use gmvm::error::Error;
use gmvm::value::Value;

/// Set an instance's position and sync the previous-position fields, as the
/// runner does when it creates an instance: `xprevious`/`yprevious` follow
/// the assigned position (the runner initializes them at creation), so a
/// same-frame solid collision reverts to where the instance actually is and
/// never to an uninitialized (0,0).
fn place(inst: &mut Instance, x: f64, y: f64) {
    inst.x = x;
    inst.y = y;
    inst.xprevious = x;
    inst.yprevious = y;
    inst.xstart = x;
    inst.ystart = y;
}

/// Copy the state `instance_change`/`action_change_object` carries from the
/// old instance to its replacement, following `FUN_004ab670`.
///
/// The runner copies the whole CInstance and then sets the new object (and its
/// sprite, depth and object-defined flags) over it. So position, motion,
/// animation phase, alarms and user variables move across, while
/// `sprite_index`, `depth`, `visible`, `solid` and `persistent` come from the
/// new object's definition.
fn carry_instance_state(old: &Instance, fresh: &mut Instance) {
    fresh.x = old.x;
    fresh.y = old.y;
    fresh.xstart = old.xstart;
    fresh.ystart = old.ystart;
    fresh.xprevious = old.xprevious;
    fresh.yprevious = old.yprevious;
    fresh.hspeed = old.hspeed;
    fresh.vspeed = old.vspeed;
    fresh.last_direction = old.last_direction;
    fresh.gravity = old.gravity;
    fresh.gravity_direction = old.gravity_direction;
    fresh.friction = old.friction;
    fresh.image_index = old.image_index;
    fresh.image_speed = old.image_speed;
    fresh.image_xscale = old.image_xscale;
    fresh.image_yscale = old.image_yscale;
    fresh.angle = old.angle;
    // Depth is NOT carried: FUN_004ab670 copies the old fields, then
    // FUN_004ab144 overwrites the depth (and sprite/visible/solid) from the
    // NEW object. create() already seeded those; carrying the old depth
    // would leave a changed object at the old object's layer.
    fresh.alarms = old.alarms;
    fresh.vars = old.vars.clone();
}

/// Whether the runtime implements a name at all. The dispatcher is asked with a
/// throwaway world and no arguments: only its own "not implemented" answer means
/// no, every other error (a missing instance, a bad index) still proves that the
/// name is handled here. This is what the surface test walks the game's own
/// action list through.
pub fn implements(name: &str) -> bool {
    let mut world = World::default();
    match call(&mut world, name, &[]) {
        Err(Error::Message(m)) => !m.contains("is not implemented in the runtime yet"),
        _ => true,
    }
}

pub fn call(world: &mut World, name: &str, args: &[Value]) -> Result<Value, Error> {
    match name {
        // Destroy the calling instance. The runner's handler
        // (`table_0054b91c`) calls `FUN_004b20b0(inst, inst, 1, 0)` before it
        // marks the instance dead: group 1 is Destroy, so the DnD "destroy"
        // action runs the object's Destroy event exactly like
        // `instance_destroy`. The old port only cleared the alive byte, so
        // every one of this game's 1,540 `action_kill_object` calls skipped
        // its loot/death/effect chain.
        "action_kill_object" => {
            let id = world.self_id;
            dispatch(world, id, 1, 0)?;
            world.destroy(id);
            Ok(Value::Real(0.0))
        }
        // Create an instance of the object named by the first argument, at the
        // second and third (defaulting to the caller's position).
        "action_create_object" => {
            if crate::debug::flags().trace_create {
                let oname = world.objects.get(world.get_ref(world.self_id).map(|r| r.object).unwrap_or(usize::MAX)).map(|o| o.name.clone()).unwrap_or_default();
                eprintln!("dnd-create: object {} (self {} = {} at {:?}) event {}/{} rel={} args={:?}", args.first().and_then(num).unwrap_or(-1.0), world.self_id, oname, world.get_ref(world.self_id).map(|p| (p.x, p.y)).unwrap_or((f64::NAN, f64::NAN)), world.current_event.0, world.current_event.1, world.action_relative, args);
            }
            let object = args.first().and_then(num).unwrap_or(0.0);
            if object < 0.0 || object as usize >= world.objects.len() {
                return Err(Error::Message(leak(format!(
                    "Creating instance for non-existing object: {object}"
                ))));
            }
            let object = object as usize;
            let (x, y) = (args.get(1).and_then(num), args.get(2).and_then(num));
            let parent = world.self_id;
            let (px, py) = world
                .get_ref(parent)
                .map(|p| (p.x, p.y))
                .unwrap_or((0.0, 0.0));
            let relative = world.action_relative && !world.action_param_resource;
            let id = world.create_from(object, parent);
            let inst = world.get(id)?;
            inst.x = match x {
                Some(v) if relative => px + v,
                Some(v) => v,
                None => px,
            };
            let nx = match x {
                Some(v) if relative => px + v,
                Some(v) => v,
                None => px,
            };
            let ny = match y {
                Some(v) if relative => py + v,
                Some(v) => v,
                None => py,
            };
            place(inst, nx, ny);
            // GM runs the Create event before the action returns.
            if crate::debug::flags().trace_create {
                eprintln!("  create pos: rel={relative} px=({px},{py}) x={x:?} y={y:?} -> inst=({},{})", inst.x, inst.y);
            }
            world.dispatch_event(id, 0, 0)?;
            // The alarm that opens Stats creates it at `mouse_x, mouse_y`
            // (object 0's Alarm 6). Its drag handle, however, starts at the
            // room's fixed `Monkey.xper/yper` default and overwrites that
            // position on its first Step, so the window always jumped back to
            // 200,200. Seed the handle's remembered view position from the
            // place the data actually created the window, so it opens under
            // the cursor like Inventory and the skill tables do.
            let is_stats = world
                .objects
                .get(object)
                .map(|o| o.name == "Stats")
                .unwrap_or(false);
            if is_stats {
                let (sx, sy) = world
                    .get_ref(id)
                    .map(|i| (i.x, i.y))
                    .unwrap_or((nx, ny));
                let (vx, vy) = world
                    .views
                    .list
                    .first()
                    .map(|v| (v.xview as f64, v.yview as f64))
                    .unwrap_or((0.0, 0.0));
                let monkey = world.live().find(|i| i.object == 0).map(|i| i.id);
                if let Some(monkey) = monkey {
                    if let Ok(m) = world.get(monkey) {
                        m.vars.insert("xper".into(), Value::Real(sx - vx));
                        m.vars.insert("yper".into(), Value::Real(sy - vy));
                    }
                }
            }
            // Some spawner markers sit a few pixels inside the platform. The
            // actor they create inherits that overlap and its collision event
            // reverses hspeed every frame (the reported "stuck, spinning"
            // enemy). Correct only the spawn, not later movement.
            world.settle_spawned_actor(id);
            if crate::debug::flags().trace_create {
                let after = world.get_ref(id).map(|p| (p.x, p.y)).unwrap_or((f64::NAN, f64::NAN));
                eprintln!("  create AFTER event: ({}, {})", after.0, after.1);
            }
            Ok(Value::Real(id as f64))
        }
        "action_set_alarm" => {
            // The DnD action's parameters are (steps, alarm number): the record
            // for the Play button is ["15", "0"].
            let value = args.first().and_then(num).unwrap_or(0.0) as i32;
            let slot = args.get(1).and_then(num).unwrap_or(-1.0) as i64;
            if crate::debug::flags().trace_create {
                let oname = world.objects.get(world.get_ref(world.self_id).map(|r| r.object).unwrap_or(usize::MAX)).map(|o| o.name.clone()).unwrap_or_default();
                eprintln!("set-alarm: self {} ({}) slot {} steps {} from event {}/{}", world.self_id, oname, slot, value, world.current_event.0, world.current_event.1);
            }
            let id = world.self_id;
            if let Ok(inst) = world.get(id) {
                if (0..12).contains(&slot) {
                    inst.set_alarm(slot as usize, value);
                }
            }
            Ok(Value::Real(0.0))
        }
        // Conditions: read the variable, compare, answer 1 or 0.
        // Comparison codes for these are the runner's own (0x0054cd2c,
        // 0x0054c7e0): 0 equal, 1 left < right, 2 right < left.
        "action_if_variable" => {
            let lhs = num_arg(args, 0);
            let rhs = num_arg(args, 1);
            let op = num_arg(args, 2) as i64;
            Ok(Value::Real(if action_compare(lhs, op, rhs) { 1.0 } else { 0.0 }))
        }
        // `action_if_number`: the first parameter is an object, and the action
        // compares how many instances of it are alive (0x0054c7e0 ->
        // 0x004e40f0, which counts instances; -3 counts every instance).
        "action_if_number" => {
            // FUN_0054c7e0: op 1 is `count < value`, op 2 is
            // `value < count`, and anything else is equality. Op 2 is not a
            // menu toggle: Banana's Create checks object 587 (Ilbanstatus)
            // this way before consuming an Ilban upgrade. Reading op 2 as
            // equality made every banana take the upgrade path even when
            // the player owned no Ilban bananas, setting the Ilban sprite
            // and driving Monkey.ilbans negative.
            let object = num_arg(args, 0) as i32;
            let value = num_arg(args, 1);
            let op = num_arg(args, 2) as i64;
            // FUN_004e40f0 handles -3 ("all") as every live instance; any
            // other negative value is not an object and its object list is
            // empty. Only `instance_number` gives -1/-2 their self/other
            // meaning. The old branch counted every instance for every
            // negative, so a query for -1 or -2 answered the room total.
            let count = if object == -3 {
                world.count() as f64
            } else if object < 0 {
                0.0
            } else {
                world.of_object(object as usize).len() as f64
            };
            let truth = match op {
                1 => count < value,
                2 => value < count,
                _ => count == value,
            };
            Ok(Value::Real(if truth { 1.0 } else { 0.0 }))
        }
        "action_if" => {
            // `0x54c7c8`: the DnD "if variable" record carries the variable
            // and the value it is compared with. Its every use in the game is
            // `if hspeed = 0` (the collision handlers choose a standing sprite
            // when a reverse left the monster stopped). Reading the first
            // parameter alone as a truthiness test made every moving monster
            // take the standing branch, so a monster that reversed to walk
            // left kept its right-facing sprite. A one-argument record still
            // means "non-zero", which keeps the action's expression form.
            let v = num_arg(args, 0);
            let truth = if args.len() > 1 { v == num_arg(args, 1) } else { v != 0.0 };
            Ok(Value::Real(if truth { 1.0 } else { 0.0 }))
        }
        "action_if_dice" => {
            // `table_0054c9bc`: the parameter is a "one in N" divisor, not a
            // number of dice. A chance of 1 (or less) is certain; otherwise the
            // runner rolls `random(chance * 1000)` — `flds 1000.0; fmull arg0` —
            // and succeeds when the roll is 1000 or less, which is a probability
            // of about 1/chance. The scale goes through the runner's x87
            // round (FUN_00403498), not a truncation: `100/Monkey.avoid` is
            // often fractional.
            let chance = num_arg(args, 0);
            let answer = if chance <= 1.0 {
                true
            } else {
                let scale = gm_round(chance * 1000.0) as u32;
                scale > 0 && world.random(scale) <= 1000
            };
            Ok(Value::Real(if answer { 1.0 } else { 0.0 }))
        }
        // The rest of the condition family reads a named instance variable.
        "action_if_life" | "action_if_lives" | "action_if_score" => {
            let op = num_arg(args, 1) as i64;
            let value = num_arg(args, 0);
            let current = if name.contains("life") { world.lives } else { world.score };
            return Ok(Value::Real(if compare(current, op, value) { 1.0 } else { 0.0 }));
        }
        "action_set_life" | "action_set_lives" => {
            // FUN_0054d198: round the argument, add it when the action is
            // relative, then — only on the crossing from a positive life count
            // down to zero or less — dispatch No More Lives (7,6) to every live
            // instance. Without that dispatch a dead player stayed in the room
            // with `lives = 0`, which is exactly the condition `draw.bars` uses
            // to spawn the anticheat splash.
            let value = gm_round(num_arg(args, 0));
            let old = world.lives;
            world.lives = if world.action_relative { old + value } else { value };
            if old > 0.0 && world.lives < 1.0 {
                let ids: Vec<i32> = world.live().map(|i| i.id).collect();
                for id in ids {
                    crate::events::dispatch(world, id, 7, 6)?;
                }
            }
            Ok(Value::Real(0.0))
        }
        "action_restart_game" | "game_restart" => {
            world.restart = true;
            Ok(Value::Real(0.0))
        }
        "action_end_game" | "game_end" => {
            // The runner sets the quit flag the main loop watches; the binary
            // reads `world.quit` and closes.
            world.quit = true;
            Ok(Value::Real(0.0))
        }
        // A 3D surface action: nothing to do in a 2D port.
        "action_surface" => Ok(Value::Real(0.0)),
        "action_if_health" => {
            // `FUN_0054d4e8` reads the health global (0x0058d49c) and compares it
            // with the value under the operator in the second parameter.
            let value = num_arg(args, 0);
            let op = num_arg(args, 1) as i64;
            Ok(Value::Real(if compare(world.health, op, value) { 1.0 } else { 0.0 }))
        }
        "action_if_object" => {
            // `action_if_object(object, x, y)`: the runner's
            // LAB_0054c88c rounds arg0 as the object, adds the caller's
            // position to arg1/arg2 when the action is relative, and calls
            // the place_meeting core (the precise mask test).
            let object = num_arg(args, 0) as i32;
            let mut x = num_arg(args, 1);
            let mut y = num_arg(args, 2);
            let me = world.self_id;
            if world.action_relative {
                if let Some(inst) = world.get_ref(me) {
                    x += inst.x;
                    y += inst.y;
                }
            }
            Ok(Value::Real(if world.meeting_at(me, x, y, object) { 1.0 } else { 0.0 }))
        }
        "action_if_empty" => {
            // `action_if_empty(x, y, object)`: the runner's
            // LAB_0054c674 calls place_free when the object argument is 0
            // (no solid instance at the position) and place_empty otherwise
            // (no instance of that object at the position). The old
            // "does the object have zero live instances" reading made every
            // ledge/ground check meaningless.
            let mut x = num_arg(args, 0);
            let mut y = num_arg(args, 1);
            let object = num_arg(args, 2) as i32;
            let me = world.self_id;
            if world.action_relative {
                if let Some(inst) = world.get_ref(me) {
                    x += inst.x;
                    y += inst.y;
                }
            }
            // The runner branches only on zero/non-zero: object 0 is
            // `place_free` (solid instances only), any other value is
            // `place_empty` (ALL instances). It does not filter place_empty by
            // the object index; the graph's old build did, so a probe against
            // WallV missed every other object.
            let empty = if object == 0 {
                world.place_free_at(me, x, y)
            } else {
                world.place_empty_at(me, x, y)
            };
            Ok(Value::Real(if empty { 1.0 } else { 0.0 }))
        }
        // A room change: the frame loop notices after the current phase and
        // skips the rest of the frame.
        "room_goto" | "room_restart" => {
            // room_restart (table_0055d098) passes the *current* room index to
            // FUN_004e5668. Treating it as room 0 restarts the title instead
            // of the room the event runs in.
            let target = if name == "room_restart" {
                world.current_room.unwrap_or(0) as f64
            } else {
                args.first().and_then(num).unwrap_or(0.0)
            };
            world.room_change = Some(target as i32);
            Ok(Value::Real(0.0))
        }
        // `FUN_004e5794` / `FUN_004e571c`: walk the room order. At its end the
        // runner prints its message and latches the error state instead of
        // warping, which the port reports as the error it is.
        "room_goto_next" | "action_next_room" => {
            let current = world.current_room.unwrap_or(0);
            match world.room_next(current) {
                Some(next) => world.room_change = Some(next),
                None => {
                    return Err(Error::Message(leak(
                        "Moving to next room after the last room.".to_string(),
                    )))
                }
            }
            Ok(Value::Real(0.0))
        }
        "room_goto_previous" => {
            let current = world.current_room.unwrap_or(0);
            match world.room_previous(current) {
                Some(previous) => world.room_change = Some(previous),
                None => {
                    return Err(Error::Message(leak(
                        "Moving to previous room before the first room.".to_string(),
                    )))
                }
            }
            Ok(Value::Real(0.0))
        }
        // The four readers, all defined on the room order (`FUN_004b0e78`
        // room_first, `FUN_004b0e80` room_last, `FUN_004b0e90`/`e0c4` the
        // neighbours). `room_next`/`room_previous` return -1 at the ends.
        "room_first" => Ok(Value::Real(world.room_first().map(|r| r as f64).unwrap_or(-1.0))),
        "room_last" => Ok(Value::Real(world.room_last().map(|r| r as f64).unwrap_or(-1.0))),
        "room_next" => {
            let room = num_arg(args, 0) as i32;
            Ok(Value::Real(match world.room_next(room) {
                Some(next) => next as f64,
                None => -1.0,
            }))
        }
        "room_previous" => {
            let room = num_arg(args, 0) as i32;
            Ok(Value::Real(match world.room_position(room) {
                Some(0) | None => -1.0,
                Some(_) => world.room_previous(room).map(|r| r as f64).unwrap_or(-1.0),
            }))
        }
        // Setters: the common shape action_set_X writes X on the caller.
        "action_set_gravity" => {
            // `action_set_gravity(direction, gravity)`: the first parameter is
            // the direction, the second the magnitude. Setting only `gravity`
            // made the Monkey's own `action_set_gravity(270, 0.5)` store 270,
            // so gravity pulled at 270 px/step and the terminal-speed clamp
            // snapped every fall to 12 px/frame — the landing overshot the
            // platform and the collision handler slid the player sideways.
            let direction = num_arg(args, 0);
            let gravity = num_arg(args, 1);
            let id = world.self_id;
            if let Ok(inst) = world.get(id) {
                inst.gravity_direction = direction;
                inst.gravity = gravity;
            }
            Ok(Value::Real(0.0))
        }
        "action_set_hspeed" => set_field(world, "hspeed", num_arg(args, 0)),
        "action_set_vspeed" => set_field(world, "vspeed", num_arg(args, 0)),
        "action_set_friction" => set_field(world, "friction", num_arg(args, 0)),
        "action_set_depth" => set_field(world, "depth", num_arg(args, 0)),
        "action_set_visible" => set_field(world, "visible", num_arg(args, 0)),
        "action_set_sprite" | "action_sprite_set" => {
            // sprite index, sub-image and speed
            let sprite = num_arg(args, 0) as i32;
            let id = world.self_id;
            if let Ok(inst) = world.get(id) {
                inst.sprite_index = sprite;
                inst.image_index = num_arg(args, 1);
                inst.image_speed = num_arg(args, 2);
            }
            Ok(Value::Real(0.0))
        }
        // `action_set_health` / `_score` / `_life` write the runner's globals,
        // and the record's relative flag makes them adds: a monster's damage is
        // `action_set_health("-Monkey.damagetaken", relative)` and a potion is
        // `action_set_health("50", relative)`, while a respawn is
        // `action_set_health("1000", relative)` — which reads as "add 1000", and
        // is how the runner's own handler does it (`0054cf28`).
        "action_set_health" => {
            // table_0054d460: apply absolute/relative health, then, only when
            // a positive health crosses to zero or below, dispatch No More
            // Health (7,9) to every live instance. Monkey's own 7/9 is what
            // moves him to the death room and runs the death chain; without
            // it the player stayed in the room at 0 HP forever.
            let value = num_arg(args, 0);
            let old = world.health;
            world.health = if world.action_relative { old + value } else { value };
            if old > 0.0 && world.health <= 0.0 {
                let ids: Vec<i32> = world.live().map(|i| i.id).collect();
                for id in ids {
                    crate::events::dispatch(world, id, 7, 9)?;
                }
            }
            Ok(Value::Real(0.0))
        }
        "action_set_score" => {
            // table_0054cf28 rounds the argument through FUN_00403498 before
            // writing the runner's integer score. An unrounded score then made
            // `action_if_score`'s int cast disagree with the port's double
            // compare, so a fractional add could satisfy the wrong branch.
            let value = gm_round(num_arg(args, 0));
            world.score = if world.action_relative { world.score + value } else { value };
            Ok(Value::Real(0.0))
        }
        // Motion: absolute or relative to the caller's position.
        "action_move_to" => {
            // CAction+0x4c: relative moves are offsets from the caller's
            // position. The walking events use ("4+(spdb/5)", "0") with the
            // flag set.
            let relative = world.action_relative && !world.action_param_resource;
            let id = world.self_id;
            if let Ok(inst) = world.get(id) {
                let (x, y) = (num_arg(args, 0), num_arg(args, 1));
                if relative {
                    inst.x += x;
                    inst.y += y;
                } else {
                    inst.x = x;
                    inst.y = y;
                }
            }
            Ok(Value::Real(0.0))
        }
        "action_move" => {
            // `FUN_0054ad08` ("Move fixed"): the first parameter is the editor's
            // nine-character direction pad, the second the speed. The runner
            // sets the speed, then picks one of the marked directions *at
            // random* — it re-rolls `random(9)` until it lands on a `1` — which
            // is how the game's wandering monsters move: `000101000` marks left
            // and right, and each call goes one way or the other.
            let pad = match args.first() {
                Some(Value::Str(s)) => s.to_string(),
                _ => return Err(Error::Message(leak(WRONG_MOVE_ARGUMENT.to_string()))),
            };
            let marked = direction_pad(&pad)
                .ok_or_else(|| Error::Message(leak(WRONG_MOVE_ARGUMENT.to_string())))?;
            // A pad with no `1` on it is the runner's own error: it checks for
            // one before it looks at anything else.
            if pad_marks(&pad).is_empty() {
                return Err(Error::Message(leak(WRONG_MOVE_ARGUMENT.to_string())));
            }
            let speed = num_arg(args, 1);
            // The runner re-rolls until it lands on a marked position; the marks
            // are known, so the loop is bounded by them.
            let marks = pad_marks(&pad);
            let mut pick = marks.first().copied().unwrap_or(1) - 1;
            for _ in 0..64 {
                let roll = world.random(9) as usize;
                if marks.contains(&(roll + 1)) {
                    pick = roll;
                    break;
                }
            }
            let id = world.self_id;
            let relative = world.action_relative;
            if let Ok(inst) = world.get(id) {
                let speed = if relative { inst.speed() + speed } else { speed };
                match marked.get(pick).copied().flatten() {
                    // The centre of the pad is the runner's stop case: it clears
                    // both the direction and the speed.
                    None => inst.set_speed_direction(0.0, 0.0),
                    Some(angle) => inst.set_speed_direction(speed, angle),
                }
            }
            Ok(Value::Real(0.0))
        }
        "action_move_point" => {
            // Move towards a point at a speed. The handler (0x0054b000 ->
            // 0x004e4c48) sets hspeed/vspeed to the delta to the point, then
            // sets speed, which re-derives both from the direction it just
            // computed: the instance faces the point and moves at the speed.
            let relative = world.action_relative;
            let (mut x, mut y) = (num_arg(args, 0), num_arg(args, 1));
            let speed = num_arg(args, 2);
            let id = world.self_id;
            if let Ok(inst) = world.get(id) {
                if relative {
                    x += inst.x;
                    y += inst.y;
                }
                inst.hspeed = x - inst.x;
                inst.vspeed = y - inst.y;
                let direction = inst.direction();
                inst.set_speed_direction(speed, direction);
            }
            Ok(Value::Real(0.0))
        }
        "action_set_motion" => {
            let id = world.self_id;
            if let Ok(inst) = world.get(id) {
                inst.set_speed_direction(num_arg(args, 1), num_arg(args, 0));
            }
            Ok(Value::Real(0.0))
        }
        "action_reverse_xdir" => {
            let id = world.self_id;
            if let Ok(inst) = world.get(id) {
                inst.hspeed = -inst.hspeed;
            }
            Ok(Value::Real(0.0))
        }
        "action_reverse_ydir" => {
            let id = world.self_id;
            if let Ok(inst) = world.get(id) {
                inst.vspeed = -inst.vspeed;
            }
            Ok(Value::Real(0.0))
        }
        "action_bounce" => {
            // `0x54b320 -> 0x004e4ec0`: the FIRST parameter is "precise" and
            // the SECOND is "against all objects". In the runner's handler
            // `param_2` (precise) chooses the 35-step back-out branch, and
            // `param_3` (against all) picks place_free (solid only) versus
            // place_empty (all instances). The old build had the two swapped:
            // every `action_bounce(1,0)` in this game bounced off non-solid
            // objects and never used the solid-only path the author selected.
            let precise = num_arg(args, 0) >= 0.5;
            let against_all = num_arg(args, 1) >= 0.5;
            let id = world.self_id;
            let (hs, vs) = match world.get_ref(id) {
                Some(inst) => (inst.hspeed, inst.vspeed),
                None => return Ok(Value::Real(0.0)),
            };
            // `signum` would answer 1 for a zero, and a still axis must stay
            // still: the bounce only steps along the axes it is moving on.
            let sign = |v: f64| if v > 0.0 { 1.0 } else if v < 0.0 { -1.0 } else { 0.0 };
            let (sx, sy) = (sign(hs), sign(vs));
            if precise {
                for _ in 0..35 {
                    let (x, y) = match world.get_ref(id) {
                        Some(inst) => (inst.x, inst.y),
                        None => return Ok(Value::Real(0.0)),
                    };
                    if !world.collides_at(id, x, y, against_all) {
                        break;
                    }
                    if let Ok(inst) = world.get(id) {
                        inst.x = x - sx;
                        inst.y = y - sy;
                    }
                }
            }
            let (x, y) = match world.get_ref(id) {
                Some(inst) => (inst.x, inst.y),
                None => return Ok(Value::Real(0.0)),
            };
            let blocked_h = sx != 0.0 && world.collides_at(id, x + sx, y, against_all);
            let blocked_v = sy != 0.0 && world.collides_at(id, x, y + sy, against_all);
            if let Ok(inst) = world.get(id) {
                match (blocked_h, blocked_v) {
                    (true, false) => inst.hspeed = -hs,
                    (false, true) => inst.vspeed = -vs,
                    (true, true) => {
                        inst.hspeed = -hs;
                        inst.vspeed = -vs;
                    }
                    // The precise probe found nothing on either axis (for
                    // example a non-solid instance when the second parameter
                    // is 0): a bounce is not a "reverse everything" action.
                    (false, false) => {}
                }
            }
            Ok(Value::Real(0.0))
        }
        "action_another_room" => {
            let r = num_arg(args, 0);
            world.room_change = Some(r as i32);
            Ok(Value::Real(0.0))
        }
        "action_previous_room" => {
            // `FUN_004e571c`: the room before this one in the room order.
            let current = world.current_room.unwrap_or(0);
            match world.room_previous(current) {
                Some(previous) => world.room_change = Some(previous),
                None => {
                    return Err(Error::Message(leak(
                        "Moving to previous room before the first room.".to_string(),
                    )))
                }
            }
            Ok(Value::Real(0.0))
        }
        // `action_if_next_room` (0x0054bc80): the result is
        // `room_last != current_room_index`, so it is false in the last room.
        "action_if_next_room" => {
            let here = world.current_room.unwrap_or(0);
            let answer = world.room_last().map(|last| last != here).unwrap_or(false);
            Ok(Value::Real(if answer { 1.0 } else { 0.0 }))
        }
        // `action_if_sound` (0x0054bb90 -> 0x00487354 handle, 0x00485c90 the
        // playing test): is the sound with this index playing right now.
        "action_if_sound" => {
            let playing = sound_key(world, args, 0)
                .map(|name| world.audio.is_playing(&name))
                .unwrap_or(false);
            Ok(Value::Real(if playing { 1.0 } else { 0.0 }))
        }
        // `action_if_question` (0x0054c918): a yes/no dialog, and the result is
        // whether the player chose the first button. It goes through the same
        // host as `show_question`, so a player decides it and a headless run
        // answers yes.
        "action_if_question" => {
            let text = str_arg(args, 0);
            let answer = world.messages.ask(&crate::message::Message::question(text));
            Ok(Value::Real(if answer.button == 1 { 1.0 } else { 0.0 }))
        }
        // `action_set_caption` (0x0054d860): three (show, caption) pairs, in the
        // order the data stores them. Setting any caption arms the flag the HUD
        // gate reads (`*0x0058f964`), which is why it is set unconditionally.
        "action_set_caption" => {
            // FUN_00403498 rounds each shown flag; the handler compares the
            // rounded value with 1, so 1.0000001 still means show.
            let shown = |v: f64| gm_round(v) as i64 == 1;
            set_global_bool(world, "show_score", shown(num_arg(args, 0)));
            world.globals.insert("caption_score".into(), Value::Str(str_arg(args, 1).into()));
            set_global_bool(world, "show_lives", shown(num_arg(args, 2)));
            world.globals.insert("caption_lives".into(), Value::Str(str_arg(args, 3).into()));
            set_global_bool(world, "show_health", shown(num_arg(args, 4)));
            world.globals.insert("caption_health".into(), Value::Str(str_arg(args, 5).into()));
            set_global_bool(world, "caption_set", true);
            Ok(Value::Real(0.0))
        }
        // `action_move_start` (0x0054b0a4 -> 0x004abf7c): back to the position
        // the instance had when the room started (fields +0x60/+0x68).
        "action_move_start" => {
            let id = world.self_id;
            if let Ok(inst) = world.get(id) {
                let (x, y) = (inst.xstart, inst.ystart);
                inst.x = x;
                inst.y = y;
            }
            Ok(Value::Real(0.0))
        }
        // `action_change_object` (0x0054b8d0 -> 0x004e532c): the parameters are
        // (object, performs events). The old instance is destroyed, the new one
        // takes its state, and when the flag is set both events run.
        "action_change_object" => {
            let object = num_arg(args, 0) as i32;
            let performs_events = num_arg(args, 1) > 0.0;
            let id = world.self_id;
            if !(0..world.objects.len() as i32).contains(&object) {
                return Err(Error::Message(leak(format!(
                    "Asking to change into non-existing object: {object}"
                ))));
            }
            if performs_events {
                world.dispatch_event(id, 1, 0)?;
            }
            let new = world.create_from(object as usize, id);
            if let (Some(old), Ok(fresh)) = (world.get_ref(id).cloned(), world.get(new)) {
                carry_instance_state(&old, fresh);
            }
            world.destroy(id);
            if performs_events {
                world.dispatch_event(new, 0, 0)?;
            }
            // The old instance is gone, so the rest of this action list belongs
            // to the replacement. Monkeypartnerstat's Create changes into
            // Monkeypartner and then sets alarm[0]/time/slot on "self"; leaving
            // self on the destroyed id made every one of those actions fail.
            world.self_id = new;
            Ok(Value::Real(0.0))
        }
        // `action_create_object_motion` (0x0054b684): object, x, y, speed,
        // direction. Position is relative to the caller when the action's
        // relative flag is set; the created instance is turned by setting its
        // direction first, then its speed, then its Create event runs.
        "action_create_object_motion" => {
            let object = num_arg(args, 0) as i32;
            if !(0..world.objects.len() as i32).contains(&object) {
                return Err(Error::Message(leak(format!(
                    "Creating instance for non-existing object: {object}"
                ))));
            }
            let relative = world.action_relative;
            let id = world.self_id;
            let (ox, oy) = world.get_ref(id).map(|i| (i.x, i.y)).unwrap_or((0.0, 0.0));
            let (x, y) = (num_arg(args, 1), num_arg(args, 2));
            let (x, y) = if relative { (ox + x, oy + y) } else { (x, y) };
            let new = world.create_from(object as usize, id);
            if let Ok(inst) = world.get(new) {
                place(inst, x, y);
                inst.set_speed_direction(num_arg(args, 3), num_arg(args, 4));
            }
            world.dispatch_event(new, 0, 0)?;
            world.settle_spawned_actor(new);
            Ok(Value::Real(0.0))
        }
        // `action_move_contact` (0x0054b2e8 -> 0x004e4cb8): step one pixel at a
        // time in `direction`, up to `maximum distance` (1000 when that is not
        // positive), stopping the moment the next pixel would collide. The
        // third parameter selects "against: all objects" (≥0.5) or solid only.
        "action_move_contact" => {
            let direction = num_arg(args, 0);
            let maximum = num_arg(args, 1);
            let against_all = num_arg(args, 2) >= 0.5;
            let steps = if maximum > 0.0 { gm_round(maximum) as i64 } else { 1000 };
            let id = world.self_id;
            let radius = direction.to_radians();
            // GM's direction convention is y-down: 90 points UP, so the y
            // component is -sin, matching the runner's decompiled step
            // (FUN_004e4cb8: y += -in_ST0) and the port's own `lengthdir_y`.
            let (dx, dy) = (radius.cos(), -radius.sin());
            let trace = crate::debug::flags().coll_trace;
            for _ in 0..steps.max(0) {
                let Some(inst) = world.get_ref(id) else { break };
                let (nx, ny) = (inst.x + dx, inst.y + dy);
                let hit = world.collides_at(id, nx, ny, against_all);
                if trace {
                    eprintln!("[MC] dir={direction} step to {},{} hit={}", nx, ny, hit);
                }
                if hit {
                    break;
                }
                if let Ok(inst) = world.get(id) {
                    inst.x = nx;
                    inst.y = ny;
                }
            }
            Ok(Value::Real(0.0))
        }
        // ---- maths and strings the game's own code leans on ----
        "abs" => Ok(Value::Real(num_arg(args, 0).abs())),
        "floor" => Ok(Value::Real(num_arg(args, 0).floor())),
        "ceil" => Ok(Value::Real(num_arg(args, 0).ceil())),
        "round" => Ok(Value::Real(gm_round(num_arg(args, 0)))),
        "power" => Ok(Value::Real(num_arg(args, 0).powf(num_arg(args, 1)))),
        "sqrt" => Ok(Value::Real(num_arg(args, 0).sqrt())),
        "sqr" => Ok(Value::Real(num_arg(args, 0) * num_arg(args, 0))),
        "sin" => Ok(Value::Real(num_arg(args, 0).to_radians().sin())),
        "cos" => Ok(Value::Real(num_arg(args, 0).to_radians().cos())),
        "tan" => Ok(Value::Real(num_arg(args, 0).to_radians().tan())),
        "arcsin" => Ok(Value::Real(num_arg(args, 0).asin().to_degrees())),
        "arccos" => Ok(Value::Real(num_arg(args, 0).acos().to_degrees())),
        "arctan" => Ok(Value::Real(num_arg(args, 0).atan().to_degrees())),
        "arctan2" => Ok(Value::Real(num_arg(args, 0).atan2(num_arg(args, 1)).to_degrees())),
        "degtorad" => Ok(Value::Real(num_arg(args, 0).to_radians())),
        "radtodeg" => Ok(Value::Real(num_arg(args, 0).to_degrees())),
        "min" => Ok(Value::Real(num_arg(args, 0).min(num_arg(args, 1)))),
        "max" => Ok(Value::Real(num_arg(args, 0).max(num_arg(args, 1)))),
        "sign" => {
            let v = num_arg(args, 0);
            Ok(Value::Real(if v > 0.0 { 1.0 } else if v < 0.0 { -1.0 } else { 0.0 }))
        }
        "lengthdir_x" => {
            let len = num_arg(args, 0);
            let dir = num_arg(args, 1).to_radians();
            Ok(Value::Real(len * dir.cos()))
        }
        "lengthdir_y" => {
            let len = num_arg(args, 0);
            let dir = num_arg(args, 1).to_radians();
            Ok(Value::Real(-len * dir.sin()))
        }
        "point_distance" => {
            let dx = num_arg(args, 2) - num_arg(args, 0);
            let dy = num_arg(args, 3) - num_arg(args, 1);
            Ok(Value::Real((dx * dx + dy * dy).sqrt()))
        }
        "point_direction" => {
            let dx = num_arg(args, 2) - num_arg(args, 0);
            let dy = num_arg(args, 3) - num_arg(args, 1);
            Ok(Value::Real((-dy).atan2(dx).to_degrees().rem_euclid(360.0)))
        }
        "random" => {
            // `random(n)` is the real-valued runner function (0x00550634):
            // FUN_004033a8 advances the LCG and pushes state/2^32, then the
            // table multiplies by n. It is NOT `irandom`: the game writes
            // `critchance = random(1)` and `random(0.5)`-style fractional
            // ranges, which an integer drawer turns into a constant 0.
            Ok(Value::Real(world.random_real(num_arg(args, 0))))
        }
        "irandom" => {
            let range = num_arg(args, 0).max(0.0) as u32;
            Ok(Value::Real(if range == 0 { 0.0 } else { world.random(range + 1) as f64 }))
        }
        // `string` (`FUN_0052939c` registering `table_00551338`): an argument
        // already tagged as a string is copied through unchanged. The old
        // implementation always coerced to a number, so `string(amount)`
        // turned a typed name into "0" — the name was stored but never drawn.
        "string" => match args.first() {
            Some(Value::Str(s)) => Ok(Value::Str(s.clone())),
            _ => Ok(Value::Str(format_gm_number(num_arg(args, 0)).as_str().into())),
        },
        "string_length" => Ok(Value::Real(str_arg(args, 0).chars().count() as f64)),
        "string_copy" => {
            let text = str_arg(args, 0);
            let start = num_arg(args, 1).max(1.0) as usize;
            let count = num_arg(args, 2).max(0.0) as usize;
            Ok(Value::Str(text.chars().skip(start - 1).take(count).collect::<String>().as_str().into()))
        }
        "string_pos" => {
            let needle = str_arg(args, 0);
            let hay = str_arg(args, 1);
            Ok(Value::Real(hay.find(&needle).map(|i| i as f64 + 1.0).unwrap_or(0.0)))
        }
        "string_char_at" => {
            let text = str_arg(args, 0);
            let at = num_arg(args, 1).max(1.0) as usize;
            Ok(Value::Str(text.chars().nth(at - 1).map(|c| c.to_string()).unwrap_or_default().as_str().into()))
        }
        "real" => Ok(Value::Real(match &args.first() {
            Some(Value::Real(n)) => *n,
            Some(Value::Str(s)) => s.trim().parse::<f64>().unwrap_or(0.0),
            None => 0.0,
        })),
        // ---- instances ----
        "instance_create" => {
            if crate::debug::flags().trace_create {
                let oname = world.objects.get(world.get_ref(world.self_id).map(|r| r.object).unwrap_or(usize::MAX)).map(|o| o.name.clone()).unwrap_or_default();
                eprintln!("create: object {} at {},{} (self {} = {})", num_arg(args, 2), num_arg(args, 0), num_arg(args, 1), world.self_id, oname);
            }
            let object = num_arg(args, 2);
            if object < 0.0 || object as usize >= world.objects.len() {
                return Err(Error::Message(leak(format!(
                    "Creating instance for non-existing object: {object}"
                ))));
            }
            let object = object as usize;
            // GML's instance_create takes ABSOLUTE room coordinates; only the
            // DnD create actions have a relative checkbox.
            let (x, y) = (num_arg(args, 0), num_arg(args, 1));
            let id = world.create_from(object, world.self_id);
            if let Ok(inst) = world.get(id) {
                place(inst, x, y);
            }
            // GM runs the Create event (group 0) before instance_create returns.
            world.dispatch_event(id, 0, 0)?;
            world.settle_spawned_actor(id);
            Ok(Value::Real(id as f64))
        }
        "instance_destroy" => {
            let id = world.self_id;
            let saved = world.self_id;
            // Group 1 is Destroy in GM's event enum.
            dispatch(world, id, 1, 0)?;
            world.self_id = saved;
            world.destroy(id);
            Ok(Value::Real(0.0))
        }
        "instance_number" => {
            // GM8: -1 asks about `self`, -2 about `other` — 1 when that
            // instance is alive, 0 otherwise. An object index counts its
            // live instances.
            let object = num_arg(args, 0) as i32;
            if object == -1 {
                let alive = world.live().any(|i| i.id == world.self_id);
                Ok(Value::Real(alive as i32 as f64))
            } else if object == -2 {
                let alive = world.live().any(|i| i.id == world.other_id);
                Ok(Value::Real(alive as i32 as f64))
            } else if object == -3 {
                // `all` is -3 in GM's object constants.
                Ok(Value::Real(world.count() as f64))
            } else {
                let n = world.of_object(object.max(0) as usize).len();
                Ok(Value::Real(if object < 0 { 0.0 } else { n as f64 }))
            }
        }
        "instance_change" => {
            // The runner (FUN_004e532c) does NOT mutate the instance in place:
            // it fires Destroy on the old instance, creates a NEW instance of
            // the new object (new instance id), copies the old instance's
            // state into it, then fires Create on the new one.
            let object = num_arg(args, 0).max(0.0) as usize;
            if object >= world.objects.len() {
                return Err(Error::Message(leak(format!(
                    "Asking to change into non-existing object: {object}"
                ))));
            }
            let perform = num_arg(args, 1) >= 0.5;
            let old = world.self_id;
            if perform {
                dispatch(world, old, 1, 0)?;
                world.self_id = old;
            }
            let new = world.create_from(object, old);
            if let Some(prev) = world.get_ref(old).cloned() {
                if let Ok(inst) = world.get(new) {
                    carry_instance_state(&prev, inst);
                }
            }
            world.destroy(old);
            if perform {
                world.dispatch_event(new, 0, 0)?;
            }
            // Self follows the replacement: the caller became the new
            // instance, so code after the call reads the new instance's state.
            world.self_id = new;
            Ok(Value::Real(0.0))
        }
        "place_meeting" => {
            let (x, y, object) = (num_arg(args, 0), num_arg(args, 1), num_arg(args, 2) as i32);
            let id = world.self_id;
            Ok(Value::Real(if world.meeting_at(id, x, y, object) { 1.0 } else { 0.0 }))
        }
        "move_towards_point" => {
            let (x, y, sp) = (num_arg(args, 0), num_arg(args, 1), num_arg(args, 2));
            let id = world.self_id;
            if let Ok(inst) = world.get(id) {
                let dx = x - inst.x;
                let dy = y - inst.y;
                let len = (dx * dx + dy * dy).sqrt();
                if len > 0.0 {
                    inst.set_speed_direction(sp, (-dy).atan2(dx).to_degrees().rem_euclid(360.0));
                }
            }
            Ok(Value::Real(0.0))
        }
        "game_save" => {
            if crate::debug::flags().trace_save {
                let oname = world.objects.get(world.get_ref(world.self_id).map(|r| r.object).unwrap_or(usize::MAX)).map(|o| o.name.clone()).unwrap_or_default();
                eprintln!("game_save: self {} ({}) event {:?}", world.self_id, oname, world.current_event);
            }
            // FUN_004e5b10: the runner's MSAV writer. Ours keeps the fields the
            // port owns; see gmrt::save for what is written and what is not.
            let name = str_arg(args, 0);
            // `game_save` reports success as 0/1; it does not abort the event
            // when the name is empty or the write fails. The title's autosave
            // can reach it before the player has a name, and the old Err here
            // ended the whole step event (and the headless run).
            if name.trim().is_empty() {
                return Ok(Value::Real(0.0));
            }
            let path = world.audio_dir.join(&name);
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let score = world.score;
            let lives = world.lives;
            let health = world.health;
            let room = world.current_room.unwrap_or(0);
            let instances = world
                .live()
                .map(|i| {
                    (
                        i.object,
                        i.x,
                        i.y,
                        i.vars
                            .iter()
                            .map(|(k, v)| {
                                let (value, text) = match v {
                                    Value::Real(n) => (*n, String::new()),
                                    Value::Str(s) => (0.0, s.to_string()),
                                };
                                (k.clone(), value, text)
                            })
                            .collect(),
                    )
                })
                .collect();
            let save = crate::save::Save {
                game_id: world.game_id,
                room,
                transition: world.room_change.unwrap_or(0),
                score,
                lives,
                health,
                frame: world.clock,
                // The globals block: the world's global variable table
                // (the runner's DAT_0058f124 list).
                globals: world.globals.iter()
                    .map(|(k, v)| {
                        let id = world.resources.get(k).copied().unwrap_or(0.0) as u32;
                        (id, match v { Value::Real(r) => *r, Value::Str(_) => 0.0 })
                    })
                    .collect(),
                trailing: [777, 888],
                room_count: 1,
                instances,
                named_globals: world.globals.iter().map(|(k, v)| {
                    let (value, text) = match v {
                        Value::Real(n) => (*n, String::new()),
                        Value::Str(s) => (0.0, s.to_string()),
                    };
                    (k.clone(), value, text)
                }).collect(),
            };
            Ok(Value::Real(if crate::save::write(&path, &save).is_ok() { 1.0 } else { 0.0 }))
        }
        "game_load" => {
            let name = str_arg(args, 0);
            if name.trim().is_empty() {
                // Nothing was asked for, so nothing was loaded. `file_exists`
                // answers 0 for the same name, which is what the game's Load
                // object checks before it gets here.
                return Ok(Value::Real(0.0));
            }
            // The player may have dropped the save next to the app rather
            // than in the persistent data directory. Search both rather than
            // rejecting the file `file_exists` just found.
            let path = world.audio_dir.join(&name);
            let load_path = world.find_data_file(&name).unwrap_or(path);
            let save = crate::save::read(&load_path).unwrap_or(None);
            if let Some(save) = save {
                // FUN_004e58c5 rejects a save whose registration id differs
                // from the running game's ("This is a save file for a
                // different game!"); it must not load its counters.
                if save.game_id != world.game_id {
                    return Ok(Value::Real(0.0));
                }
                // A save whose room is not in this game's room order (a
                // truncated/foreign file) used to take the whole process down
                // when the room-change path tried to build an empty slot.
                // `file_exists` only checks that something is there, so the
                // loader must validate the target itself and answer failure.
                if save.room < 0 || !world.room_order.contains(&save.room) {
                    return Ok(Value::Real(0.0));
                }
                world.score = save.score;
                world.lives = save.lives;
                world.health = save.health;
                world.clock = save.frame;
                // The room cannot be rebuilt from inside this event. The
                // binary carries the save across the handover and applies it
                // after the target room's Create/Room Start events; otherwise
                // loading restored the counters but not the player's
                // position, stats or the room's monsters.
                world.room_change = Some(save.room);
                world.pending_load = Some(save);
                // The Load object gets the username from `get_string`, not
                // from `namewrite`, so `cursorobject.name` would still be empty
                // after a load. The game's autosave (on level-up and quit)
                // calls `game_save(cursorobject.name)`; with an empty name that
                // call silently answers 0 and the resumed playthrough is never
                // saved. Carry the filename that was just loaded.
                let cursor = world
                    .live()
                    .find(|i| world.objects.get(i.object).map(|o| o.name == "cursorobject").unwrap_or(false))
                    .map(|i| i.id);
                if let Some(cursor) = cursor {
                    if let Ok(inst) = world.get(cursor) {
                        inst.vars.insert("name".into(), Value::Str(name.as_str().into()));
                    }
                }
                Ok(Value::Real(1.0))
            } else {
                Ok(Value::Real(0.0))
            }
        }
        "file_exists" => {
            let name = str_arg(args, 0);
            // An empty name is not a file, and a directory is not one either.
            if name.trim().is_empty() {
                return Ok(Value::Real(0.0));
            }
            Ok(Value::Real(if world.find_data_file(&name).is_some() { 1.0 } else { 0.0 }))
        }
        // ---- message boxes ----
        // The runner shows these in a form and runs a modal loop, so the event
        // that asked waits for the answer. The runtime hands the message to the
        // host and waits the same way; a headless host answers the first button
        // (or the game's own default for a prompt) and records it.
        "show_message" => {
            let text = str_arg(args, 0);
            world.messages.set_style(&world.message_style.clone());
            let answer = world.messages.ask(&crate::message::Message::message(text));
            Ok(Value::Real(answer.button as f64))
        }
        "show_message_ext" => {
            let text = str_arg(args, 0);
            let buttons: Vec<String> = (1..=3).map(|i| str_arg(args, i)).filter(|b| !b.is_empty()).collect();
            world.messages.set_style(&world.message_style.clone());
            let answer = world.messages.ask(&crate::message::Message::extended(text, buttons));
            Ok(Value::Real(answer.button as f64))
        }
        "show_question" => {
            let text = str_arg(args, 0);
            world.messages.set_style(&world.message_style.clone());
            let answer = world.messages.ask(&crate::message::Message::question(text));
            // The runner's form returns the button, and GML sees 1 for the first.
            Ok(Value::Real(if answer.button == 1 { 1.0 } else { 0.0 }))
        }
        "get_string" => {
            let prompt = str_arg(args, 0);
            let default = string_default(args, 1);
            world.messages.set_style(&world.message_style.clone());
            let answer = world
                .messages
                .ask(&crate::message::Message::input(prompt, default, crate::message::Input::Text));
            Ok(Value::Str(answer.text.as_str().into()))
        }
        "get_integer" => {
            let prompt = str_arg(args, 0);
            let default = str_arg(args, 1);
            world.messages.set_style(&world.message_style.clone());
            let answer = world
                .messages
                .ask(&crate::message::Message::input(prompt, default.clone(), crate::message::Input::Number));
            let typed = if answer.text.trim().is_empty() { default } else { answer.text };
            Ok(Value::Real(typed.trim().parse::<f64>().unwrap_or(0.0)))
        }
        // The look of the box, which the game sets before showing one.
        "message_background" => {
            // The editor sometimes records the background as a numeric asset
            // (`background85`) and sometimes as a bare resource name
            // (`Dialoger`). A name reaches here as Value::Str; treating it as
            // zero selected background 0 for every NPC scroll.
            let slot = match args.first() {
                Some(Value::Real(n)) => *n,
                Some(Value::Str(s)) => world.resources.get(s.as_ref()).copied().unwrap_or(0.0),
                None => 0.0,
            };
            world.message_style.background = Some(slot as i32);
            Ok(Value::Real(0.0))
        }
        "message_size" => {
            world.message_style.width = num_arg(args, 0).max(1.0) as u32;
            world.message_style.height = num_arg(args, 1).max(1.0) as u32;
            Ok(Value::Real(0.0))
        }
        "message_text_font" => {
            world.message_style.text_font = (
                str_arg(args, 0),
                num_arg(args, 1).max(1.0) as u32,
                num_arg(args, 2) as u32 & 0x00FF_FFFF,
                num_arg(args, 3) as u32,
            );
            Ok(Value::Real(0.0))
        }
        "message_button_font" => {
            world.message_style.button_font = (
                str_arg(args, 0),
                num_arg(args, 1).max(1.0) as u32,
                num_arg(args, 2) as u32 & 0x00FF_FFFF,
                num_arg(args, 3) as u32,
            );
            Ok(Value::Real(0.0))
        }
        "message_alpha" => {
            world.message_style.alpha = num_arg(args, 0).clamp(0.0, 1.0);
            Ok(Value::Real(0.0))
        }
        "message_button" | "message_mouse_color" | "message_input_color" | "message_position"
        | "message_input_font" => Ok(Value::Real(0.0)),
        // Runtime-compiled code: the game builds sprite names and evaluates
        // them, so this is load-bearing, not a nicety.
        "distance_to_object" => {
            let object = num_arg(args, 0) as i32;
            let id = world.self_id;
            let me = world.boxes().into_iter().find(|(i, _)| *i == id).map(|(_, b)| b);
            let Some(mine) = me else { return Ok(Value::Real(-1.0)) };
            let mut best = f64::INFINITY;
            for (other, b) in world.boxes() {
                if other == id {
                    continue;
                }
                let Some(inst) = world.get_ref(other) else { continue };
                if !world.object_matches(inst.object, object)
                    && !(object >= 100_000 && other == object)
                {
                    // The object table files an instance under every ancestor
                    // (`FUN_004ad930`), so a parent query includes children;
                    // -3 is all, a concrete instance id is exact, and other
                    // negatives select nothing.
                    continue;
                }
                // Box-to-box distance: the gap on each axis, zero when they
                // overlap on that axis.
                let dx = (b.left - mine.right).max(mine.left - b.right).max(0.0);
                let dy = (b.top - mine.bottom).max(mine.top - b.bottom).max(0.0);
                // FUN_0055b438 squares both box gaps and calls the x87 sqrt
                // (FUN_00403488), so the gap is Euclidean, not Manhattan.
                best = best.min((dx * dx + dy * dy).sqrt());
            }
            Ok(Value::Real(if best.is_finite() { best } else { 1000000.0 }))
        }
        "execute_string" => {
            let source = str_arg(args, 0);
            // GM's execute_string takes an expression or statements; the game
            // passes `return <expr>` and reads the value back. Extra arguments
            // bind as argument0..15 in the evaluated code.
            let extra: Vec<gmvm::value::Value> = args.iter().skip(1).cloned().collect();
            let value = world.run_instance_code_with_args(&source, &extra)?;
            Ok(value)
        }
        "sprite_get_name" => {
            let slot = num_arg(args, 0) as i32;
            let name = world.sprite_names.get(&slot).cloned().unwrap_or_default();
            Ok(Value::Str(name.as_str().into()))
        }
        // ---- drawing: recorded in the frame's list, replayed by the renderer ----
        "draw_set_color" | "action_color" => {
            world.draw.state.colour = num_arg(args, 0) as u32 & 0x00FF_FFFF;
            Ok(Value::Real(0.0))
        }
        "draw_set_alpha" => {
            world.draw.state.alpha = num_arg(args, 0).clamp(0.0, 1.0);
            Ok(Value::Real(0.0))
        }
        "draw_set_font" | "action_font" => {
            world.draw.state.font = num_arg(args, 0) as i32;
            // The DnD action's second parameter is the alignment: 0 left,
            // 1 centre, 2 right.
            // FUN_00549710 clamps anything other than 0/1/2 to left.
            let align = match num_arg(args, 1) as i32 {
                1 => 1,
                2 => 2,
                _ => 0,
            };
            if name == "action_font" {
                world.draw.state.halign = align;
            }
            Ok(Value::Real(0.0))
        }
        "draw_set_halign" => {
            world.draw.state.halign = num_arg(args, 0) as i32;
            Ok(Value::Real(0.0))
        }
        "draw_set_valign" => {
            world.draw.state.valign = num_arg(args, 0) as i32;
            Ok(Value::Real(0.0))
        }
        "draw_self" => {
            let id = world.self_id;
            if let Some(inst) = world.get_ref(id) {
                let (subimg, x, y, xs, ys) =
                    (inst.image_index, inst.x, inst.y, inst.image_xscale, inst.image_yscale);
                let sprite = world.sprite_of(inst);
                world.draw.implicit_sprite(sprite, subimg, x, y, xs, ys, 0.0);
            }
            Ok(Value::Real(0.0))
        }
        "draw_sprite" | "action_draw_sprite" => {
            let sprite = num_arg(args, 0) as i32;
            let (mut x, mut y, subimg) = if name == "action_draw_sprite" {
                (num_arg(args, 1), num_arg(args, 2), num_arg(args, 3))
            } else {
                (num_arg(args, 2), num_arg(args, 3), num_arg(args, 1))
            };
            let (ox, oy) = relative_offset(world);
            x += ox;
            y += oy;
            let subimg = if subimg < 0.0 { world.self_image_index() } else { subimg };
            // The runner wraps the sub-image index modulo the frame count
            // (image_index semantics); an explicit subimg that already
            // counts frames wraps the same way.
            let frames = world.frames_of_sprite(sprite);
            let subimg = if frames > 0.0 { subimg.rem_euclid(frames) } else { subimg };
            // GM8's `draw_sprite` blends with the instance's `image_blend`
            // (white; this game never writes it), not with `draw_set_colour`
            // — the game leaves that black around text, and multiplying by it
            // rendered every explicitly drawn sprite as a silhouette.
            //
            // The DnD action `action_draw_sprite` is NOT the GML function: its
            // runner handler (table_0054e1b8) calls FUN_004a5aa4 with a
            // hard-coded alpha of 1.0. It ignores draw_set_alpha. The status
            // bar's `draw_set_alpha(0.7)` immediately before its Statbar sprite
            // therefore does not make the bar translucent; reading the state
            // here made it 70% and the mini monkey/top panel showed through.
            // GML's `draw_sprite` (a separate name) keeps the state alpha.
            let alpha = if name == "action_draw_sprite" { 1.0 } else { world.draw.state.alpha };
            let (colour, alpha) = (0x00FF_FFFF, alpha);
            world.draw.push(gmrt_op_sprite(sprite, subimg, x, y, 1.0, 1.0, colour, alpha));
            Ok(Value::Real(0.0))
        }
        "draw_sprite_ext" | "draw_sprite_stretched" | "draw_sprite_part" | "draw_sprite_part_ext" => {
            let sprite = num_arg(args, 0) as i32;
            let subimg = num_arg(args, 1);
            // `subimg = -1` means the calling instance's current image_index,
            // not the last frame. The EXP bar calls
            // `draw_sprite_part(Expfilled,-1,...)` for exactly that.
            let subimg = if subimg < 0.0 { world.self_image_index() } else { subimg };
            // Same modulo wrap as draw_sprite; the argument is a sprite slot.
            let frames = world.frames_of_sprite(sprite);
            let subimg = if frames > 0.0 { subimg.rem_euclid(frames) } else { subimg };
            // The runner's `draw_sprite_part` (0x4a5bf8) and
            // `draw_sprite_stretched` (0x4a5f... ) pass a hard-coded white
            // blend, exactly as `draw_sprite` does. Only the `_ext` forms take
            // an explicit colour. Tinting the MP/EXP bar strips with the
            // draw colour is what turned the MP bar the wrong colour.
            let hard_white = matches!(name, "draw_sprite_part" | "draw_sprite_stretched");
            let colour = if hard_white {
                0x00FF_FFFF
            } else {
                world.draw.state.colour
            };
            // Alpha is the draw state for every non-`_ext` form: the EXP bar
            // wrapper sets `draw_set_alpha(0.5)` before `draw_sprite_part`.
            let alpha = world.draw.state.alpha;
            let op = if name == "draw_sprite_stretched" {
                if crate::debug::flags().trace_rect {
                    eprintln!("stretched sprite {} at {},{} {}x{}", sprite, num_arg(args, 2), num_arg(args, 3), num_arg(args, 4), num_arg(args, 5));
                }
                crate::draw::Op::SpriteStretched {
                    sprite,
                    subimg,
                    x: num_arg(args, 2),
                    y: num_arg(args, 3),
                    w: num_arg(args, 4),
                    h: num_arg(args, 5),
                    colour,
                    alpha,
                }
            } else if name == "draw_sprite_ext" {
                crate::draw::Op::Sprite {
                    sprite,
                    subimg,
                    x: num_arg(args, 2),
                    y: num_arg(args, 3),
                    xscale: num_arg(args, 4),
                    yscale: num_arg(args, 5),
                    // draw_sprite_ext(sprite, subimg, x, y, xs, ys, rot, colour, alpha)
                    rot: num_arg(args, 6),
                    colour: num_arg(args, 7) as u32 & 0x00FF_FFFF,
                    alpha: if args.len() > 8 { num_arg(args, 8) } else { alpha },
                }
            } else {
                // draw_sprite_part_ext(sprite, subimg, left, top, w, h, x, y,
                // xscale, yscale, colour, alpha) — 12 args.
                crate::draw::Op::SpritePart {
                    sprite,
                    subimg,
                    left: num_arg(args, 2),
                    top: num_arg(args, 3),
                    w: num_arg(args, 4),
                    h: num_arg(args, 5),
                    x: num_arg(args, 6),
                    y: num_arg(args, 7),
                    xscale: if args.len() > 8 { num_arg(args, 8) } else { 1.0 },
                    yscale: if args.len() > 9 { num_arg(args, 9) } else { 1.0 },
                    colour: if args.len() > 10 { num_arg(args, 10) as u32 & 0x00FF_FFFF } else { colour },
                    alpha: if args.len() > 11 { num_arg(args, 11) } else { alpha },
                }
            };
            world.draw.push(op);
            Ok(Value::Real(0.0))
        }
        "draw_text" | "action_draw_text" => {
            let (text, mut x, mut y) = if name == "action_draw_text" {
                (str_arg(args, 0), num_arg(args, 1), num_arg(args, 2))
            } else {
                (str_arg(args, 2), num_arg(args, 0), num_arg(args, 1))
            };
            let (ox, oy) = relative_offset(world);
            x += ox;
            y += oy;
            let (font, colour, alpha, halign, valign) = (
                world.draw.state.font,
                world.draw.state.colour,
                world.draw.state.alpha,
                world.draw.state.halign,
                world.draw.state.valign,
            );
            world.draw.push(crate::draw::Op::Text { font, text, x, y, colour, alpha, halign, valign });
            Ok(Value::Real(0.0))
        }
        "action_draw_variable" => {
            // The first parameter is an expression; the action draws its value.
            let text = match args.first() {
                Some(Value::Str(s)) => s.to_string(),
                Some(Value::Real(n)) => format_gm_number(*n),
                None => String::new(),
            };
            let (font, colour, alpha, halign, valign) = (
                world.draw.state.font,
                world.draw.state.colour,
                world.draw.state.alpha,
                world.draw.state.halign,
                world.draw.state.valign,
            );
            let (ox, oy) = relative_offset(world);
            world.draw.push(crate::draw::Op::Text {
                font,
                text,
                x: num_arg(args, 1) + ox,
                y: num_arg(args, 2) + oy,
                colour,
                alpha,
                halign,
                valign,
            });
            Ok(Value::Real(0.0))
        }
        "draw_rectangle" | "action_draw_rectangle" => {
            let (x1, y1, x2, y2) = (num_arg(args, 0), num_arg(args, 1), num_arg(args, 2), num_arg(args, 3));
            if crate::debug::flags().trace_rect {
                let oname = world.objects.get(world.get_ref(world.self_id).map(|r| r.object).unwrap_or(usize::MAX)).map(|o| o.name.clone()).unwrap_or_default();
                eprintln!("rect {} {} {} {} self {} ({})", x1, y1, x2, y2, world.self_id, oname);
            }
            let (mut x1, mut y1, mut x2, mut y2) =
                (num_arg(args, 0), num_arg(args, 1), num_arg(args, 2), num_arg(args, 3));
            let (ox, oy) = relative_offset(world);
            x1 += ox;
            y1 += oy;
            x2 += ox;
            y2 += oy;
            // The fifth parameter is `outline` for both spellings: GML's
            // draw_rectangle(..., outline) and the DnD action store 0 for a
            // filled rectangle and 1 for an outline. FUN_0054e57c reads the
            // fifth parameter at CAction+0x68 and passes
            // `!(value < 0.5)` to FUN_0049d270, the same predicate the GML
            // builtin table_00553908 uses. The text parameter is the value the
            // action passes; the record's extra integer fields are not the
            // flag (using field 4 turned the name bar and pet panel into
            // outlines and removed their translucent fill).
            let filled = !(args.len() > 4 && num_arg(args, 4) >= 0.5);
            let (colour, alpha) = (world.draw.state.colour, world.draw.state.alpha);
            world.draw.push(crate::draw::Op::Rectangle { x1, y1, x2, y2, filled, colour, alpha });
            Ok(Value::Real(0.0))
        }
        "draw_ellipse" | "action_draw_ellipse" => {
            let (mut x1, mut y1, mut x2, mut y2) =
                (num_arg(args, 0), num_arg(args, 1), num_arg(args, 2), num_arg(args, 3));
            let (ox, oy) = relative_offset(world);
            x1 += ox;
            y1 += oy;
            x2 += ox;
            y2 += oy;
            // FUN_0054e7c0 follows the same fifth-parameter outline rule as
            // the rectangle handler (CAction+0x68, compared with 0.5). The
            // action's text parameter carries the value.
            let filled = !(args.len() > 4 && num_arg(args, 4) >= 0.5);
            let (colour, alpha) = (world.draw.state.colour, world.draw.state.alpha);
            world.draw.push(crate::draw::Op::Ellipse { x1, y1, x2, y2, filled, colour, alpha });
            Ok(Value::Real(0.0))
        }
        "draw_line" | "action_draw_line" => {
            let (mut x1, mut y1, mut x2, mut y2) =
                (num_arg(args, 0), num_arg(args, 1), num_arg(args, 2), num_arg(args, 3));
            let (ox, oy) = relative_offset(world);
            x1 += ox;
            y1 += oy;
            x2 += ox;
            y2 += oy;
            let (colour, alpha) = (world.draw.state.colour, world.draw.state.alpha);
            world.draw.push(crate::draw::Op::Line { x1, y1, x2, y2, colour, alpha });
            Ok(Value::Real(0.0))
        }
        "draw_healthbar" => {
            // The GML `draw_healthbar` helper, kept for scripts that use it.
            let (x1, y1, x2, y2) = (num_arg(args, 0), num_arg(args, 1), num_arg(args, 2), num_arg(args, 3));
            let amount = num_arg(args, 4).clamp(0.0, 100.0) / 100.0;
            let (colour, alpha) = (world.draw.state.colour, world.draw.state.alpha);
            world.draw.push(crate::draw::Op::Rectangle { x1, y1, x2, y2, filled: true, colour: 0x0000FF, alpha });
            let width = (x2 - x1) * amount;
            world.draw.push(crate::draw::Op::Rectangle {
                x1,
                y1,
                x2: x1 + width,
                y2,
                filled: true,
                colour: if amount < 0.5 { 0x0000FF } else { 0x00FF00 },
                alpha,
            });
            let _ = colour;
            Ok(Value::Real(0.0))
        }
        "action_draw_life" => {
            // `table_0054d294` is NOT a health bar: it converts the runner's
            // `lives` global to a string, concatenates the action's caption,
            // and calls draw_text at (x, y) (plus the caller when relative).
            // The old implementation drew two rectangles from four arguments
            // this action does not have, so the stat drawer's life count was
            // two zero-sized bars at the origin.
            let caption = str_arg(args, 2);
            let mut text = format_gm_number(world.lives);
            if !caption.is_empty() {
                text = format!("{caption}{text}");
            }
            let (ox, oy) = relative_offset(world);
            let (font, colour, alpha, halign, valign) = (
                world.draw.state.font,
                world.draw.state.colour,
                world.draw.state.alpha,
                world.draw.state.halign,
                world.draw.state.valign,
            );
            world.draw.push(crate::draw::Op::Text {
                font,
                text,
                x: num_arg(args, 0) + ox,
                y: num_arg(args, 1) + oy,
                colour,
                alpha,
                halign,
                valign,
            });
            Ok(Value::Real(0.0))
        }
        // Drawing, sound, messages and fonts reach layers the runtime does not
        // own; accepted and ignored until those plans land.
        // The DnD "play sound" action: (sound, loop). Its sound parameter is the
        // resource index, as every GameMaker sound function's is.
        "action_sound" => {
            let looping = num_arg(args, 1) > 0.0;
            if let Some(name) = sound_key(world, args, 0) {
                start_sound(world, &name, looping);
            }
            Ok(Value::Real(0.0))
        }
        // "Stop sound": the same index.
        "action_end_sound" => {
            if let Some(name) = sound_key(world, args, 0) {
                world.audio.stop(&name);
            }
            Ok(Value::Real(0.0))
        }
        // The DnD "show a message" action: the first parameter is the text.
        "action_message" => {
            let text = str_arg(args, 0);
            world.messages.set_style(&world.message_style.clone());
            let answer = world.messages.ask(&crate::message::Message::message(text));
            Ok(Value::Real(answer.button as f64))
        }
        "sound_loop" => {
            let Some(name) = sound_key(world, args, 0) else { return Ok(Value::Real(0.0)) };
            let playing = start_sound(world, &name, true);
            Ok(Value::Real(if playing { 1.0 } else { 0.0 }))
        }
        "sound_play" => {
            if let Some(name) = sound_key(world, args, 0) {
                start_sound(world, &name, false);
            }
            Ok(Value::Real(0.0))
        }
        "sound_stop" => {
            if let Some(name) = sound_key(world, args, 0) {
                world.audio.stop(&name);
            }
            Ok(Value::Real(0.0))
        }
        "sound_stop_all" => {
            world.audio.stop_all();
            Ok(Value::Real(0.0))
        }
        "sound_isplaying" => {
            let playing = sound_key(world, args, 0)
                .map(|name| world.audio.is_playing(&name))
                .unwrap_or(false);
            Ok(Value::Real(if playing { 1.0 } else { 0.0 }))
        }
        // Input: the runner reads a 256-entry key table, and rounds the argument
        // with the x87 helper before indexing it.
        "keyboard_check" | "keyboard_check_direct" => {
            let code = round_key(num_arg(args, 0));
            // vk_nokey (0): 1 when NO key is held; vk_anykey (1): 1 when any
            // key is held — both scan the same 256-entry table.
            if code == 0 {
                Ok(Value::Real(if world.any_key_held() { 0.0 } else { 1.0 }))
            } else if code == 1 {
                Ok(Value::Real(if world.any_key_held() { 1.0 } else { 0.0 }))
            } else {
                Ok(Value::Real(if world.key_held(code) { 1.0 } else { 0.0 }))
            }
        }
        "keyboard_check_pressed" => {
            let code = round_key(num_arg(args, 0));
            Ok(Value::Real(if world.key_pressed(code) { 1.0 } else { 0.0 }))
        }
        "keyboard_check_released" => {
            let code = round_key(num_arg(args, 0));
            Ok(Value::Real(if world.key_released(code) { 1.0 } else { 0.0 }))
        }
        "mouse_check_button" => {
            let button = num_arg(args, 0) as u32;
            Ok(Value::Real(if world.mouse_held(button) { 1.0 } else { 0.0 }))
        }
        "mouse_check_button_pressed" => {
            let button = num_arg(args, 0) as u32;
            Ok(Value::Real(if world.input.mouse_pressed.contains(&button) { 1.0 } else { 0.0 }))
        }
        "mouse_check_button_released" => {
            let button = num_arg(args, 0) as u32;
            Ok(Value::Real(if world.input.mouse_released.contains(&button) { 1.0 } else { 0.0 }))
        }
        // No catch-alls here: every input function this game calls is above,
        // and a silent zero (or a phantom `action_set_<suffix>` variable) hides
        // an unimplemented action instead of failing the frame that ran it.
        _ => Err(Error::Message(Box::leak(
            format!("builtin {name} is not implemented in the runtime yet").into_boxed_str(),
        ))),
    }
}

/// The caller's position added to a DnD action's x/y when its "relative"
/// checkbox is set. The runner's draw handlers (`table_0054e494`,
/// `table_0054ce34`, `table_0054e1b8`, ...) add `instance.x`/`instance.y` in
/// that one branch; the draw port used to ignore it, so the 116 relative
/// `action_draw_variable`, 101 relative `action_draw_text` and 9 relative
/// `action_draw_sprite` calls in this game all drew at absolute coordinates.
fn relative_offset(world: &World) -> (f64, f64) {
    if !world.action_relative {
        return (0.0, 0.0);
    }
    world
        .get_ref(world.self_id)
        .map(|inst| (inst.x, inst.y))
        .unwrap_or((0.0, 0.0))
}

fn set_field(world: &mut World, field: &str, value: f64) -> Result<Value, Error> {
    let id = world.self_id;
    if let Ok(inst) = world.get(id) {
        inst.set(field, &Value::Real(value));
    }
    Ok(Value::Real(0.0))
}

/// The sound a GameMaker call names. The functions take the resource *index*
/// (the game writes `sound_loop(HenesysBGM)`, which its compiler turns into the
/// slot), while the audio seam and the sound table are keyed by name — so the
/// index is resolved here, and a string that is already a name still works.
fn sound_key(world: &World, args: &[Value], i: usize) -> Option<String> {
    match args.get(i) {
        Some(Value::Real(n)) => world.sound_name(*n as i32),
        Some(Value::Str(s)) => {
            let text = s.trim();
            match text.parse::<i32>() {
                Ok(n) => world.sound_name(n).or_else(|| Some(text.to_string())),
                Err(_) => Some(text.to_string()),
            }
        }
        None => None,
    }
}

/// Start a sound: music becomes a file for the file-oriented backend (the
/// runner's MCI model), an effect goes out as bytes. Returns whether anything is
/// now playing, which is what `sound_loop` answers.
fn start_sound(world: &mut World, name: &str, looping: bool) -> bool {
    let Some(entry) = world.sounds.get(name).cloned() else { return false };
    if entry.kind == gmsnd::table::Kind::Effect {
        world.audio.play_effect(name, &entry.bytes, looping);
        return true;
    }
    // The runner's music device is single: a new track closes the old one
    // (`FUN_004859bc` -> `FUN_00483f28`), it does not mix two BGMs.
    world.audio.stop_music();
    let _ = std::fs::create_dir_all(&world.audio_dir);
    let dir = world.audio_dir.clone();
    let sounds = world.sounds.clone();
    let audio = &mut *world.audio;
    let music = &mut world.music;
    matches!(
        music.play(&sounds, audio, name, looping, &dir),
        gmsnd::music::Outcome::Playing { .. }
    )
}

/// A global boolean, which GameMaker models as a real holding 0 or 1.
fn set_global_bool(world: &mut World, name: &str, value: bool) {
    world
        .globals
        .insert(name.to_string(), Value::Real(if value { 1.0 } else { 0.0 }));
}

/// The key code the runner indexes its table with: rounded, and 0 (vk_nokey)
/// is never held.
fn round_key(v: f64) -> u32 {
    if v < 0.0 {
        return 0;
    }
    let r = v.round();
    if r >= 256.0 {
        0
    } else {
        r as u32
    }
}

fn str_arg(args: &[Value], i: usize) -> String {
    match args.get(i) {
        Some(Value::Str(s)) => s.to_string(),
        // GM converts a real through the same real-to-string formatter as
        // `string()`: 12.5 becomes "12.50", not Rust's "12.5". draw_text's
        // third argument is often a numeric expression (`global.atkrand/4`,
        // `Monkey.coconum/2`), so this is on screen, not just in messages.
        Some(Value::Real(n)) => format_gm_number(*n),
        None => String::new(),
    }
}

/// A string prompt's default. The Load object writes
/// `get_string('Username:',Monkey)`; the expression evaluator reduces that
/// object resource to object slot 0, and formatting that number is where the
/// stray `0` in the username field came from. An object constant is not text:
/// the runner's string form receives no default here, so the edit field starts
/// empty. A real string literal is still used verbatim; get_integer keeps its
/// numeric default through its own path.
fn string_default(args: &[Value], i: usize) -> String {
    match args.get(i) {
        Some(Value::Str(text)) => text.to_string(),
        Some(Value::Real(_)) | None => String::new(),
    }
}

fn num_arg(args: &[Value], i: usize) -> f64 {
    args.get(i).and_then(num).unwrap_or(0.0)
}

/// The DnD condition codes: 0 equal, 1 left < right, 2 right < left.
fn action_compare(lhs: f64, op: i64, rhs: f64) -> bool {
    match op {
        1 => lhs < rhs,
        2 => rhs < lhs,
        _ => lhs == rhs,
    }
}

/// GM's DnD comparison codes: 0 =, 1 <, 2 >, 3 <=, 4 >=, 5 !=.
fn compare(a: f64, op: i64, b: f64) -> bool {
    // GM8's DnD check codes, settled against the game's own data: the
    // monster collision "if hp ? 1" (die when hp < 1) uses op 1, and
    // draw.bars' anticheat "if lives ? 999/1000" (a hacker's inflated
    // lives) uses op 2 — so 1 is LESS and 2 is GREATER, not the reverse.
    match op {
        // The handler's equality is a plain double compare, not an epsilon:
        // GM's variables are doubles and `=` means bit-identical values.
        0 => a == b,
        1 => a < b,
        2 => a > b,
        3 => a <= b,
        4 => a >= b,
        5 => a != b,
        _ => false,
    }
}

/// The runner's own text for a first parameter that is not a direction pad.
const WRONG_MOVE_ARGUMENT: &str = "Wrong argument to action_move().";

/// Which of the nine pad positions carry a `1`, as 1-based positions.
fn pad_marks(pad: &str) -> Vec<usize> {
    pad.as_bytes()
        .iter()
        .enumerate()
        .filter(|(_, b)| **b == b'1')
        .map(|(i, _)| i + 1)
        .collect()
}

/// The direction pad, position by position, as the runner's table has it
/// (`0x54add9`-`0x54ae77`): 1 = 225, 2 = 270, 3 = 315, 4 = 180, 5 = stop,
/// 6 = 0, 7 = 135, 8 = 90, 9 = 45 degrees — the 3x3 grid with y down. `None`
/// marks a position that is not set, and the stop position carries `None` too.
fn direction_pad(pad: &str) -> Option<Vec<Option<f64>>> {
    const ANGLES: [Option<f64>; 9] = [
        Some(225.0),
        Some(270.0),
        Some(315.0),
        Some(180.0),
        None,
        Some(0.0),
        Some(135.0),
        Some(90.0),
        Some(45.0),
    ];
    if pad.len() != 9 {
        return None;
    }
    let mut out = vec![None; 9];
    for (i, b) in pad.as_bytes().iter().enumerate() {
        match b {
            b'0' => {}
            b'1' => out[i] = ANGLES[i],
            _ => return None,
        }
    }
    Some(out)
}

fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Real(n) => Some(*n),
        Value::Str(_) => None,
    }
}


/// A sprite draw with the sprite's origin carried along, so the renderer can
/// place it the way the runner does: the origin lands on (x, y).
fn gmrt_op_sprite(sprite: i32, subimg: f64, x: f64, y: f64, xs: f64, ys: f64, colour: u32, alpha: f64) -> crate::draw::Op {
    if crate::debug::flags().trace_rect {
        eprintln!("sprite {} at {},{} scale {},{}", sprite, x, y, xs, ys);
    }
    crate::draw::Op::Sprite { sprite, subimg, x, y, xscale: xs, yscale: ys, rot: 0.0, colour, alpha }
}

/// GM prints a real without a trailing `.0` and with two decimals otherwise.
fn format_gm_number(n: f64) -> String {
    if (n - n.round()).abs() < 1e-9 {
        format!("{}", n.round() as i64)
    } else {
        format!("{n:.2}")
    }
}


/// The runner's `round()` and every integer argument coercion go through the
/// x87 `fistp` helper FUN_00403498, whose rounding mode is the default
/// round-to-nearest-even: round(2.5) = 2, round(3.5) = 4.
fn gm_round(v: f64) -> f64 {
    v.round_ties_even()
}


/// A `&'static str` from an owned message, for the error variants that carry
/// one. The messages are rare (I/O failures) and live for the process.
pub(crate) fn leak(message: String) -> &'static str {
    Box::leak(message.into_boxed_str())
}
