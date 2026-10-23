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
        // Drawing reaches the renderer, which the runtime does not own; these
        // are accepted and do nothing here.
        n if n.starts_with("draw_") || n.starts_with("display_") => Ok(Value::Real(0.0)),
        // Sound and input are platform work; accept and ignore for now.
        n if n.starts_with("sound_") || n.starts_with("keyboard_") || n.starts_with("mouse_") => {
            Ok(Value::Real(0.0))
        }
        _ => Err(Error::Message(Box::leak(
            format!("builtin {name} is not implemented in the runtime yet").into_boxed_str(),
        ))),
    }
}

fn num(v: &Value) -> Option<f64> {
    match v {
        Value::Real(n) => Some(*n),
        Value::Str(_) => None,
    }
}
