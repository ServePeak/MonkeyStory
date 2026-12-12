//! The `action_*` (DnD) builtins, split out of `builtins::call`.
//!
//! `call` delegates here through a guard arm placed after its literal
//! arms, so names with a literal arm (mixed `action_*` aliases included)
//! never reach this module; the arms here are verbatim from the original
//! single match (same order, same bodies).

use crate::builtins::*;
use crate::world::World;
use gmvm::error::Error;
use gmvm::value::Value;

/// Dispatch one DnD `action_*` builtin. Unknown names return the same
/// not-implemented error as the main dispatcher (see `implements`).
pub fn call(world: &mut World, name: &str, args: &[Value]) -> Result<Value, Error> {
    match name {
        "action_create_object" => {
            if crate::debug::flags().trace_create {
                let oname = world
                    .objects
                    .get(
                        world
                            .get_ref(world.self_id)
                            .map(|r| r.object)
                            .unwrap_or(usize::MAX),
                    )
                    .map(|o| o.name.clone())
                    .unwrap_or_default();
                eprintln!(
                    "dnd-create: object {} (self {} = {} at {:?}) event {}/{} rel={} args={:?}",
                    args.first().and_then(num).unwrap_or(-1.0),
                    world.self_id,
                    oname,
                    world
                        .get_ref(world.self_id)
                        .map(|p| (p.x, p.y))
                        .unwrap_or((f64::NAN, f64::NAN)),
                    world.current_event.0,
                    world.current_event.1,
                    world.action_relative,
                    args
                );
            }
            // table_0054b560 rounds the object through FUN_00403498 before
            // FUN_004afcc4 validates it; the old raw cast created object 1 for
            // 1.6 and accepted 2.6 as object 2.
            let object = gm_round(args.first().and_then(num).unwrap_or(0.0)) as i64;
            if object < 0 || object as usize >= world.objects.len() {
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
            let mut inst = world.get(id)?;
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
            place(&mut inst, nx, ny);
            let placed = (inst.x, inst.y);
            // End the borrow before the Create event runs (the MutInstance
            // guard holds the world borrow until it drops).
            drop(inst);
            // GM runs the Create event before the action returns.
            if crate::debug::flags().trace_create {
                eprintln!(
                    "  create pos: rel={relative} px=({px},{py}) x={x:?} y={y:?} -> inst=({},{})",
                    placed.0, placed.1
                );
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
                let (sx, sy) = world.get_ref(id).map(|i| (i.x, i.y)).unwrap_or((nx, ny));
                let (vx, vy) = world
                    .views
                    .list
                    .first()
                    .map(|v| (v.xview as f64, v.yview as f64))
                    .unwrap_or((0.0, 0.0));
                let monkey = world.live().find(|i| i.object == 0).map(|i| i.id);
                if let Some(monkey) = monkey {
                    if let Ok(mut m) = world.get(monkey) {
                        m.vars.insert("xper".into(), Value::Real(sx - vx));
                        m.vars.insert("yper".into(), Value::Real(sy - vy));
                    }
                }
            }
            // The runner leaves the created instance exactly where the event
            // put it, even if its mask overlaps a solid. No spawn settling.
            if crate::debug::flags().trace_create {
                let after = world
                    .get_ref(id)
                    .map(|p| (p.x, p.y))
                    .unwrap_or((f64::NAN, f64::NAN));
                eprintln!("  create AFTER event: ({}, {})", after.0, after.1);
            }
            Ok(Value::Real(id as f64))
        }
        "action_set_alarm" => {
            // The DnD action's parameters are (steps, alarm number): the record
            // for the Play button is ["15", "0"].
            let value = crate::alarms::steps(args.first().and_then(num).unwrap_or(0.0));
            // table_0054bcb4 rounds the slot through FUN_00403498 too, then
            // FUN_004ab35c rejects anything outside 0..12. The old cast put
            // 2.6 in slot 2 and -0.6 in slot 0.
            let slot = gm_round(args.get(1).and_then(num).unwrap_or(-1.0)) as i64;
            if crate::debug::flags().trace_create {
                let oname = world
                    .objects
                    .get(
                        world
                            .get_ref(world.self_id)
                            .map(|r| r.object)
                            .unwrap_or(usize::MAX),
                    )
                    .map(|o| o.name.clone())
                    .unwrap_or_default();
                eprintln!(
                    "set-alarm: self {} ({}) slot {} steps {} from event {}/{}",
                    world.self_id, oname, slot, value, world.current_event.0, world.current_event.1
                );
            }
            let id = world.self_id;
            if let Ok(mut inst) = world.get(id) {
                if (0..12).contains(&slot) {
                    inst.set_alarm(slot as usize, value);
                }
            }
            Ok(Value::Real(0.0))
        }
        // Conditions: read the variable, compare, answer 1 or 0.
        // Comparison codes for these are the runner's own (0x0054cd2c,
        // 0x0054c7e0): 0 equal, 1 left < right, 2 right < left. The game's
        // records only ever carry those three (`dump_conditions`: the third
        // parameter is "0", "1" or "2" in every record), so this is the whole
        // table `compare` also spells out.
        "action_if_variable" => {
            let lhs = num_arg(args, 0);
            let rhs = num_arg(args, 1);
            let op = num_arg(args, 2) as i64;
            Ok(Value::Real(if action_compare(lhs, op, rhs) {
                1.0
            } else {
                0.0
            }))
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
                world.count_of_object(object as usize) as f64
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
            let truth = if args.len() > 1 {
                v == num_arg(args, 1)
            } else {
                v != 0.0
            };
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
            let current = if name.contains("life") {
                world.lives
            } else {
                world.score
            };
            Ok(Value::Real(if compare(current, op, value) {
                1.0
            } else {
                0.0
            }))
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
            world.lives = if world.action_relative {
                old + value
            } else {
                value
            };
            if old > 0.0 && world.lives < 1.0 {
                let ids: Vec<i32> = world.live().map(|i| i.id).collect();
                for id in ids {
                    crate::events::dispatch(world, id, 7, 6)?;
                }
            }
            Ok(Value::Real(0.0))
        }
        "action_surface" => Ok(Value::Real(0.0)),
        "action_if_health" => {
            // `FUN_0054d4e8` reads the health global (0x0058d49c) and compares it
            // with the value under the operator in the second parameter.
            let value = num_arg(args, 0);
            let op = num_arg(args, 1) as i64;
            Ok(Value::Real(if compare(world.health, op, value) {
                1.0
            } else {
                0.0
            }))
        }
        "action_if_object" => {
            // `action_if_object(object, x, y)`: the runner's
            // LAB_0054c88c rounds arg0 as the object, adds the caller's
            // position to arg1/arg2 when the action is relative, and calls
            // the place_meeting core (the precise mask test).
            let object = gm_round(num_arg(args, 0)) as i32;
            let mut x = num_arg(args, 1);
            let mut y = num_arg(args, 2);
            let me = world.self_id;
            if world.action_relative {
                if let Some(inst) = world.get_ref(me) {
                    x += inst.x;
                    y += inst.y;
                }
            }
            Ok(Value::Real(if world.meeting_at(me, x, y, object) {
                1.0
            } else {
                0.0
            }))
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
            let object = gm_round(num_arg(args, 2)) as i32;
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
        "action_set_gravity" => {
            // `action_set_gravity(direction, gravity)`: the first parameter is
            // the direction, the second the magnitude. Setting only `gravity`
            // made the Monkey's own `action_set_gravity(270, 0.5)` store 270,
            // so gravity pulled at 270 px/step and the terminal-speed clamp
            // snapped every fall to 12 px/frame — the landing overshot the
            // platform and the collision handler slid the player sideways.
            let direction = num_arg(args, 0);
            let gravity = num_arg(args, 1);
            let relative = world.action_relative;
            let id = world.self_id;
            if let Ok(mut inst) = world.get(id) {
                // FUN_0054af68's relative branch adds direction to +0x98 and
                // magnitude to +0xa0; only the absolute branch replaces both.
                if relative {
                    inst.gravity_direction += direction;
                    inst.gravity += gravity;
                } else {
                    inst.gravity_direction = direction;
                    inst.gravity = gravity;
                }
            }
            Ok(Value::Real(0.0))
        }
        "action_set_hspeed" => set_field(world, "hspeed", num_arg(args, 0)),
        "action_set_vspeed" => set_field(world, "vspeed", num_arg(args, 0)),
        "action_set_friction" => set_field(world, "friction", num_arg(args, 0)),
        "action_set_depth" => set_field(world, "depth", num_arg(args, 0)),
        "action_set_visible" => set_field(world, "visible", num_arg(args, 0)),
        "action_set_sprite" | "action_sprite_set" => {
            // sprite index, sub-image and speed. table_0054b98c rounds the
            // sprite through FUN_00403498 before FUN_004e55b4 validates and
            // sets it; the old cast made 1.6 select sprite 1.
            let sprite = gm_round(num_arg(args, 0)) as i32;
            // FUN_004e55b4 prints "Setting instance to non-existing sprite"
            // and skips FUN_004ab0f0 for a slot outside the sprite table. The
            // table then copies image_speed unconditionally, but image_index
            // only when the sub-image is at least the zero at 0x54b9d4.
            let exists = world.sprites.contains_key(&sprite);
            let subimage = num_arg(args, 1);
            let id = world.self_id;
            if let Ok(mut inst) = world.get(id) {
                if exists {
                    inst.sprite_index = sprite;
                }
                if subimage >= 0.0 {
                    inst.image_index = subimage;
                }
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
            world.health = if world.action_relative {
                old + value
            } else {
                value
            };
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
            world.score = if world.action_relative {
                world.score + value
            } else {
                value
            };
            Ok(Value::Real(0.0))
        }
        // Motion: absolute or relative to the caller's position.
        "action_move_to" => {
            // CAction+0x4c: relative moves are offsets from the caller's
            // position. The walking events use ("4+(spdb/5)", "0") with the
            // flag set.
            let relative = world.action_relative && !world.action_param_resource;
            let id = world.self_id;
            if let Ok(mut inst) = world.get(id) {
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
            // After the length check, the runner only looks for a `1`. A pad
            // with none jumps to the epilogue before the speed write
            // (0x54ad5e -> 0x54ae77), so it is a no-op, not an error.
            if pad_marks(&pad).is_empty() {
                return Ok(Value::Real(0.0));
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
            if let Ok(mut inst) = world.get(id) {
                let speed = if relative {
                    inst.speed() + speed
                } else {
                    speed
                };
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
            // 0x004e4c48) writes the delta through the normal component
            // setters, then sets speed: the instance faces the point and
            // moves at the given speed. The setters only refresh
            // direction/speed when the component actually changes
            // (FUN_004ab2dc/004ab310), so a zero delta over a moving instance
            // resets direction through FUN_004aade8's both-zero branch, while
            // a target equal to the current delta leaves the stored heading
            // alone. The speed setter (FUN_004ab2a8) likewise only re-derives
            // the components when the stored speed differs.
            let relative = world.action_relative;
            let (mut x, mut y) = (num_arg(args, 0), num_arg(args, 1));
            let speed = num_arg(args, 2);
            let id = world.self_id;
            if let Ok(mut inst) = world.get(id) {
                if relative {
                    x += inst.x;
                    y += inst.y;
                }
                let (dx, dy) = (x - inst.x, y - inst.y);
                let mut changed = false;
                if inst.hspeed != dx {
                    inst.hspeed = dx;
                    changed = true;
                }
                if inst.vspeed != dy {
                    inst.vspeed = dy;
                    changed = true;
                }
                if changed {
                    inst.refresh_direction();
                }
                let direction = inst.direction();
                if inst.speed() != speed {
                    inst.set_speed_direction(speed, direction);
                }
            }
            Ok(Value::Real(0.0))
        }
        "action_set_motion" => {
            // The absolute branch is direction setter then speed setter. The
            // relative branch (FUN_004abfbc) adds cos(dir)*speed to hspeed and
            // -sin(dir)*speed to vspeed, then refreshes direction/speed.
            let direction = num_arg(args, 0);
            let speed = num_arg(args, 1);
            let relative = world.action_relative;
            let id = world.self_id;
            if let Ok(mut inst) = world.get(id) {
                if relative {
                    let rad = direction.to_radians();
                    inst.hspeed += rad.cos() * speed;
                    inst.vspeed += -rad.sin() * speed;
                    inst.refresh_direction();
                } else {
                    inst.set_speed_direction(speed, direction);
                }
            }
            Ok(Value::Real(0.0))
        }
        "action_reverse_xdir" => {
            let id = world.self_id;
            if let Ok(mut inst) = world.get(id) {
                inst.hspeed = -inst.hspeed;
            }
            Ok(Value::Real(0.0))
        }
        "action_reverse_ydir" => {
            let id = world.self_id;
            if let Ok(mut inst) = world.get(id) {
                inst.vspeed = -inst.vspeed;
            }
            Ok(Value::Real(0.0))
        }
        "action_bounce" => {
            // `table_0054b320` passes "precise" = (first >= 0.5) and "against
            // all" = (second == 1.0) to `FUN_004e4ec0`. The core first tests
            // the caller's CURRENT position; when it still collides it restores
            // xprevious/yprevious (FUN_004abf7c) so every probe starts from the
            // last free position.
            //
            // precise=0 probes three positions - (x+hspeed, y), (x, y+vspeed)
            // and the diagonal - and reverses through the guarded component
            // setters (FUN_004ab2dc/004ab310), which refresh direction. It
            // reverses both when the two axis probes are free but the diagonal
            // is blocked as well.
            //
            // precise=1 sweeps candidate headings in 10-degree steps around a
            // circle of radius `speed`: 35 steps backwards, then 35 forwards
            // (0x4e4f8c/0x4e502f). Each probe is
            // (x + cos(a)*speed, y - sin(a)*speed). A collision keeps the sweep
            // going and remembers that a heading must be written; the first
            // free heading in each direction stops that sweep. The new heading
            // is `back + forward + 180 - round(direction/10)*10`, i.e. the
            // reverse of the blocked arc's midpoint; FUN_004ab23c writes it
            // modulo 360 and FUN_004aafe0 re-derives the components.
            //
            // The old arm probed one pixel along the sign of each component,
            // never restored the previous position and modelled precise as a
            // 35-step pixel back-out, so a wall a few pixels away was missed
            // and a precise bounce never turned the stored heading.
            let precise = num_arg(args, 0) >= 0.5;
            let against_all = num_arg(args, 1) == 1.0;
            let id = world.self_id;
            let Some((mut x, mut y, hs, vs, xp, yp)) = world
                .get_ref(id)
                .map(|i| (i.x, i.y, i.hspeed, i.vspeed, i.xprevious, i.yprevious))
            else {
                return Ok(Value::Real(0.0));
            };
            let mut remembered = false;
            if world.collides_at(id, x, y, against_all) {
                x = xp;
                y = yp;
                if let Ok(mut inst) = world.get(id) {
                    inst.x = x;
                    inst.y = y;
                }
                remembered = true;
            }
            if !precise {
                let blocked_x = world.collides_at(id, x + hs, y, against_all);
                let blocked_y = world.collides_at(id, x, y + vs, against_all);
                let blocked_xy = world.collides_at(id, x + hs, y + vs, against_all);
                let (reverse_x, reverse_y) = if blocked_x && blocked_y {
                    (true, true)
                } else if !blocked_x && !blocked_y {
                    (blocked_xy, blocked_xy)
                } else {
                    (blocked_x, blocked_y)
                };
                if let Ok(mut inst) = world.get(id) {
                    let mut changed = false;
                    if reverse_x && inst.hspeed != -inst.hspeed {
                        inst.hspeed = -inst.hspeed;
                        changed = true;
                    }
                    if reverse_y && inst.vspeed != -inst.vspeed {
                        inst.vspeed = -inst.vspeed;
                        changed = true;
                    }
                    if changed {
                        inst.refresh_direction();
                    }
                }
                return Ok(Value::Real(0.0));
            }
            let init =
                gm_round(world.get_ref(id).map(|i| i.direction()).unwrap_or(0.0) / 10.0) * 10.0;
            let speed = world.get_ref(id).map(|i| i.speed()).unwrap_or(0.0);
            let mut back = init;
            let mut forward = init;
            for _ in 0..35 {
                back -= 10.0;
                let rad = std::f64::consts::PI * back / 180.0;
                if !world.collides_at(
                    id,
                    x + rad.cos() * speed,
                    y - rad.sin() * speed,
                    against_all,
                ) {
                    break;
                }
                remembered = true;
            }
            for _ in 0..35 {
                forward += 10.0;
                let rad = std::f64::consts::PI * forward / 180.0;
                if !world.collides_at(
                    id,
                    x + rad.cos() * speed,
                    y - rad.sin() * speed,
                    against_all,
                ) {
                    break;
                }
                remembered = true;
            }
            if remembered {
                let heading = (back + forward + 180.0 - init).rem_euclid(360.0);
                if let Ok(mut inst) = world.get(id) {
                    if inst.direction() != heading {
                        inst.set_speed_direction(speed, heading);
                    }
                }
            }
            Ok(Value::Real(0.0))
        }
        "action_another_room" => {
            let r = num_arg(args, 0);
            world.room_change = Some(r as i32);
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
            world.dialog_closed();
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
            world
                .globals
                .insert("caption_score".into(), Value::Str(str_arg(args, 1).into()));
            set_global_bool(world, "show_lives", shown(num_arg(args, 2)));
            world
                .globals
                .insert("caption_lives".into(), Value::Str(str_arg(args, 3).into()));
            set_global_bool(world, "show_health", shown(num_arg(args, 4)));
            world
                .globals
                .insert("caption_health".into(), Value::Str(str_arg(args, 5).into()));
            set_global_bool(world, "caption_set", true);
            Ok(Value::Real(0.0))
        }
        // `action_move_start` (0x0054b0a4 -> 0x004abf7c): back to the position
        // the instance had when the room started (fields +0x60/+0x68).
        "action_move_start" => {
            let id = world.self_id;
            if let Ok(mut inst) = world.get(id) {
                let (x, y) = (inst.xstart, inst.ystart);
                inst.x = x;
                inst.y = y;
            }
            Ok(Value::Real(0.0))
        }
        // `action_change_object` (0x0054b8d0 -> 0x004e532c): the parameters are
        // (object, performs events). The old instance is destroyed, the new one
        // takes its state, and when the flag is set both events run. Both
        // numbers are rounded through FUN_00403498 first, and the flag is the
        // loaded integer compared with 0.5 (`seta`), so it means
        // `round(flag) > 0.5` — a truncating cast chose the wrong object slot
        // for 1.6 and treated 0.4 as "perform".
        "action_change_object" => {
            let object = gm_round(num_arg(args, 0)) as i64;
            let performs_events = gm_round(num_arg(args, 1)) > 0.5;
            let id = world.self_id;
            if !(0..world.objects.len() as i64).contains(&object) {
                return Err(Error::Message(leak(format!(
                    "Asking to change into non-existing object: {object}"
                ))));
            }
            let object = object as usize;
            if performs_events {
                world.dispatch_event(id, 1, 0)?;
            }
            let new = world.create_from(object, id);
            if let (Some(old), Ok(mut fresh)) = (world.get_ref(id).cloned(), world.get(new)) {
                carry_instance_state(&old, &mut fresh);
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
            // table_0054b684 rounds the object before FUN_004afcc4, like the
            // plain create action.
            let object = gm_round(num_arg(args, 0)) as i64;
            if !(0..world.objects.len() as i64).contains(&object) {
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
            if let Ok(mut inst) = world.get(new) {
                place(&mut inst, x, y);
                inst.set_speed_direction(num_arg(args, 3), num_arg(args, 4));
            }
            world.dispatch_event(new, 0, 0)?;
            Ok(Value::Real(0.0))
        }
        // `action_move_contact` (0x0054b2e8 -> 0x004e4cb8): if the caller is
        // currently in contact, do nothing; otherwise step one pixel at a time
        // in `direction`, up to `maximum distance` (1000 when that is not
        // positive), stopping the moment the next pixel would collide. The
        // third parameter selects "against: all objects" (≥0.5) or solid only.
        "action_move_contact" => {
            let direction = num_arg(args, 0);
            let maximum = num_arg(args, 1);
            let against_all = num_arg(args, 2) >= 0.5;
            let steps = if maximum > 0.0 {
                gm_round(maximum) as i64
            } else {
                1000
            };
            let id = world.self_id;
            let radius = direction.to_radians();
            // GM's direction convention is y-down: 90 points UP, so the y
            // component is -sin, matching the runner's decompiled step
            // (FUN_004e4cb8: y += -in_ST0) and the port's own `lengthdir_y`.
            let (dx, dy) = (radius.cos(), -radius.sin());
            // The runner probes the CURRENT position before it steps
            // (0x4e4d25 -> 0x4e4d3c): an instance already touching a counted
            // obstacle returns without moving, even when the first step would
            // leave the overlap. The old loop started at the first candidate,
            // so an in-contact caller slid out of a solid by up to `maximum`.
            if let Some((x, y)) = world.get_ref(id).map(|i| (i.x, i.y)) {
                if world.collides_at(id, x, y, against_all) {
                    return Ok(Value::Real(0.0));
                }
            }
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
                if let Ok(mut inst) = world.get(id) {
                    inst.x = nx;
                    inst.y = ny;
                }
            }
            Ok(Value::Real(0.0))
        }
        // ---- maths and strings the game's own code leans on ----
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
            let text = runner_text_owned(str_arg(args, 0));
            // Two disjoint world fields: no clone of the font names and colours.
            world.messages.set_style(&world.message_style);
            let answer = world.messages.ask(&crate::message::Message::message(text));
            Ok(Value::Real(answer.button as f64))
        }
        _ => Err(Error::Message(Box::leak(
            format!("builtin {name} is not implemented in the runtime yet").into_boxed_str(),
        ))),
    }
}
