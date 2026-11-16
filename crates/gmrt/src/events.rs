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
    let saved_event = world.current_event;
    world.current_event = (group, kind as i32);
    let saved = world.self_id;
    world.self_id = id;
    let lists = action_lists(world, object, group, kind);
    let trace = std::env::var_os("MONKEYSTORY_TRACE").is_some();
    let result = (|| {
        for list in lists {
            run_actions(world, &list)?;
        }
        Ok(())
    })();
    if let Err(e) = &result {
        let def = world.objects.get(object).map(|d| d.name.clone()).unwrap_or_default();
        eprintln!("event {group}/{kind} on {def} ({id}): {e}");
    } else if trace {
        let def = world.objects.get(object).map(|d| d.name.clone()).unwrap_or_default();
        eprintln!("event {group}/{kind} on {def} ({id})");
    }
    world.self_id = saved;
    world.current_event = saved_event;
    result
}

/// The action-list interpreter.
///
/// GM's blocks are flat on disk: a condition action is followed by a begin/end
/// pair, and an optional kind-3 else with its own pair. Condition actions are
/// recognised by name (`action_if_*`), not by kind, because the data gives most
/// of them kind 0.
pub fn run_actions(world: &mut World, actions: &[Action]) -> Result<(), Error> {
    let mut i = 0;
    // The truth of the most recent question this loop has seen, used to
    // gate an else's block. A question is any action whose name starts
    // with `action_if`.
    let mut truth_of_last_question = false;
    while i < actions.len() {
        // An action that destroyed its own instance ends the list: the runner
        // stops running an event whose owner is gone instead of reading it.
        if world.self_id != 0 && world.get_ref(world.self_id).is_none() {
            return Ok(());
        }
        let a = &actions[i];
        if is_condition(&a.name) {
            // A question runs in the applies-to's scope, like any action
            // (the runner's FUN_004b1910 targets it the same way): the
            // MPUp's allocate-check reads the MONKEY's AP, not its own.
            // The record's invert flag then flips the question ("if the
            // number is NOT larger than..." and so on).
            let saved_self = world.self_id;
            let targets: Vec<i32> = match a.field72 {
                u32::MAX | 4294967294 => vec![world.self_id],
                object => world
                    .live()
                    .filter(|i| i.object == object as usize)
                    .map(|i| i.id)
                    .collect(),
            };
            let mut truth = false;
            for target in targets {
                world.self_id = target;
                truth = condition_holds(world, a)?;
                world.self_id = saved_self;
            }
            world.self_id = saved_self;
            truth_of_last_question = truth != a.invert;
        }
        match a.f0c {
            1 => {
                let end = matching_end(actions, i);
                run_actions(world, &actions[i + 1..end])?;
                i = end + 1;
                continue;
            }
            2 => {
                // A stray end marker does nothing on its own.
            }
            3 => {
                // An else pairs with the nearest preceding question: its
                // block runs only when that question was false. A stray
                // else with no question before it does nothing, which is
                // the runner's own behavior for an unmatched else.
                let (body, after) = following_block(actions, i + 1);
                if !body.is_empty() && !truth_of_last_question {
                    run_actions(world, &actions[body])?;
                }
                i = after;
                continue;
            }
            6 => {
                // A "Set Variable" action (kind 6): the first text parameter is
                // the target, the second the value, both GML. The record's
                // relative flag is the action's "relative" checkbox, which adds
                // to the variable instead of assigning: `health += 50` and
                // `Monkey.redpot += -1` in the potion keys are relative records,
                // while `Monkey.basemaxhp = 100` is not. 553 of the records are
                // relative and 2,641 absolute, so the flag is load-bearing.
                // The record's applies-to qualifier binds self the same way it
                // does for any action (FUN_004b1910 reads CAction+0x48 before
                // dispatching): REPRESSION1ST's create writes `MP = 30` with
                // applies-to Monkey, and run in its own scope it would initialize
                // the wrong instance — the stat chain the bars read.
                if let (Some(target), Some(value)) = (a.str_params.first(), a.str_params.get(1)) {
                    let target = target.trim();
                    if !target.is_empty() {
                        let source = if a.relative {
                            format!("{target} = {target} + ({value})")
                        } else {
                            format!("{target} = {value}")
                        };
                        run_gml_for_targets(world, a, &source)?;
                    }
                }
                i += 1;
                continue;
            }
            7 => {
                // A code action: the record's first text parameter is GML that
                // the runner compiled at load and runs here, with `self` bound
                // to the applies-to target like any action.
                if let Some(code) = a.str_params.first() {
                    if !code.trim().is_empty() {
                        run_gml_for_targets(world, a, code)?;
                    }
                }
                i += 1;
                continue;
            }
            5 => {
                // Conditional repeat: the count is the action's own value and
                // the body follows the same body rule as a condition.
                let count = a.str_params.first().map(|s| s.trim().parse::<i64>().unwrap_or(0)).unwrap_or(0);
                let (body, after) = following_block(actions, i + 1);
                for _ in 0..count.max(0) {
                    if !body.is_empty() {
                        run_actions(world, &actions[body.clone()])?;
                    }
                }
                i = after;
                continue;
            }
            _ => {}
        }
        if is_condition(&a.name) {
            // The truth was computed when the else-tracker saw this
            // question; reusing it keeps evaluation single-shot.
            let truth = truth_of_last_question;
            let (body, after) = following_block(actions, i + 1);
            if truth && !body.is_empty() {
                run_actions(world, &actions[body])?;
            }
            let mut j = after;
            if j < actions.len() && actions[j].f0c == 3 {
                let (elsebody, after2) = following_block(actions, j + 1);
                if !truth && !elsebody.is_empty() {
                    run_actions(world, &actions[elsebody])?;
                }
                j = after2;
            }
            i = j;
            continue;
        }
        if std::env::var_os("MONKEYSTORY_TRACE").is_some() {
            eprintln!("  action {:?} {:?}", a.name, &a.str_params[..a.str_params.len().min(3)]);
        }
        run_for_targets(world, a)?;
        i += 1;
    }
    Ok(())
}

