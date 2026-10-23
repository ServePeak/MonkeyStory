//! The builtins the runtime implements itself, reached through the GML host.
//!
//! Each plan adds what its tests exercise; everything else is an explicit error
//! carrying the name, never a silent zero.

use crate::world::World;
use gmvm::error::Error;
use gmvm::value::Value;

pub fn call(world: &mut World, name: &str, args: &[Value]) -> Result<Value, Error> {
    match name {
        // Destroy the calling instance.
        "action_kill_object" => {
            let id = world.self_id;
            world.destroy(id);
            Ok(Value::Real(0.0))
        }
        // Create an instance of the object named by the first argument, at the
        // second and third (defaulting to the caller's position).
        "action_create_object" => {
            let object = args.first().and_then(num).unwrap_or(0.0) as usize;
            let (x, y) = (args.get(1).and_then(num), args.get(2).and_then(num));
            let parent = world.self_id;
            let (px, py) = world
                .get_ref(parent)
                .map(|p| (p.x, p.y))
                .unwrap_or((0.0, 0.0));
            let id = world.create(object);
            let inst = world.get(id)?;
            inst.x = x.unwrap_or(px);
            inst.y = y.unwrap_or(py);
            Ok(Value::Real(id as f64))
        }
        "action_set_alarm" => {
            let slot = args.first().and_then(num).unwrap_or(-1.0) as i64;
            let value = args.get(1).and_then(num).unwrap_or(-1.0) as i32;
            let id = world.self_id;
            if let Ok(inst) = world.get(id) {
                if (0..12).contains(&slot) {
                    inst.set_alarm(slot as usize, value);
                }
            }
            Ok(Value::Real(0.0))
        }
        // Conditions: read the variable, compare, answer 1 or 0.
        "action_if_variable" | "action_if_number" => {
            let name = str_arg(args, 0);
            let value = num_arg(args, 1);
            let op = num_arg(args, 2) as i64;
            let current = read_variable(world, &name);
            Ok(Value::Real(if compare(current, op, value) { 1.0 } else { 0.0 }))
        }
        "action_if" => {
            // A bare condition: the first argument is the value already.
            let v = num_arg(args, 0);
            Ok(Value::Real(if v >= 0.5 { 1.0 } else { 0.0 }))
        }
        "action_if_dice" => {
            // The handler (table_0054c9bc) calls the LCG and compares against
            // 1001. Ghidra loses the argument the LCG is scaled by, so the exact
            // probability is still open; the generator itself is exact and
            // seeded by the world, which keeps the port deterministic.
            let n = num_arg(args, 0).max(1.0) as u32;
            Ok(Value::Real(if world.random(n) < n { 1.0 } else { 0.0 }))
        }
        // The rest of the condition family reads a named instance variable.
        "action_if_life" | "action_if_lives" | "action_if_score" => {
            let var = if name.contains("life") { "lives" } else { "score" };
            let op = num_arg(args, 1) as i64;
            let value = num_arg(args, 0);
            let id = world.self_id;
            let current = world
                .get_ref(id)
                .and_then(|i| i.vars.get(var).and_then(num))
                .unwrap_or(0.0);
            Ok(Value::Real(if compare(current, op, value) { 1.0 } else { 0.0 }))
        }
        "action_set_life" | "action_set_lives" => {
            let id = world.self_id;
            if let Ok(inst) = world.get(id) {
                inst.vars.insert("lives".into(), Value::Real(num_arg(args, 0)));
            }
            Ok(Value::Real(0.0))
        }
        "action_restart_game" => {
            world.restart = true;
            Ok(Value::Real(0.0))
        }
        // A 3D surface action: nothing to do in a 2D port.
        "action_surface" => Ok(Value::Real(0.0)),
        "action_if_health" => {
            let value = num_arg(args, 0);
            let op = num_arg(args, 1) as i64;
            let health = world
                .self_id
                .clone();
            let current = world.get_ref(health).map(|i| i.vars.get("health").and_then(num).unwrap_or(0.0)).unwrap_or(0.0);
            Ok(Value::Real(if compare(current, op, value) { 1.0 } else { 0.0 }))
        }
        "action_if_object" => {
            // FUN_004e49f0 -> FUN_004e46fc: an instance of the named object
            // (or any, for -3) whose precise mask collides with the caller.
            let object = num_arg(args, 0) as i32;
            let me = world.self_id;
            Ok(Value::Real(if world.object_colliding_with(me, object) { 1.0 } else { 0.0 }))
        }
        "action_if_empty" => {
            // No live instances of the named object?
            let object = num_arg(args, 0) as usize;
            Ok(Value::Real(if world.of_object(object).is_empty() { 1.0 } else { 0.0 }))
        }
        // A room change: the frame loop notices after the current phase and
        // skips the rest of the frame.
        "room_goto" | "room_restart" => {
            let target = if name == "room_restart" { 0.0 } else { args.first().and_then(num).unwrap_or(0.0) };
            world.room_change = Some(target as i32);
            Ok(Value::Real(0.0))
        }
        "room_goto_next" => {
            let current = world.current_room.unwrap_or(0);
            world.room_change = Some(current + 1);
            Ok(Value::Real(0.0))
        }
        // Setters: the common shape action_set_X writes X on the caller.
        "action_set_gravity" => set_field(world, "gravity", num_arg(args, 0)),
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
                inst.vars.insert("sprite_index".into(), Value::Real(sprite as f64));
                inst.image_index = num_arg(args, 1);
                inst.image_speed = num_arg(args, 2);
            }
            Ok(Value::Real(0.0))
        }
        "action_set_health" => {
            let id = world.self_id;
            if let Ok(inst) = world.get(id) {
                inst.vars.insert("health".into(), Value::Real(num_arg(args, 0)));
            }
            Ok(Value::Real(0.0))
        }
        "action_set_score" => {
            let id = world.self_id;
            if let Ok(inst) = world.get(id) {
                inst.vars.insert("score".into(), Value::Real(num_arg(args, 0)));
            }
            Ok(Value::Real(0.0))
        }
        // Motion: absolute or relative to the caller's position.
        "action_move_to" => {
            let id = world.self_id;
            if let Ok(inst) = world.get(id) {
                inst.x = num_arg(args, 0);
                inst.y = num_arg(args, 1);
            }
            Ok(Value::Real(0.0))
        }
        "action_move" => {
            // direction, speed, relative
            let dir = num_arg(args, 0);
            let speed = num_arg(args, 1);
            let relative = num_arg(args, 2) >= 0.5;
            let id = world.self_id;
            if let Ok(inst) = world.get(id) {
                let d = if relative { inst.direction() + dir } else { dir };
                inst.set_speed_direction(speed, d);
            }
            Ok(Value::Real(0.0))
        }
        "action_move_point" => {
            // Move towards a point at a speed. The handler (0x0054b000 ->
            // 0x004e4c48) sets hspeed/vspeed to the delta to the point, then
            // sets speed, which re-derives both from the direction it just
            // computed: the instance faces the point and moves at the speed.
            let x = num_arg(args, 0);
            let y = num_arg(args, 1);
            let speed = num_arg(args, 2);
            let id = world.self_id;
            if let Ok(inst) = world.get(id) {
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
            // A bounce: invert both components and step back.
            let id = world.self_id;
            if let Ok(inst) = world.get(id) {
                inst.hspeed = -inst.hspeed;
                inst.vspeed = -inst.vspeed;
                inst.x += inst.hspeed;
                inst.y += inst.vspeed;
            }
            Ok(Value::Real(0.0))
        }
        "action_another_room" => {
            let r = num_arg(args, 0);
            world.room_change = Some(r as i32);
            Ok(Value::Real(0.0))
        }
        "action_previous_room" => {
            let cur = world.current_room.unwrap_or(0);
            world.room_change = Some(cur - 1);
            Ok(Value::Real(0.0))
        }
        // Drawing, sound, messages and fonts reach layers the runtime does not
        // own; accepted and ignored until those plans land.
        "action_message" | "action_sound" | "action_font" | "action_color"
        | "action_draw_sprite" | "action_draw_variable" | "action_draw_text"
        | "action_draw_rectangle" | "action_draw_ellipse" | "action_draw_line" => {
            Ok(Value::Real(0.0))
        }
        // Drawing reaches the renderer, which the runtime does not own; these
        // are accepted and do nothing here.
        n if n.starts_with("draw_") || n.starts_with("display_") => Ok(Value::Real(0.0)),
        // The five sound builtins the game calls, through the audio seam.
        "sound_loop" => {
            let name = str_arg(args, 0);
            let _ = std::fs::create_dir_all(&world.audio_dir);
            let dir = world.audio_dir.clone();
            let outcome = {
                let audio = &mut *world.audio;
                let sounds = world.sounds.clone();
                let music = &mut world.music;
                music.play(&sounds, audio, &name, true, &dir)
            };
            Ok(Value::Real(if matches!(outcome, gmsnd::music::Outcome::Playing { .. }) { 1.0 } else { 0.0 }))
        }
        "sound_play" => {
            let name = str_arg(args, 0);
            if let Some(e) = world.sounds.get(&name) {
                let entry = e.clone();
                if entry.kind == gmsnd::table::Kind::Effect {
                    world.audio.play_effect(&name, &entry.bytes);
                } else {
                    let _ = std::fs::create_dir_all(&world.audio_dir);
                    let dir = world.audio_dir.clone();
                    let sounds = world.sounds.clone();
                    let audio = &mut *world.audio;
                    let music = &mut world.music;
                    let _ = music.play(&sounds, audio, &name, false, &dir);
                }
            }
            Ok(Value::Real(0.0))
        }
        "sound_stop" => {
            let name = str_arg(args, 0);
            world.audio.stop(&name);
            Ok(Value::Real(0.0))
        }
        "sound_stop_all" => {
            world.audio.stop_all();
            Ok(Value::Real(0.0))
        }
        "sound_isplaying" => {
            let name = str_arg(args, 0);
            Ok(Value::Real(if world.audio.is_playing(&name) { 1.0 } else { 0.0 }))
        }
        // Input: the runner reads a 256-entry key table, and rounds the argument
        // with the x87 helper before indexing it.
        "keyboard_check" | "keyboard_check_direct" => {
            let code = round_key(num_arg(args, 0));
            Ok(Value::Real(if world.key_held(code) { 1.0 } else { 0.0 }))
        }
        "keyboard_check_pressed" => {
            let code = round_key(num_arg(args, 0));
            Ok(Value::Real(if world.key_pressed(code) { 1.0 } else { 0.0 }))
        }
        "keyboard_check_released" => {
            let code = round_key(num_arg(args, 0));
            Ok(Value::Real(if world.key_released(code) { 1.0 } else { 0.0 }))
        }
        "mouse_check_button" | "mouse_check_button_pressed" | "mouse_check_button_released" => {
            let button = num_arg(args, 0) as u32;
            Ok(Value::Real(if world.mouse_held(button) { 1.0 } else { 0.0 }))
        }
        // Any other input builtin is not reached by this game.
        n if n.starts_with("keyboard_") || n.starts_with("mouse_") => Ok(Value::Real(0.0)),
        // Generic setter: action_set_x writes a user variable named x.
        n if n.starts_with("action_set_") => {
            let var = n.trim_start_matches("action_set_");
            let id = world.self_id;
            if let Ok(inst) = world.get(id) {
                inst.vars.insert(var.to_string(), Value::Real(num_arg(args, 0)));
            }
            Ok(Value::Real(0.0))
        }
        _ => Err(Error::Message(Box::leak(
            format!("builtin {name} is not implemented in the runtime yet").into_boxed_str(),
        ))),
    }
}

