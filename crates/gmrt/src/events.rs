//! Event and action dispatch.
//!
//! The runner's `b20b0(inst, inst, def, event)` looks up the instance's action
//! list for that `(def, event)` pair and runs it. `def == 4` (the collision
//! event) also walks the object's parent chain. Action kinds: 1 starts a block
//! (the actions after it run as a group), 2 ends one, 5 repeats its body the
//! count its expression gives; everything else is a standard action, dispatched
//! by name through the GML host with `call_type = 6`.

use crate::world::{ObjectDef, World};
use gmdata::object::Action;
use gmvm::error::Error;
use gmvm::host::Host;
use gmvm::value::Value;

/// The action lists to run for `(group, kind)`, including inherited ones when
/// `group == 4` (the collision event is the only one the runner inherits).
pub fn action_lists(world: &World, object: usize, group: u32, kind: u32) -> Vec<Vec<Action>> {
    let mut out = Vec::new();
    let mut current = Some(object);
    let mut guard = 0;
    while let Some(o) = current {
        if guard > 64 {
            break;
        }
        guard += 1;
        let Some(def) = world.objects.get(o) else { break };
        for list in def.actions_for(group, kind) {
            out.push(list.to_vec());
        }
        current = if group == 4 && def.parent >= 0 {
            Some(def.parent as usize)
        } else {
            None
        };
    }
    out
}

/// Run every action list for `(group, kind)` against one instance.
pub fn dispatch(world: &mut World, id: i32, group: u32, kind: u32) -> Result<(), Error> {
    let object = match world.get_ref(id) {
        Some(i) => i.object,
        None => return Err(Error::Message("dispatch to a dead instance")),
    };
    let saved = world.self_id;
    world.self_id = id;
    let lists = action_lists(world, object, group, kind);
    let result = (|| {
        for list in lists {
            run_actions(world, &list)?;
        }
        Ok(())
    })();
    world.self_id = saved;
    result
}

/// The action-list interpreter. Blocks are flat in the file, so a kind-1 action
/// opens a group that ends at the first kind-2 action.
pub fn run_actions(world: &mut World, actions: &[Action]) -> Result<(), Error> {
    let mut i = 0;
    while i < actions.len() {
        let a = &actions[i];
        // GM's action kinds: 0 normal, 1 begin block, 2 end block, 3 else,
        // 4 exit, 5 repeat, 6 variable, 7 conditional. `f04` is a constant
        // "enabled" flag in this data and `f08` is the builtin id.
        match a.f0c {
            1 => {
                // Block start: run the members until the block's end marker.
                let mut j = i + 1;
                while j < actions.len() && actions[j].f0c != 2 {
                    call_action(world, &actions[j])?;
                    j += 1;
                }
                i = j;
            }
            2 => {
                // A stray end marker does nothing on its own.
            }
            5 => {
                // Repeat: the count is the action's first integer parameter.
                let count = a.int_params.first().copied().unwrap_or(0) as i64;
                let end = (i + 1..actions.len())
                    .find(|j| actions[*j].f0c == 2)
                    .unwrap_or(actions.len());
                for _ in 0..count {
                    for action in &actions[i + 1..end] {
                        call_action(world, action)?;
                    }
                }
                i = end;
            }
            _ => call_action(world, a)?,
        }
        i += 1;
    }
    Ok(())
}

fn call_action(world: &mut World, a: &Action) -> Result<(), Error> {
    if a.name.is_empty() {
        // An action with no function is a parameter-only placeholder.
        return Ok(());
    }
    let mut args: Vec<Value> = a.int_params.iter().map(|n| Value::Real(*n as f64)).collect();
    args.extend(a.str_params.iter().map(|s| Value::Str(s.as_str().into())));
    world.call(&a.name, &args).map(|_| ())
}

/// A definition's event groups, for diagnostics.
pub fn groups(def: &ObjectDef) -> Vec<u32> {
    let mut g: Vec<u32> = def.events.iter().map(|e| e.group).collect();
    g.sort_unstable();
    g.dedup();
    g
}