/// A condition action: the runtime evaluates it and its result gates the block
/// that follows.
fn is_condition(name: &str) -> bool {
    name.starts_with("action_if")
}

fn matching_end(actions: &[Action], from: usize) -> usize {
    let mut depth = 0i32;
    for (i, a) in actions.iter().enumerate().skip(from) {
        match a.f0c {
            1 => depth += 1,
            2 => {
                depth -= 1;
                if depth <= 0 {
                    return i;
                }
            }
            _ => {}
        }
    }
    actions.len()
}

/// The body a condition or else applies to, and the index just past it.
///
/// A body is the action directly after the condition; if that action is a begin
/// (f0c 1), the body runs to its matching end. A condition whose body is a
/// single action has no begin/end, and treating the *next* begin as its body
/// silently attaches the following condition's block to it.
fn following_block(actions: &[Action], from: usize) -> (std::ops::Range<usize>, usize) {
    if from >= actions.len() {
        return (from..from, from);
    }
    if actions[from].f0c == 1 {
        let end = matching_end(actions, from);
        (from + 1..end, (end + 1).min(actions.len()))
    } else {
        (from..from + 1, from + 1)
    }
}

/// One parameter of an action, evaluated the way the runner evaluates it.
///
/// The record stores every parameter as text. The loader keeps a constant as a
/// literal and compiles anything else to a `CCode` that is evaluated in the
/// instance's scope when the action runs (CAction's `arg_refs` is -1 for a
/// literal). `Monkey.x+25`, `mouse_x` and `129` all take this path.
fn eval_param(world: &mut World, text: &str, kind: u32) -> Value {
    let t = text.trim();
    if t.is_empty() {
        return Value::Real(0.0);
    }
    // The editor records a type with every parameter, and only type 0 is code.
    // The rest are values, and a value that happens to look like an expression
    // has to stay the value: a caption of `Monkey` is the word, not the object's
    // index, and a message is the message.
    match kind {
        1 | 2 => return Value::Str(t.into()),
        3 | 4 | 5 | 6 | 10 | 11 | 12 | 13 => {
            if let Ok(n) = t.parse::<f64>() {
                return Value::Real(n);
            }
        }
        _ => {}
    }
    if let Ok(n) = t.parse::<f64>() {
        return Value::Real(n);
    }
    if t.len() >= 2 && t.starts_with('"') && t.ends_with('"') {
        return Value::Str(t[1..t.len() - 1].into());
    }
    match world.eval_expression(t) {
        Ok(v) => v,
        // A parameter can also be a resource reference written by the editor:
        // `mp recov.x`, the position of an instance of an object whose name has
        // a space in it. It is not an expression, and the runner resolves it by
        // name.
        Err(_) => match world.resource_reference(t) {
            Some(v) => v,
            // Otherwise it is text the action wants verbatim (a variable name,
            // a message).
            None => Value::Str(t.into()),
        },
    }
}

/// The arguments an action's handler receives, in record order.
fn action_args(world: &mut World, a: &Action) -> Vec<Value> {
    if a.str_params.is_empty() {
        a.int_params.iter().map(|n| Value::Real(*n as f64)).collect()
    } else {
        a.str_params
            .iter()
            .enumerate()
            .map(|(i, t)| eval_param(world, t, a.int_params.get(i).copied().unwrap_or(0)))
            .collect()
    }
}

