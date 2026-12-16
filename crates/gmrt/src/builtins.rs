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
pub(crate) fn place(inst: &mut Instance, x: f64, y: f64) {
    inst.x = x;
    inst.y = y;
    inst.xprevious = x;
    inst.yprevious = y;
    inst.xstart = x;
    inst.ystart = y;
}

/// `FUN_00549710` (halign) and `FUN_00549744` (valign): 1 is centre/middle,
/// 2 is right/bottom, and every other value is left/top. Their callers round
/// the GML real through `FUN_00403498` before the setter sees it.
pub(crate) fn alignment(value: f64) -> i32 {
    match gm_round(value) as i32 {
        1 => 1,
        2 => 2,
        _ => 0,
    }
}

/// Copy the state `instance_change`/`action_change_object` carries from the
/// old instance to its replacement, following `FUN_004ab670`.
///
/// The runner copies the whole CInstance and then sets the new object (and its
/// sprite, depth and object-defined flags) over it. So position, motion,
/// animation phase, alarms and user variables move across, while
/// `sprite_index`, `depth`, `visible`, `solid` and `persistent` come from the
/// new object's definition.
pub(crate) fn carry_instance_state(old: &Instance, fresh: &mut Instance) {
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

/// Dispatch one builtin by name. `action_*` names go to
/// `crate::builtins_actions::call`; everything else is handled here.
/// Unknown names return the not-implemented error `implements` probes for.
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
        "action_restart_game" | "game_restart" => {
            // The runner keeps one room-state word (`*0x58f604`), and
            // `game_restart` writes its restart value (-200) over any load
            // (-300) requested earlier in the same event. The port has two
            // fields, and the frame loop acts on `room_change` before it acts
            // on `restart`; clear both so the restart wins as it does in the
            // runner instead of warping first and then restarting. The -200
            // write also replaces an earlier `game_end` (-100), so clear that
            // flag too: the frame loop checks `restart` before `quit`.
            world.restart = true;
            world.quit = false;
            world.room_change = None;
            world.pending_load = None;
            world.pending_dialog = None;
            world.dialog_answer = None;
            Ok(Value::Real(0.0))
        }
        "action_end_game" | "game_end" => {
            // The runner sets the quit flag the main loop watches; the binary
            // reads `world.quit` and closes. Its state word is the
            // dispatcher's early return, so a warp or load requested earlier
            // in the same event never runs. The -100 write also replaces an
            // earlier restart (-200), so clear that flag.
            world.quit = true;
            world.restart = false;
            world.room_change = None;
            world.pending_load = None;
            world.pending_dialog = None;
            world.dialog_answer = None;
            Ok(Value::Real(0.0))
        }
        // A 3D surface action: nothing to do in a 2D port.
        "room_goto" | "room_restart" => {
            // room_restart (table_0055d098) passes the *current* room index to
            // FUN_004e5668. Treating it as room 0 restarts the title instead
            // of the room the event runs in.
            let target = if name == "room_restart" {
                world.current_room.unwrap_or(0) as f64
            } else {
                args.first().and_then(num).unwrap_or(0.0)
            };
            // `FUN_004e5668` writes the runner's one room-state word, so
            // this overwrites a `game_load` (-300) requested earlier in the
            // same event: the warp wins and the dump is dropped.
            world.room_change = Some(target as i32);
            world.pending_load = None;
            world.pending_dialog = None;
            world.dialog_answer = None;
            Ok(Value::Real(0.0))
        }
        // `FUN_004e5794` / `FUN_004e571c`: walk the room order. At either end
        // the runner prints its message and LATCHES the room-state word
        // (`*0x58f604 = 0xfffffe70`), then returns normally: the rest of the
        // event chain keeps running. The dispatcher handles that -400 word
        // exactly like `game_end`'s -100, so the game ends at the end of the
        // frame; returning Err here aborted the whole frame instead.
        "room_goto_next" | "action_next_room" => {
            let current = world.current_room.unwrap_or(0);
            match world.room_next(current) {
                Some(next) => world.room_change = Some(next),
                None => {
                    eprintln!("Moving to next room after the last room.");
                    // -400 is handled by the frame dispatcher exactly like
                    // `game_end`'s -100: the running flag is cleared and the
                    // wrapper runs the Game End teardown. Overwrite the other
                    // pending state the way the one room-state word does.
                    world.quit = true;
                    world.restart = false;
                    world.room_change = None;
                }
            }
            // The walker writes the runner's one room-state word; at the end
            // of the order it latches the early-return word (-400) instead.
            // Either way a load requested earlier in this event is superseded.
            world.pending_load = None;
            world.pending_dialog = None;
            world.dialog_answer = None;
            Ok(Value::Real(0.0))
        }
        "room_goto_previous" | "action_previous_room" => {
            let current = world.current_room.unwrap_or(0);
            match world.room_previous(current) {
                Some(previous) => world.room_change = Some(previous),
                None => {
                    eprintln!("Moving to previous room before the first room.");
                    // The other end writes the same -400 early-return word.
                    world.quit = true;
                    world.restart = false;
                    world.room_change = None;
                }
            }
            // Same overwrite at the other end of the order.
            world.pending_load = None;
            world.pending_dialog = None;
            world.dialog_answer = None;
            Ok(Value::Real(0.0))
        }
        // The four readers, all defined on the room order (`FUN_004b0e78`
        // room_first, `FUN_004b0e80` room_last, `FUN_004b0e90`/`e0c4` the
        // neighbours). `room_next`/`room_previous` return -1 at the ends.
        "room_first" => Ok(Value::Real(
            world.room_first().map(|r| r as f64).unwrap_or(-1.0),
        )),
        "room_last" => Ok(Value::Real(
            world.room_last().map(|r| r as f64).unwrap_or(-1.0),
        )),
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
        "arctan2" => Ok(Value::Real(
            num_arg(args, 0).atan2(num_arg(args, 1)).to_degrees(),
        )),
        "degtorad" => Ok(Value::Real(num_arg(args, 0).to_radians())),
        "radtodeg" => Ok(Value::Real(num_arg(args, 0).to_degrees())),
        "min" => Ok(Value::Real(num_arg(args, 0).min(num_arg(args, 1)))),
        "max" => Ok(Value::Real(num_arg(args, 0).max(num_arg(args, 1)))),
        "sign" => {
            let v = num_arg(args, 0);
            Ok(Value::Real(if v > 0.0 {
                1.0
            } else if v < 0.0 {
                -1.0
            } else {
                0.0
            }))
        }
        "lengthdir_x" => {
            let len = num_arg(args, 0);
            let dir = num_arg(args, 1).to_radians();
            Ok(Value::Real(snap_lengthdir(len * dir.cos())))
        }
        "lengthdir_y" => {
            let len = num_arg(args, 0);
            let dir = num_arg(args, 1).to_radians();
            Ok(Value::Real(snap_lengthdir(-len * dir.sin())))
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
            // `table_00550680`: FUN_004238e8 is `floor` (fistp under a
            // truncating control word, minus one below zero), then
            // FUN_0040338c(floor + 1) advances the LCG even when the range
            // is zero. A zero-range early return skipped that draw and
            // shifted every later random call.
            let n = num_arg(args, 0).floor() as i32;
            Ok(Value::Real(
                world.random(n.wrapping_add(1) as u32) as i32 as f64
            ))
        }
        // `string` (`FUN_0052939c` registering `table_00551338`): an argument
        // already tagged as a string is copied through unchanged. The old
        // implementation always coerced to a number, so `string(amount)`
        // turned a typed name into "0" — the name was stored but never drawn.
        "string" => match args.first() {
            Some(Value::Str(s)) => Ok(Value::Str(s.clone())),
            _ => Ok(Value::Str(
                format_gm_number(num_arg(args, 0)).as_str().into(),
            )),
        },
        "string_length" => Ok(Value::Real(str_arg(args, 0).chars().count() as f64)),
        "string_copy" => {
            let text = str_arg(args, 0);
            let start = num_arg(args, 1).max(1.0) as usize;
            let count = num_arg(args, 2).max(0.0) as usize;
            Ok(Value::Str(
                text.chars()
                    .skip(start - 1)
                    .take(count)
                    .collect::<String>()
                    .as_str()
                    .into(),
            ))
        }
        "string_pos" => {
            let needle = str_arg(args, 0);
            let hay = str_arg(args, 1);
            Ok(Value::Real(
                hay.find(&needle).map(|i| i as f64 + 1.0).unwrap_or(0.0),
            ))
        }
        "string_char_at" => {
            let text = str_arg(args, 0);
            let at = num_arg(args, 1).max(1.0) as usize;
            Ok(Value::Str(
                text.chars()
                    .nth(at - 1)
                    .map(|c| c.to_string())
                    .unwrap_or_default()
                    .as_str()
                    .into(),
            ))
        }
        "real" => Ok(Value::Real(match &args.first() {
            Some(Value::Real(n)) => *n,
            Some(Value::Str(s)) => s.trim().parse::<f64>().unwrap_or(0.0),
            None => 0.0,
        })),
        // ---- instances ----
        "instance_create" => {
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
                    "create: object {} at {},{} (self {} = {})",
                    num_arg(args, 2),
                    num_arg(args, 0),
                    num_arg(args, 1),
                    world.self_id,
                    oname
                );
            }
            // FUN_0055c7cc rounds the object through FUN_00403498 before
            // FUN_004e523c validates and constructs it; truncating chose
            // object 1 for 1.6 and accepted 2.6 as object 2.
            let object = gm_round(num_arg(args, 2)) as i64;
            if object < 0 || object as usize >= world.objects.len() {
                return Err(Error::Message(leak(format!(
                    "Creating instance for non-existing object: {object}"
                ))));
            }
            let object = object as usize;
            // GML's instance_create takes ABSOLUTE room coordinates; only the
            // DnD create actions have a relative checkbox.
            let (x, y) = (num_arg(args, 0), num_arg(args, 1));
            let id = world.create_from(object, world.self_id);
            if let Ok(mut inst) = world.get(id) {
                place(&mut inst, x, y);
            }
            // GM runs the Create event (group 0) before instance_create returns.
            world.dispatch_event(id, 0, 0)?;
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
                let n = world.count_of_object(object.max(0) as usize);
                Ok(Value::Real(if object < 0 { 0.0 } else { n as f64 }))
            }
        }
        "instance_change" => {
            // The runner (FUN_004e532c) does NOT mutate the instance in place:
            // it fires Destroy on the old instance, creates a NEW instance of
            // the new object (new instance id), copies the old instance's
            // state into it, then fires Create on the new one. FUN_0055c888
            // rounds the object argument through FUN_00403498 before the
            // range check; truncating chose object 1 for 1.6 and turned a
            // negative slot into object 0 instead of rejecting it. Perform is
            // the raw second argument compared with the 0.5 float (`setae`).
            let object = gm_round(num_arg(args, 0)) as i64;
            if object < 0 || object as usize >= world.objects.len() {
                return Err(Error::Message(leak(format!(
                    "Asking to change into non-existing object: {object}"
                ))));
            }
            let object = object as usize;
            let perform = num_arg(args, 1) >= 0.5;
            let old = world.self_id;
            if perform {
                dispatch(world, old, 1, 0)?;
                world.self_id = old;
            }
            let new = world.create_from(object, old);
            if let Some(prev) = world.get_ref(old).cloned() {
                if let Ok(mut inst) = world.get(new) {
                    carry_instance_state(&prev, &mut inst);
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
            let (x, y) = (num_arg(args, 0), num_arg(args, 1));
            // FUN_0055af4c rounds the object, then resolves -1 to the self
            // instance's object slot and -2 to the other instance's before
            // FUN_004e49f0 runs the lookup.
            let mut object = gm_round(num_arg(args, 2)) as i32;
            if object == -1 {
                if let Some(inst) = world.get_ref(world.self_id) {
                    object = inst.object as i32;
                }
            }
            if object == -2 {
                if let Some(inst) = world.get_ref(world.other_id) {
                    object = inst.object as i32;
                }
            }
            let id = world.self_id;
            Ok(Value::Real(if world.meeting_at(id, x, y, object) {
                1.0
            } else {
                0.0
            }))
        }
        "move_towards_point" => {
            let (x, y, sp) = (num_arg(args, 0), num_arg(args, 1), num_arg(args, 2));
            let id = world.self_id;
            if let Ok(mut inst) = world.get(id) {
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
                    "game_save: self {} ({}) event {:?}",
                    world.self_id, oname, world.current_event
                );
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
            #[cfg(not(target_arch = "wasm32"))]
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let score = world.score;
            let lives = world.lives;
            let health = world.health;
            let room = world.current_room.unwrap_or(0);
            let mut instances = Vec::new();
            let mut instance_state = Vec::new();
            let mut string_vars = Vec::new();
            for (instance_index, i) in world.live().enumerate() {
                for (var_index, (_, v)) in i.vars.iter().enumerate() {
                    if matches!(v, Value::Str(s) if s.is_empty()) {
                        string_vars.push((instance_index, var_index));
                    }
                }
                instances.push((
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
                ));
                // FUN_004ab990 writes the built-in fields before the user
                // variables; keep them parallel to `instances` so a loaded
                // game resumes mid-jump with its alarms and sprite intact.
                instance_state.push(crate::save::InstanceState {
                    sprite_index: i.sprite_index,
                    image_index: i.image_index,
                    image_speed: i.image_speed,
                    image_xscale: i.image_xscale,
                    image_yscale: i.image_yscale,
                    angle: i.angle,
                    depth: i.depth,
                    xstart: i.xstart,
                    ystart: i.ystart,
                    xprevious: i.xprevious,
                    yprevious: i.yprevious,
                    hspeed: i.hspeed,
                    vspeed: i.vspeed,
                    last_direction: i.last_direction,
                    gravity: i.gravity,
                    gravity_direction: i.gravity_direction,
                    friction: i.friction,
                    visible: i.visible,
                    solid: i.solid,
                    persistent: i.persistent,
                    alarms: i.alarms,
                });
            }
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
                globals: world
                    .globals
                    .iter()
                    .map(|(k, v)| {
                        let id = world.resources.get(k).copied().unwrap_or(0.0) as u32;
                        (
                            id,
                            match v {
                                Value::Real(r) => *r,
                                Value::Str(_) => 0.0,
                            },
                        )
                    })
                    .collect(),
                trailing: [777, 888],
                room_count: 1,
                instances,
                named_globals: world
                    .globals
                    .iter()
                    .map(|(k, v)| {
                        let (value, text) = match v {
                            Value::Real(n) => (*n, String::new()),
                            Value::Str(s) => (0.0, s.to_string()),
                        };
                        (k.clone(), value, text)
                    })
                    .collect(),
                string_globals: world
                    .globals
                    .iter()
                    .enumerate()
                    .filter(|(_, (_, v))| matches!(v, Value::Str(s) if s.is_empty()))
                    .map(|(i, _)| i)
                    .collect(),
                string_vars,
                bool_flags: Vec::new(),
                instance_state,
            };
            Ok(Value::Real(if crate::save::write(&path, &save).is_ok() {
                1.0
            } else {
                0.0
            }))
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
            let save = match crate::save::read(&load_path) {
                Ok(save) => save,
                // A damaged file is not the same as "no save": report why the
                // load failed instead of silently answering 0 (G1).
                Err(e) => {
                    eprintln!("game_load: cannot read {}: {e}", load_path.display());
                    None
                }
            };
            if save.is_none() && load_path.is_file() {
                eprintln!("game_load: {} is not a save file", load_path.display());
            }
            if let Some(mut save) = save {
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
                // The Load object gets the username from `get_string`, not
                // from `namewrite`, so `cursorobject.name` would still be empty
                // after a load. The game's autosave (on level-up and quit)
                // calls `game_save(cursorobject.name)`; with an empty name that
                // call silently answers 0 and the resumed playthrough is never
                // saved. Carry the filename that was just loaded.
                let cursor = world
                    .live()
                    .find(|i| {
                        world
                            .objects
                            .get(i.object)
                            .map(|o| o.name == "cursorobject")
                            .unwrap_or(false)
                    })
                    .map(|i| i.id);
                if let Some(cursor) = cursor {
                    if let Ok(mut inst) = world.get(cursor) {
                        inst.vars
                            .insert("name".into(), Value::Str(name.as_str().into()));
                    }
                }
                // The real load travels to the saved room and rebuilds its
                // instances from the save dump: writing the live cursor here
                // would be wiped by apply_pending_load's `vars.clear()`. Carry
                // the filename inside the pending dump as well, so the new
                // room's cursor gets the name the autosave needs.
                let cursor_slot = world.objects.iter().position(|o| o.name == "cursorobject");
                if let Some(slot) = cursor_slot {
                    // Only annotate a cursor the save actually carries: a
                    // synthetic dump with no cursor must not gain an instance.
                    if let Some(entry) = save
                        .instances
                        .iter_mut()
                        .find(|(object, _, _, _)| *object == slot)
                    {
                        entry.3.retain(|(key, _, _)| key != "name");
                        entry.3.push(("name".into(), 0.0, name.to_string()));
                    }
                }
                world.pending_load = Some(save);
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
            Ok(Value::Real(if world.find_data_file(&name).is_some() {
                1.0
            } else {
                0.0
            }))
        }
        // ---- message boxes ----
        // The runner shows these in a form and runs a modal loop, so the event
        // that asked waits for the answer. The runtime hands the message to the
        // host and waits the same way; a headless host answers the first button
        // (or the game's own default for a prompt) and records it.
        "show_message" => {
            let text = runner_text_owned(str_arg(args, 0));
            // Two disjoint world fields: no clone of the font names and colours.
            world.messages.set_style(&world.message_style);
            let answer = world.ask_dialog(&crate::message::Message::message(text))?;
            world.dialog_closed();
            Ok(Value::Real(answer.button as f64))
        }
        "show_message_ext" => {
            let text = runner_text_owned(str_arg(args, 0));
            let buttons: Vec<String> = (1..=3)
                .map(|i| str_arg(args, i))
                .filter(|b| !b.is_empty())
                .collect();
            // Two disjoint world fields: no clone of the font names and colours.
            world.messages.set_style(&world.message_style);
            let answer = world.ask_dialog(&crate::message::Message::extended(text, buttons))?;
            world.dialog_closed();
            Ok(Value::Real(answer.button as f64))
        }
        "show_question" => {
            let text = str_arg(args, 0);
            // Two disjoint world fields: no clone of the font names and colours.
            world.messages.set_style(&world.message_style);
            let answer = world.ask_dialog(&crate::message::Message::question(text))?;
            world.dialog_closed();
            // The runner's form returns the button, and GML sees 1 for the first.
            Ok(Value::Real(if answer.button == 1 { 1.0 } else { 0.0 }))
        }
        "get_string" => {
            let prompt = runner_text_owned(str_arg(args, 0));
            let default = string_default(args, 1);
            // Two disjoint world fields: no clone of the font names and colours.
            world.messages.set_style(&world.message_style);
            let answer = world.ask_dialog(&crate::message::Message::input(
                prompt,
                default,
                crate::message::Input::Text,
            ))?;
            // The runner's `get_string` handler (`FUN_005647f0`) is the one
            // input dialog that calls `FUN_00513eb8` after the form closes;
            // `get_integer`'s (table_00564714) does not.
            world.dialog_closed();
            Ok(Value::Str(answer.text.as_str().into()))
        }
        "get_integer" => {
            let prompt = str_arg(args, 0);
            let default = str_arg(args, 1);
            // Two disjoint world fields: no clone of the font names and colours.
            world.messages.set_style(&world.message_style);
            let answer = world.ask_dialog(&crate::message::Message::input(
                prompt,
                default.clone(),
                crate::message::Input::Number,
            ))?;
            let typed = if answer.text.trim().is_empty() {
                default
            } else {
                answer.text
            };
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
        "message_button"
        | "message_mouse_color"
        | "message_input_color"
        | "message_position"
        | "message_input_font" => Ok(Value::Real(0.0)),
        // Runtime-compiled code: the game builds sprite names and evaluates
        // them, so this is load-bearing, not a nicety.
        "distance_to_object" => {
            // `FUN_0055b538` rounds its argument through the x87 round
            // (`FUN_00403498`, `fistp`), not a truncation: object 1.5
            // is slot 2, and a tie rounds to even.
            let object = num_arg(args, 0).round_ties_even() as i32;
            let id = world.self_id;
            // `FUN_0055b538`'s -2 branch passes the event's `other`
            // instance straight to the distance routine (`FUN_0055b438`);
            // a null `other` answers the -1 sentinel. -3 is all, an object
            // slot includes its filed children (`FUN_004ad930`), an odd
            // negative selects nothing, and an id >= 100000 is that exact
            // instance. The bucket query keeps an object lookup at
            // O(bucket): scanning every box with a hash-resolved
            // parent-chain walk per candidate cost ~35 µs per
            // NotSolidjump Step in the cage (14 instances, 1 Monkey).
            match world.min_distance_to(id, object) {
                None => Ok(Value::Real(-1.0)),
                // The runner's no-match sentinel (`FUN_0055b438`): a
                // finite stand-in for infinity, which the game compares
                // against plain distances.
                Some(best) => Ok(Value::Real(if best.is_finite() {
                    best
                } else {
                    1_000_000.0
                })),
            }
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
            // `FUN_0055352c` rounds the GML real through `FUN_00403498` (the
            // x87 round-to-nearest-even helper) before `FUN_0049c9cc` packs
            // the channels. A truncating cast made 0.6 channel 0 instead of
            // 1; the i64 step keeps the runner's 32-bit wrap, so a negative
            // colour masks to white rather than Rust's saturating 0.
            let colour = gm_round(num_arg(args, 0)) as i64 as u32;
            world.draw.state.colour = colour & 0x00FF_FFFF;
            Ok(Value::Real(0.0))
        }
        "draw_set_alpha" => {
            world.draw.state.alpha = num_arg(args, 0).clamp(0.0, 1.0);
            Ok(Value::Real(0.0))
        }
        "draw_set_font" | "action_font" => {
            // FUN_0054e9f8 rounds each parameter before its setter:
            // `fld [ebx+8]; call 0x403498; call 0x5496e0`, then
            // `fld [ebx+0x20]; call 0x403498; call 0x549710`
            // (0x54e9fb-0x54ea14). The GML wrapper FUN_00554264 rounds the
            // font the same way. A truncating cast made 2.6 font 2, and
            // made an alignment of 1.6 centre instead of right.
            world.draw.state.font = gm_round(num_arg(args, 0)) as i32;
            // The DnD action's second parameter is the alignment: 0 left,
            // 1 centre, 2 right.
            if name == "action_font" {
                world.draw.state.halign = alignment(num_arg(args, 1));
            }
            Ok(Value::Real(0.0))
        }
        "draw_set_halign" => {
            // FUN_0055427c: round through FUN_00403498, then FUN_00549710.
            world.draw.state.halign = alignment(num_arg(args, 0));
            Ok(Value::Real(0.0))
        }
        "draw_set_valign" => {
            // FUN_00554294: round through FUN_00403498, then FUN_00549744.
            world.draw.state.valign = alignment(num_arg(args, 0));
            Ok(Value::Real(0.0))
        }
        "draw_self" => {
            let id = world.self_id;
            if let Some(inst) = world.get_ref(id) {
                let (subimg, x, y, xs, ys) = (
                    inst.image_index,
                    inst.x,
                    inst.y,
                    inst.image_xscale,
                    inst.image_yscale,
                );
                let sprite = world.sprite_of(inst);
                world
                    .draw
                    .implicit_sprite(sprite, subimg, x, y, xs, ys, 0.0);
            }
            Ok(Value::Real(0.0))
        }
        "draw_sprite" | "action_draw_sprite" => {
            // Both tables convert the sprite slot through the x87 `fistp`
            // helper at 0x403498 (0x54e1c5 in the action wrapper, 0x554b1b
            // in the GML one), which rounds to nearest-even. Truncating chose
            // the neighbouring sprite for a fractional argument.
            let sprite = gm_round(num_arg(args, 0)) as i32;
            let (mut x, mut y, subimg) = if name == "action_draw_sprite" {
                (num_arg(args, 1), num_arg(args, 2), num_arg(args, 3))
            } else {
                (num_arg(args, 2), num_arg(args, 3), num_arg(args, 1))
            };
            let (ox, oy) = relative_offset(world);
            x += ox;
            y += oy;
            // The two surfaces convert the frame differently, and it shows
            // on an animated image_index:
            // - the DnD action compares the RAW double at CAction+0x50 with
            //   zero (0x54e1f6) and floors the survivor through
            //   FUN_004238e8;
            // - the GML function rounds the double first (0x554b1e) and tests
            //   that rounded value, so 2.6 draws frame 3 and -0.4 draws frame
            //   0 instead of the instance frame.
            // Both floor the image_index they fall back to. Passing the raw
            // fraction through made the renderer's floor pick the wrong
            // frame after the wrap (image_index 2.7 drew frame 2, not 3).
            let subimg = if name == "action_draw_sprite" {
                if subimg < 0.0 {
                    world.self_image_index().floor()
                } else {
                    subimg.floor()
                }
            } else {
                let rounded = gm_round(subimg);
                if rounded < 0.0 {
                    world.self_image_index().floor()
                } else {
                    rounded
                }
            };
            // The runner wraps the sub-image index modulo the frame count
            // (FUN_004a5aa4/FUN_004a5a58); the value reaching the wrap is
            // already an integer.
            let frames = world.frames_of_sprite(sprite);
            let subimg = if frames > 0.0 {
                subimg.rem_euclid(frames)
            } else {
                subimg
            };
            // GM8's `draw_sprite` blends with the instance's `image_blend`
            // (white; this game never writes it), not with `draw_set_colour`
            // — the game leaves that black around text, and multiplying by it
            // rendered every explicitly drawn sprite as a silhouette.
            //
            // The alpha is hard-coded opaque on BOTH paths. The DnD action
            // (table_0054e1b8 -> FUN_004a5aa4) passes 1.0 explicitly. The GML
            // function (table_00554b10 -> FUN_004a5a58 -> FUN_004a3a38) calls
            // FUN_004a360c with the constant colour 0xffffffff; that routine
            // writes it as every vertex's diffuse colour and never reads its
            // third argument, so the packed draw alpha (DAT_0058d344) is
            // discarded. Reading the state here faded the status bar under
            // `draw_set_alpha(0.7)` and every GML sprite left after the map's
            // 0.75 overlay in the same frame.
            let (colour, alpha) = (0x00FF_FFFF, 1.0);
            world.draw.push(gmrt_op_sprite(
                sprite, subimg, x, y, 1.0, 1.0, colour, alpha,
            ));
            Ok(Value::Real(0.0))
        }
        "draw_sprite_ext"
        | "draw_sprite_stretched"
        | "draw_sprite_part"
        | "draw_sprite_part_ext" => {
            // Every one of the ext/stretched/part wrappers rounds the sprite
            // slot with the same 0x403498 helper (0x554bd9, 0x554cb1,
            // 0x554d91, 0x554fb9).
            let sprite = gm_round(num_arg(args, 0)) as i32;
            let subimg = num_arg(args, 1);
            // `subimg = -1` means the calling instance's current image_index,
            // not the last frame. The EXP bar calls
            // `draw_sprite_part(Expfilled,-1,...)` for exactly that. The
            // wrappers round the argument first (0x554bb7 etc.) and test the
            // ROUNDED value, then floor the fallen-back image_index, so a
            // fractional image_index draws its nearest frame.
            let rounded = gm_round(subimg);
            let subimg = if rounded < 0.0 {
                world.self_image_index().floor()
            } else {
                rounded
            };
            // Same modulo wrap as draw_sprite; the argument is a sprite slot.
            let frames = world.frames_of_sprite(sprite);
            let subimg = if frames > 0.0 {
                subimg.rem_euclid(frames)
            } else {
                subimg
            };
            // The runner's `draw_sprite_part` (table_00554c84 ->
            // FUN_004a5bf8 -> FUN_004a3d84) and `draw_sprite_stretched`
            // (table_00554f8c -> FUN_004a5b34 -> FUN_004a3ad8) pass the
            // constant white 0xffffff and the double 1.0 where the `_ext`
            // tables pass their colour/alpha arguments. Neither reads the
            // packed draw state (DAT_0058d344/348), so both are opaque white,
            // exactly as `draw_sprite` is. Only the `_ext` forms take an
            // explicit colour and alpha. Tinting the MP/EXP bar strips with
            // the draw colour is what turned the MP bar the wrong colour; the
            // EXP wrapper's `draw_set_alpha(0.5)` is discarded for the same
            // reason.
            let hard_white = matches!(name, "draw_sprite_part" | "draw_sprite_stretched");
            let colour = if hard_white {
                0x00FF_FFFF
            } else {
                world.draw.state.colour
            };
            let alpha = if hard_white {
                1.0
            } else {
                world.draw.state.alpha
            };
            let op = if name == "draw_sprite_stretched" {
                if crate::debug::flags().trace_rect {
                    eprintln!(
                        "stretched sprite {} at {},{} {}x{}",
                        sprite,
                        num_arg(args, 2),
                        num_arg(args, 3),
                        num_arg(args, 4),
                        num_arg(args, 5)
                    );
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
                    alpha: if args.len() > 8 {
                        num_arg(args, 8)
                    } else {
                        alpha
                    },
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
                    xscale: if args.len() > 8 {
                        num_arg(args, 8)
                    } else {
                        1.0
                    },
                    yscale: if args.len() > 9 {
                        num_arg(args, 9)
                    } else {
                        1.0
                    },
                    colour: if args.len() > 10 {
                        num_arg(args, 10) as u32 & 0x00FF_FFFF
                    } else {
                        colour
                    },
                    alpha: if args.len() > 11 {
                        num_arg(args, 11)
                    } else {
                        alpha
                    },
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
            let text = runner_text_owned(text);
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
            world.draw.push(crate::draw::Op::Text {
                font,
                text,
                x,
                y,
                colour,
                alpha,
                halign,
                valign,
            });
            Ok(Value::Real(0.0))
        }
        "draw_rectangle" | "action_draw_rectangle" => {
            let (x1, y1, x2, y2) = (
                num_arg(args, 0),
                num_arg(args, 1),
                num_arg(args, 2),
                num_arg(args, 3),
            );
            if crate::debug::flags().trace_rect {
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
                    "rect {} {} {} {} self {} ({})",
                    x1, y1, x2, y2, world.self_id, oname
                );
            }
            let (mut x1, mut y1, mut x2, mut y2) = (
                num_arg(args, 0),
                num_arg(args, 1),
                num_arg(args, 2),
                num_arg(args, 3),
            );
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
            world.draw.push(crate::draw::Op::Rectangle {
                x1,
                y1,
                x2,
                y2,
                filled,
                colour,
                alpha,
            });
            Ok(Value::Real(0.0))
        }
        "draw_ellipse" | "action_draw_ellipse" => {
            let (mut x1, mut y1, mut x2, mut y2) = (
                num_arg(args, 0),
                num_arg(args, 1),
                num_arg(args, 2),
                num_arg(args, 3),
            );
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
            world.draw.push(crate::draw::Op::Ellipse {
                x1,
                y1,
                x2,
                y2,
                filled,
                colour,
                alpha,
            });
            Ok(Value::Real(0.0))
        }
        "draw_line" | "action_draw_line" => {
            let (mut x1, mut y1, mut x2, mut y2) = (
                num_arg(args, 0),
                num_arg(args, 1),
                num_arg(args, 2),
                num_arg(args, 3),
            );
            let (ox, oy) = relative_offset(world);
            x1 += ox;
            y1 += oy;
            x2 += ox;
            y2 += oy;
            let (colour, alpha) = (world.draw.state.colour, world.draw.state.alpha);
            world.draw.push(crate::draw::Op::Line {
                x1,
                y1,
                x2,
                y2,
                colour,
                alpha,
            });
            Ok(Value::Real(0.0))
        }
        "draw_healthbar" => {
            // The GML `draw_healthbar` helper, kept for scripts that use it.
            let (x1, y1, x2, y2) = (
                num_arg(args, 0),
                num_arg(args, 1),
                num_arg(args, 2),
                num_arg(args, 3),
            );
            let amount = num_arg(args, 4).clamp(0.0, 100.0) / 100.0;
            let (colour, alpha) = (world.draw.state.colour, world.draw.state.alpha);
            world.draw.push(crate::draw::Op::Rectangle {
                x1,
                y1,
                x2,
                y2,
                filled: true,
                colour: 0x0000FF,
                alpha,
            });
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
            // The HP bar ignores the caller's colour argument (fixed red/green).
            let _ = colour;
            Ok(Value::Real(0.0))
        }
        "sound_loop" => {
            let Some(name) = sound_key(world, args, 0) else {
                return Ok(Value::Real(0.0));
            };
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
            // vk_nokey (0): 1 when NO key is held; vk_anykey (1): 1 when any
            // key is held. Out of range is a miss, not vk_nokey.
            let answer = match round_key(num_arg(args, 0)) {
                Some(0) => !world.any_key_held(),
                Some(1) => world.any_key_held(),
                Some(code) => world.key_held(code),
                None => false,
            };
            Ok(Value::Real(if answer { 1.0 } else { 0.0 }))
        }
        "keyboard_check_pressed" => {
            // The same 0/1 loop runs over the pressed table in
            // `table_00564d74`, not just over the held table.
            let answer = match round_key(num_arg(args, 0)) {
                Some(0) => !world.any_key_pressed(),
                Some(1) => world.any_key_pressed(),
                Some(code) => world.key_pressed(code),
                None => false,
            };
            Ok(Value::Real(if answer { 1.0 } else { 0.0 }))
        }
        "keyboard_check_released" => {
            let answer = match round_key(num_arg(args, 0)) {
                Some(0) => !world.any_key_released(),
                Some(1) => world.any_key_released(),
                Some(code) => world.key_released(code),
                None => false,
            };
            Ok(Value::Real(if answer { 1.0 } else { 0.0 }))
        }
        "mouse_check_button" => {
            // GML buttons are 1-based; the port's tables are 0-based. -1 is
            // mb_any and 0 is mb_none, each scanning slots 0..2.
            let answer = match round_mouse_button(num_arg(args, 0)) {
                Some(-1) => world.any_mouse_held(),
                Some(0) => !world.any_mouse_held(),
                Some(button) => world.mouse_held((button - 1) as u32),
                None => false,
            };
            Ok(Value::Real(if answer { 1.0 } else { 0.0 }))
        }
        "mouse_check_button_pressed" => {
            let answer = match round_mouse_button(num_arg(args, 0)) {
                Some(-1) => world.any_mouse_pressed(),
                Some(0) => !world.any_mouse_pressed(),
                Some(button) => world.input.mouse_pressed.contains(&((button - 1) as u32)),
                None => false,
            };
            Ok(Value::Real(if answer { 1.0 } else { 0.0 }))
        }
        "mouse_check_button_released" => {
            let answer = match round_mouse_button(num_arg(args, 0)) {
                Some(-1) => world.any_mouse_released(),
                Some(0) => !world.any_mouse_released(),
                Some(button) => world.input.mouse_released.contains(&((button - 1) as u32)),
                None => false,
            };
            Ok(Value::Real(if answer { 1.0 } else { 0.0 }))
        }
        n if n.starts_with("action_") => crate::builtins_actions::call(world, name, args),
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
pub(crate) fn relative_offset(world: &World) -> (f64, f64) {
    if !world.action_relative {
        return (0.0, 0.0);
    }
    world
        .get_ref(world.self_id)
        .map(|inst| (inst.x, inst.y))
        .unwrap_or((0.0, 0.0))
}

pub(crate) fn set_field(world: &mut World, field: &str, value: f64) -> Result<Value, Error> {
    let id = world.self_id;
    if let Ok(mut inst) = world.get(id) {
        inst.set(field, &Value::Real(value));
    }
    Ok(Value::Real(0.0))
}

/// The sound a GameMaker call names. The functions take the resource *index*
/// (the game writes `sound_loop(HenesysBGM)`, which its compiler turns into the
/// slot), while the audio seam and the sound table are keyed by name — so the
/// index is resolved here, and a string that is already a name still works.
pub(crate) fn sound_key(world: &World, args: &[Value], i: usize) -> Option<String> {
    match args.get(i) {
        // FUN_0054baa8, table_0054bb28 and table_0054bb90 all round the slot
        // through FUN_00403498 before FUN_00487354's range check and lookup.
        Some(Value::Real(n)) => world.sound_name(gm_round(*n) as i32),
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
pub(crate) fn start_sound(world: &mut World, name: &str, looping: bool) -> bool {
    // Borrow the entry. `.cloned()` copied the whole sample on every play (a
    // machine-gun hit copied its WAV per shot), and the music branch cloned
    // the entire sound table to work around the double borrow.
    let Some(entry) = world.sounds.get(name) else {
        return false;
    };
    if entry.kind == gmsnd::table::Kind::Effect {
        // The sample is shared with the table, so this is a refcount bump; the
        // rodio backend decodes straight out of the shared bytes. D12.
        world
            .audio
            .play_effect_shared(name, std::sync::Arc::clone(&entry.bytes), looping);
        return true;
    }
    // The runner's music device is single: a new track closes the old one
    // (`FUN_004859bc` -> `FUN_00483f28`), it does not mix two BGMs.
    world.audio.stop_music();
    let _ = std::fs::create_dir_all(&world.audio_dir);
    let dir = world.audio_dir.clone();
    // Split the world borrow: the table, the player and the device are
    // different fields, so nothing has to be copied to satisfy the compiler.
    let sounds: &gmsnd::table::Table = &world.sounds;
    let audio = &mut *world.audio;
    let music = &mut world.music;
    matches!(
        music.play(sounds, audio, name, looping, &dir),
        gmsnd::music::Outcome::Playing { .. }
    )
}

/// A global boolean, which GameMaker models as a real holding 0 or 1.
pub(crate) fn set_global_bool(world: &mut World, name: &str, value: bool) {
    world
        .globals
        .insert(name.to_string(), Value::Real(if value { 1.0 } else { 0.0 }));
}

/// The key code the runner indexes its table with. `FUN_00403498` is the x87
/// `fistp` (ties to even), and the handler's range test is `-1 < code < 256`;
/// out of range is a miss, not vk_nokey.
pub(crate) fn round_key(v: f64) -> Option<u32> {
    let r = gm_round(v);
    if (0.0..256.0).contains(&r) {
        Some(r as u32)
    } else {
        None
    }
}

/// The GML mouse button code rounded by `FUN_00403498`. The three tables
/// branch on -1 (any) and 0 (none), and only 1..3 name a button; every other
/// rounded value answers 0 (`table_00564f04` and its pressed/released twins).
pub(crate) fn round_mouse_button(v: f64) -> Option<i32> {
    let r = gm_round(v);
    if (-1.0..=3.0).contains(&r) {
        Some(r as i32)
    } else {
        None
    }
}

/// The runner's text conversion (`FUN_0049a704`): an unescaped `#` is a
/// line break in message and draw text, while `\#` is a literal `#`.
pub fn runner_text(text: &str) -> String {
    runner_text_owned(text.to_string())
}

/// The same conversion, on a string the caller already owns.
///
/// B6: the text builtins used to make their string (`str_arg` copies it out of
/// the value) and then hand it to `runner_text`, which always allocated a
/// second copy — one allocation per drawn or shown line per frame. Most text
/// has no `#` and no `\`, so the owned form now returns it untouched and only
/// builds a new string when the conversion actually changes something.
pub fn runner_text_owned(text: String) -> String {
    if !text.as_bytes().contains(&b'#') && !text.as_bytes().contains(&b'\\') {
        return text;
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' && chars.peek() == Some(&'#') {
            chars.next();
            out.push('#');
        } else if ch == '#' {
            out.push('\n');
        } else {
            out.push(ch);
        }
    }
    out
}

pub(crate) fn str_arg(args: &[Value], i: usize) -> String {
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
pub(crate) fn string_default(args: &[Value], i: usize) -> String {
    match args.get(i) {
        Some(Value::Str(text)) => text.to_string(),
        Some(Value::Real(_)) | None => String::new(),
    }
}

pub(crate) fn num_arg(args: &[Value], i: usize) -> f64 {
    args.get(i).and_then(num).unwrap_or(0.0)
}

/// The DnD condition codes: 0 equal, 1 left < right, 2 right < left.
pub(crate) fn action_compare(lhs: f64, op: i64, rhs: f64) -> bool {
    match op {
        1 => lhs < rhs,
        2 => rhs < lhs,
        _ => lhs == rhs,
    }
}

/// GM's DnD comparison codes: 0 =, 1 <, 2 >, 3 <=, 4 >=, 5 !=.
pub(crate) fn compare(a: f64, op: i64, b: f64) -> bool {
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
pub(crate) const WRONG_MOVE_ARGUMENT: &str = "Wrong argument to action_move().";

/// Which of the nine pad positions carry a `1`, as 1-based positions.
pub(crate) fn pad_marks(pad: &str) -> Vec<usize> {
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
/// The runner validates only the length: any byte other than `1` is unmarked.
pub(crate) fn direction_pad(pad: &str) -> Option<Vec<Option<f64>>> {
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
        if *b == b'1' {
            out[i] = ANGLES[i];
        }
    }
    Some(out)
}

pub(crate) fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Real(n) => Some(*n),
        Value::Str(_) => None,
    }
}

/// A sprite draw with the sprite's origin carried along, so the renderer can
/// place it the way the runner does: the origin lands on (x, y).
pub(crate) fn gmrt_op_sprite(
    sprite: i32,
    subimg: f64,
    x: f64,
    y: f64,
    xs: f64,
    ys: f64,
    colour: u32,
    alpha: f64,
) -> crate::draw::Op {
    if crate::debug::flags().trace_rect {
        eprintln!("sprite {} at {},{} scale {},{}", sprite, x, y, xs, ys);
    }
    crate::draw::Op::Sprite {
        sprite,
        subimg,
        x,
        y,
        xscale: xs,
        yscale: ys,
        rot: 0.0,
        colour,
        alpha,
    }
}

/// `table_00551db4`/`table_00551e48` round the component with the x87 round
/// and, when it is within the runner's inline 80-bit `0.0001` constant at
/// `0x551e3c`/`0x551ed4` of the integer, store that integer as a double. Axis
/// components are therefore exactly `+0.0`, not the ~1e-15 radian-trig
/// residue (a direction `0.0001` off the axis also snaps).
pub(crate) fn snap_lengthdir(v: f64) -> f64 {
    let rounded = gm_round(v);
    if (v - rounded).abs() < 1e-4 {
        rounded as i64 as f64
    } else {
        v
    }
}

/// GM prints an exact integer without a trailing `.0`, and everything else
/// through Delphi's fixed two-decimal format. `table_00551338` decides by
/// comparing the x87-rounded integer against the raw real exactly; a
/// near-integer still takes the two-decimal branch (`100.0000000001` prints
/// `100.00`), which is why there is no epsilon here.
pub(crate) fn format_gm_number(n: f64) -> String {
    let rounded = gm_round(n);
    if n == rounded {
        format!("{}", rounded as i64)
    } else {
        format!("{n:.2}")
    }
}

/// The runner's `round()` and every integer argument coercion go through the
/// x87 `fistp` helper FUN_00403498, whose rounding mode is the default
/// round-to-nearest-even: round(2.5) = 2, round(3.5) = 4.
pub(crate) fn gm_round(v: f64) -> f64 {
    v.round_ties_even()
}

/// A `&'static str` from an owned message, for the error variants that carry
/// one. The messages are rare (I/O failures) and live for the process.
pub(crate) fn leak(message: String) -> &'static str {
    Box::leak(message.into_boxed_str())
}

#[cfg(test)]
mod text_tests {
    use super::runner_text;

    #[test]
    fn hash_is_a_line_break_but_escaped_hash_is_literal() {
        assert_eq!(runner_text("Welcome.#Buy AP?"), "Welcome.\nBuy AP?");
        assert_eq!(runner_text("a\\#b#c"), "a#b\nc");
        assert_eq!(runner_text("plain"), "plain");
    }
}