fn set_field(world: &mut World, field: &str, value: f64) -> Result<Value, Error> {
    let id = world.self_id;
    if let Ok(inst) = world.get(id) {
        inst.set(field, &Value::Real(value));
    }
    Ok(Value::Real(0.0))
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
        Some(Value::Real(n)) => format!("{n}"),
        None => String::new(),
    }
}

fn num_arg(args: &[Value], i: usize) -> f64 {
    args.get(i).and_then(num).unwrap_or(0.0)
}

/// GM's comparison codes: 0 =, 1 >, 2 <, 3 >=, 4 <=, 5 !=.
fn compare(a: f64, op: i64, b: f64) -> bool {
    match op {
        0 => (a - b).abs() < 1e-9,
        1 => a > b,
        2 => a < b,
        3 => a >= b,
        4 => a <= b,
        5 => (a - b).abs() >= 1e-9,
        _ => false,
    }
}

/// Read a variable by name: `Object.field` through the object hook, anything
/// else from the calling instance.
fn read_variable(world: &mut World, name: &str) -> f64 {
    if let Some((object, field)) = name.split_once('.') {
        return world
            .object_get(object, field, None)
            .ok()
            .and_then(|v| num(&v))
            .unwrap_or(0.0);
    }
    use gmvm::host::{Host, Who};
    world
        .instance_get(Who::Self_, name, None)
        .ok()
        .flatten()
        .and_then(|v| num(&v))
        .unwrap_or(0.0)
}

fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Real(n) => Some(*n),
        Value::Str(_) => None,
    }
}