/// Evaluate a condition action: ask the runtime, then treat 1 as true.
fn condition_holds(world: &mut World, a: &Action) -> Result<bool, Error> {
    let args = action_args(world, a);
    let saved = world.action_relative;
    let saved_box = world.action_checkbox;
    world.action_relative = a.relative;
    world.action_checkbox = a.bool16;
    let v = world.call(&a.name, &args);
    world.action_relative = saved;
    world.action_checkbox = saved_box;
    let v = v?;
    if std::env::var_os("MONKEYSTORY_TRACE").is_some() {
        eprintln!("  cond {:?} {:?} -> {:?}", a.name, args, v);
    }
    match v {
        // GameMaker tests a condition as non-zero, not as "at least a half".
        // The game leans on this: `action_if(hspeed)` on a monster that walks
        // left has hspeed = -3, and the runner takes the true branch.
        Value::Real(n) => Ok(n != 0.0),
        Value::Str(_) => Ok(false),
    }
}

fn call_action(world: &mut World, a: &Action) -> Result<(), Error> {
    if a.name.is_empty() {
        // An action with no function is a parameter-only placeholder.
        return Ok(());
    }
    let args = action_args(world, a);
    let saved = world.action_relative;
    let saved_box = world.action_checkbox;
    world.action_relative = a.relative;
    world.action_checkbox = a.bool16;
    let result = world.call(&a.name, &args);
    world.action_relative = saved;
    world.action_checkbox = saved_box;
    result.map(|_| ())
}

/// GM's "applies to" (`CAction+0x48`, read by `FUN_004b1910`): the action
/// runs with `self` bound to the target — `-1`/`u32::MAX` the instance whose
/// event it is, `-2` the collision's `other` (the same instance here, since
/// the runner has no collision context at that point), or an object id whose
/// every live instance runs the action. The runner ignored this field, which
/// is what broke the title menu: the game's buttons retarget the mouse
/// cursor's sprite through it (`applies_to: 125`), and applied to themselves
/// they shrank their own hit box to the cursor's 32×32 hand, so clicks at
/// the visible button missed.
fn run_for_targets(world: &mut World, a: &Action) -> Result<(), Error> {
    match a.field72 {
        u32::MAX | 4294967294 => call_action(world, a),
        object => {
            let targets: Vec<i32> = world
                .live()
                .filter(|i| i.object == object as usize)
                .map(|i| i.id)
                .collect();
            let saved = world.self_id;
            for id in targets {
                world.self_id = id;
                let r = call_action(world, a);
                world.self_id = saved;
                r?;
            }
            Ok(())
        }
    }
}

/// Run a piece of GML in the action's applies-to scope: the same target rule
/// as `run_for_targets` (FUN_004b1910 binds self from CAction+0x48), for the
/// "Set Variable" and code actions whose body is GML rather than a builtin.
fn run_gml_for_targets(world

: &mut World
, a: &Action, source: &str
) -> Result<(), Error> {
    if std::env::var_os("MONKEY_MP_WATCH").is_some() && source.contains("MP") {
        eprintln!("[GML] action {:?} source: {}", a.name, source);
    }
    if std::env::var_os("MONKEY_JP_WATCH").is_some() && source.contains("jpcontrol") {
        let sid = world.self_id;
        let onrope = world.eval_expression("Monkey.onrope").ok();
        let jp = world.eval_expression("jpcontrol").ok();
        let pressed = world.eval_expression("keyboard_check_pressed(jpcontrol)").ok();
        let lit = world.eval_expression("keyboard_check_pressed(18)").ok();
        let pm = world.eval_expression("place_meeting(x,y+1,Wall)").ok();
        let spdb = world.eval_expression("spdb").ok();
        eprintln!("[JP] self={sid} onrope={onrope:?} jp={jp:?} pressed_gate={pressed:?} literal18={lit:?} place_meeting={pm:?} spdb={spdb:?}");
    }
    let watch = std::env::var_os("MONKEY_JP_WATCH").is_some() && source.contains("jpcontrol");
    let result = match a.field72 {
        u32::MAX | 4294967294 => world.run_instance_code(source).map(|_| ()),
        object => {
            let targets: Vec<i32> = world
                .live()
                .filter(|i| i.object == object as usize)
                .map(|i| i.id)
                .collect();
            let saved = world.self_id;
            for id in targets {
                world.self_id = id;
                let r = world.run_instance_code(source);
                world.self_id = saved;
                r?;
            }
            Ok(())
        }
    };
    if watch {
        let sid = world.self_id;
        let vs = world.get_ref(sid).map(|i| i.vspeed);
        let al = world.get_ref(sid).map(|i| i.alarms[2]);
        eprintln!("[JP/after] self={sid} vspeed={vs:?} alarm2={al:?} result={result:?}");
    }
    result
}

/// A definition's event groups, for diagnostics.
pub fn groups(def: &ObjectDef) -> Vec<u32> {
    let mut g: Vec<u32> = def.events.iter().map(|e| e.group).collect();
    g.sort_unstable();
    g.dedup();
    g
}
