//! Event and action dispatch.
//!
//! The runner's `b20b0(inst, inst, def, event)` looks up the instance's action
//! list for that `(def, event)` pair and runs it. The lookup walks the object's
//! parent chain for every event family (`FUN_004b1e34`), returning the first
//! match; a collision event also searches the other object's ancestors. Action
//! kinds: 1 starts a block
//! (the actions after it run as a group), 2 ends one, 5 repeats its body the
//! count its expression gives; everything else is a standard action, dispatched
//! by name through the GML host with `call_type = 6`.

use crate::world::{ObjectDef, World};
use gmdata::object::Action;
use gmvm::error::Error;
use gmvm::host::Host;
use gmvm::value::Value;

/// The action lists to run for `(group, kind)`.
///
/// The runner's event lookup (`FUN_004b1e34`) walks the object's parent chain
/// (`CObject+0x14`) and returns the FIRST event it finds. A child therefore
/// inherits every event family from its parent — Create, Step, Draw, Alarm,
/// collision — but a child event of the same `(group, kind)` overrides the
/// parent's instead of running on top of it. The old port only walked the chain
/// for collisions, so every enemy child of `basemonster` (object 922) silently
/// lost the parent's Step, Draw and Outside Room events; item children lost the
/// parent's collision with the solid-jump objects.
pub fn action_lists(world: &World, object: usize, group: u32, kind: u32) -> Vec<Vec<Action>> {
    let mut current = Some(object);
    let mut guard = 0;
    while let Some(o) = current {
        if guard > 64 {
            break;
        }
        guard += 1;
        let Some(def) = world.objects.get(o) else {
            break;
        };
        let lists = def.actions_for(group, kind);
        if !lists.is_empty() {
            return lists.into_iter().map(|l| l.to_vec()).collect();
        }
        current = if def.parent >= 0 {
            Some(def.parent as usize)
        } else {
            None
        };
    }
    Vec::new()
}

/// Whether an object (or its ancestors) carries an event for `(group, kind)`.
/// This is `!action_lists(...).is_empty()` without cloning every `Action` and
/// its strings — the draw and close-button checks only need the answer, and
/// run for every visible instance every frame.
pub fn has_actions(world: &World, object: usize, group: u32, kind: u32) -> bool {
    let mut current = Some(object);
    let mut guard = 0;
    while let Some(o) = current {
        if guard > 64 {
            break;
        }
        guard += 1;
        let Some(def) = world.objects.get(o) else {
            break;
        };
        if def
            .events
            .iter()
            .any(|e| e.group == group && e.kind as u32 == kind)
        {
            return true;
        }
        current = if def.parent >= 0 {
            Some(def.parent as usize)
        } else {
            None
        };
    }
    false
}

/// Run every action list for `(group, kind)` against one instance.
pub fn dispatch(world: &mut World, id: i32, group: u32, kind: u32) -> Result<(), Error> {
    dispatch_inner(world, id, group, kind, false)
}

/// Run a collision event even when the instance was destroyed earlier in
/// the same collision phase. `FUN_00539bb4` tests the pair once and then
/// calls `FUN_004b20b0` in both directions unconditionally; it never
/// re-checks the destroyed flag between the two events of one pair, so the
/// second direction still runs if the first event destroyed its instance.
/// This does NOT carry to later pairs: `FUN_004ad1a0` re-tests both alive
/// flags per pair, and the phase skips pairs involving a dead instance.
pub(crate) fn dispatch_dead(
    world: &mut World,
    id: i32,
    group: u32,
    kind: u32,
) -> Result<(), Error> {
    dispatch_inner(world, id, group, kind, true)
}

fn dispatch_inner(
    world: &mut World,
    id: i32,
    group: u32,
    kind: u32,
    allow_dead: bool,
) -> Result<(), Error> {
    // An instance can die while an earlier action of the same event is still
    // running (Kaioken's buff is destroyed by the player's own death, and the
    // death event also ends the room). The runner simply skips an event aimed
    // at a dead instance; it is not an error.
    let object = match world.get_ref(id) {
        Some(i) => i.object,
        None if allow_dead => match world.instances.iter().find(|i| i.id == id) {
            Some(i) => i.object,
            None => return Ok(()),
        },
        None => return Ok(()),
    };
    let saved_event = world.current_event;
    world.current_event = (group, kind as i32);
    let saved = world.self_id;
    world.self_id = id;
    world.event_depth += 1;
    // Shared, resolved once per `(object, group, kind)`: the deep clone of the
    // action tree used to happen for every instance every event.
    let mut lists = world.action_lists(object, group, kind);
    // A collision event can also name a PARENT of the other instance
    // (`FUN_004b1e34`'s second loop): when the self chain has no event for the
    // other's exact object, walk the other object's ancestors and look for an
    // event naming each one. Item children inherit Baseitem's collision with the
    // solid-jump objects through this path.
    if lists.is_empty() && group == 4 {
        let mut other = world
            .get_ref(world.other_id)
            .and_then(|i| world.objects.get(i.object))
            .and_then(|d| (d.parent >= 0).then_some(d.parent as usize));
        let mut guard = 0;
        while let Some(ancestor) = other {
            if guard > 64 {
                break;
            }
            guard += 1;
            lists = world.action_lists(object, group, ancestor as u32);
            if !lists.is_empty() {
                break;
            }
            other = world
                .objects
                .get(ancestor)
                .and_then(|d| (d.parent >= 0).then_some(d.parent as usize));
        }
    }
    let trace = crate::debug::flags().trace;
    if trace {
        let def = world
            .objects
            .get(object)
            .map(|d| d.name.clone())
            .unwrap_or_default();
        eprintln!("event {group}/{kind} on {def} ({id})");
    }
    let result = (|| {
        for (li, (list, jumps)) in lists.iter().enumerate() {
            // A dialog suspended from a code action in this list resumes
            // into the rest of it (see PendingDialog::list_continuation).
            world.dialog_action_list = Some((object, li));
            let r = run_actions_from(world, list.as_slice(), jumps, 0);
            world.dialog_action_list = None;
            if r == Err(Error::DialogPending) {
                if world.pending_dialog.is_none() {
                    world.pending_dialog = Some(crate::message::PendingDialog {
                        self_id: id,
                        other_id: world.other_id,
                        event: (group, kind as i32),
                        program: None,
                        index: 0,
                        object,
                        list: li,
                        action: world.dialog_action_cursor,
                        is_action_list: true,
                        list_continuation: None,
                    });
                }
                return Err(Error::DialogPending);
            }
            r?;
        }
        Ok(())
    })();
    if let Err(e) = &result {
        if *e != Error::DialogPending {
            let def = world
                .objects
                .get(object)
                .map(|d| d.name.clone())
                .unwrap_or_default();
            eprintln!("event {group}/{kind} on {def} ({id}): {e}");
        }
    }
    world.self_id = saved;
    world.current_event = saved_event;
    world.event_depth -= 1;
    result
}

/// Resume a suspended DnD action list at `action` in list `list` of the
/// event `(group, kind)` for `object`, then continue with the remaining
/// lists. The stashed `dialog_answer` is consumed by the re-run action.
pub fn resume_actions(
    world: &mut World,
    object: usize,
    event: (u32, i32),
    list: usize,
    action: usize,
) -> Result<(), Error> {
    let (group, kind) = (event.0, event.1.max(0) as u32);
    let lists = world.action_lists(object, group, kind);
    for (li, (l, jumps)) in lists.iter().enumerate().skip(list) {
        let from = if li == list { action } else { 0 };
        // The suspension this resume may hit was caused by a dialog inside a
        // code action: remember which list the GML belongs to so its tail
        // (running the rest of the list) is not lost.
        world.dialog_action_list = Some((object, li));
        let r = run_actions_from(world, l.as_slice(), jumps, from);
        world.dialog_action_list = None;
        if r == Err(Error::DialogPending) {
            if world.pending_dialog.is_none() {
                world.pending_dialog = Some(crate::message::PendingDialog {
                    self_id: world.self_id,
                    other_id: world.other_id,
                    event,
                    program: None,
                    index: 0,
                    object,
                    list: li,
                    action: world.dialog_action_cursor,
                    is_action_list: true,
                    list_continuation: None,
                });
            }
            return Err(Error::DialogPending);
        }
        r?;
    }
    Ok(())
}

/// The action-list interpreter.
///
/// GM's blocks are flat on disk: a condition action is followed by a begin/end
/// pair, and an optional kind-3 else with its own pair. A condition is the
/// action whose `bool20` flag is set (`FUN_004b1d8c` reads CAction+0x11), not
/// necessarily one whose name starts with `action_if`: the question actions
/// use the same executor.

fn run_actions_from(
    world: &mut World,
    actions: &[Action],
    jumps: &[u32],
    from: usize,
) -> Result<(), Error> {
    let mut i = from;
    while i < actions.len() {
        world.dialog_action_cursor = i;
        i = dispatch_one(world, actions, i, jumps)?;
    }
    Ok(())
}

/// Run a `[from, to)` range of the flat list. The block body runner: indices
/// stay relative to the full list so `jumps` stays valid.
fn run_actions_slice(
    world: &mut World,
    actions: &[Action],
    from: usize,
    to: usize,
    jumps: &[u32],
) -> Result<(), Error> {
    let mut i = from;
    while i < to {
        world.dialog_action_cursor = i;
        i = dispatch_one(world, actions, i, jumps)?;
    }
    Ok(())
}

/// The matching end of every begin (`f0c == 1`) in the list, computed once
/// with the walking `matching_end`/`skip_action` — the per-instance runner
/// then jumps in O(1) instead of re-walking the block every frame. Slots
/// that are not begins hold `u32::MAX`.
pub(crate) fn block_jumps(actions: &[Action]) -> Vec<u32> {
    actions
        .iter()
        .enumerate()
        .map(|(i, a)| {
            if a.f0c == 1 {
                matching_end(actions, i) as u32
            } else {
                u32::MAX
            }
        })
        .collect()
}

/// FUN_004b1d8c: run exactly one action, which may own a body, and return the
/// index just past it.
///
/// The runner does not walk the flat list with a truth flag. A begin owns its
/// body through the matching end; a repeat owns the one action after it; a
/// condition calls FUN_004b1a60, which runs the then-body, then consumes the
/// else marker and either runs or skips the else-body. Every other action is
/// one slot.
fn dispatch_one(
    world: &mut World,
    actions: &[Action],
    i: usize,
    jumps: &[u32],
) -> Result<usize, Error> {
    if i >= actions.len() {
        return Ok(actions.len());
    }
    let a = &actions[i];
    match a.f0c {
        1 => {
            // FUN_004b1d30: run until the matching end. The end itself is a
            // marker; execution resumes one slot after it.
            let end = jumps[i] as usize;
            run_actions_slice(world, actions, i + 1, end, jumps)?;
            Ok((end + 1).min(actions.len()))
        }
        2 => Ok(i + 1),
        3 => {
            // An else is only meaningful to the condition that owns it. A
            // stray one is a no-op.
            Ok(i + 1)
        }
        5 => {
            // FUN_004b1c0c: dispatch the body action `count` times, then skip
            // past it. The body is one action, exactly as in skip_action.
            let count = a
                .str_params
                .first()
                .map(|s| s.trim().parse::<i64>().unwrap_or(0))
                .unwrap_or(0);
            for _ in 0..count.max(0) {
                dispatch_one(world, actions, i + 1, jumps)?;
            }
            Ok(body_after(actions, i + 1, jumps))
        }
        6 => {
            // A "Set Variable" action: the first text parameter is the target,
            // the second the value, both GML. The record's relative flag adds to
            // the variable instead of assigning.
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
            Ok(i + 1)
        }
        7 => {
            // A code action: the first text parameter is GML compiled at load.
            if let Some(code) = a.str_params.first() {
                if !code.trim().is_empty() {
                    run_gml_for_targets(world, a, code)?;
                }
            }
            Ok(i + 1)
        }
        // FUN_004b1d8c reads CAction+0x11 to choose the condition executor,
        // not the action name: every question carries that flag.
        _ if a.bool20 => run_condition(world, actions, i, jumps),
        _ => {
            if crate::debug::flags().trace {
                eprintln!(
                    "  action {:?} {:?}",
                    a.name,
                    &a.str_params[..a.str_params.len().min(3)]
                );
            }
            run_for_targets(world, a)?;
            Ok(i + 1)
        }
    }
}

/// FUN_004b1a60: evaluate a condition, run or skip its then-body, consume the
/// else marker, and run or skip the else-body.
///
/// The then-body is exactly the action after the condition. When that action
/// is a begin, its matching end closes both the then and the else segments,
/// and the else marker lives inside the begin's range. That is why
/// `following_block` cannot simply return the whole begin body: the condition
/// has to stop at the else marker and choose one half.
fn run_condition(
    world: &mut World,
    actions: &[Action],
    i: usize,
    jumps: &[u32],
) -> Result<usize, Error> {
    let a = &actions[i];
    let saved_self = world.self_id;
    // Only CAction+0x12 (the third boolean, parsed as `invert`/bool24) makes
    // +0x48 a target. Without it the field is unused data and the question
    // runs on the event's own instance.
    // The ordinary question has exactly one target; it used to heap-allocate
    // a one-element vector per condition per instance per frame. Only the
    // applies-to-object branch needs a vector at all.
    let single = [world.self_id];
    let other = [world.other_id];
    let multi: Vec<i32>;
    let targets: &[i32] = if !a.invert {
        &single
    } else {
        match a.field72 {
            u32::MAX => &single,
            // CAction+0x48 == -2 is the collision's other instance.
            4294967294 => {
                if other[0] != 0 {
                    &other
                } else {
                    &[]
                }
            }
            object => {
                multi = world.of_object(object as usize);
                &multi
            }
        }
    };
    // FUN_004b1a60 with an object applies-to: every live instance of that
    // object must satisfy the question; the first failure ends the check.
    // With no instance of the object the runner leaves its accumulator at 1.
    let mut truth = true;
    for &target in targets {
        world.self_id = target;
        let mut one = condition_holds(world, a)?;
        // CAction+0x150 is the question's "Not" checkbox. It is not one of the
        // three bools the dispatcher reads, so the handler returns the raw
        // predicate and the inversion belongs here, per target (the runner
        // ANDs every applies-to instance). Monkey's ground check is
        // `if !place_meeting(x,y+1,SolidJump)`, so without this the game never
        // arms gravity; the Invincible guards in every enemy are also
        // recorded Not and used to reach their vulnerable branch.
        if a.negate {
            one = !one;
        }
        world.self_id = saved_self;
        if !one {
            truth = false;
            break;
        }
    }
    world.self_id = saved_self;

    if crate::debug::flags().trace {
        eprintln!("    [block] cond idx={i} name={:?} truth={truth}", a.name);
    }

    // Then segment.
    let mut j = if truth {
        dispatch_one(world, actions, i + 1, jumps)?
    } else {
        skip_action(actions, i + 1, jumps)
    };
    // Else segment immediately after the then segment.
    if j < actions.len() && actions[j].f0c == 3 {
        j = if truth {
            skip_action(actions, j + 1, jumps)
        } else {
            dispatch_one(world, actions, j + 1, jumps)?
        };
    }
    Ok(j.min(actions.len()))
}

/// FUN_004b18a4: skip one action and the body it owns.
///
/// A begin owns everything up to its matching end. A repeat owns one body. A
/// condition (CAction+0x11 set) owns one body; its else is a *separate* marker
/// handled by FUN_004b1a60, not part of the body. Everything else is one slot.
fn skip_action(actions: &[Action], from: usize, jumps: &[u32]) -> usize {
    if from >= actions.len() {
        return from;
    }
    let a = &actions[from];
    match a.f0c {
        1 => (jumps[from] as usize + 1).min(actions.len()),
        5 => skip_action(actions, from + 1, jumps),
        _ if a.bool20 => skip_action(actions, from + 1, jumps),
        _ => from + 1,
    }
}

/// FUN_004b1874: the index of the end that closes the begin at `from`.
///
/// It walks the flat list with `skip_action`, so a nested condition and its
/// else are consumed as a unit instead of the else being mistaken for the
/// enclosing block's own else.
fn matching_end(actions: &[Action], from: usize) -> usize {
    let mut i = from + 1;
    while i < actions.len() {
        if actions[i].f0c == 2 {
            return i;
        }
        i = skip_action_slow(actions, i);
    }
    actions.len()
}

/// The walking skip used only to build `block_jumps` (once per list per
/// dispatch, not once per begin per instance).
fn skip_action_slow(actions: &[Action], from: usize) -> usize {
    if from >= actions.len() {
        return from;
    }
    let a = &actions[from];
    match a.f0c {
        1 => (matching_end(actions, from) + 1).min(actions.len()),
        5 => skip_action_slow(actions, from + 1),
        _ if a.bool20 => skip_action_slow(actions, from + 1),
        _ => from + 1,
    }
}

/// The index just past the body at `from`, including a nested condition's
/// else when the body is itself a single condition (`FUN_004b1d8c`'s return).
fn body_after(actions: &[Action], from: usize, jumps: &[u32]) -> usize {
    if from >= actions.len() {
        return from;
    }
    let a = &actions[from];
    let mut after = skip_action(actions, from, jumps);
    if a.bool20 && after < actions.len() && actions[after].f0c == 3 {
        after = skip_action(actions, after + 1, jumps);
    }
    after
}

/// Is this text exactly `<object>.<field>`? Object names in this game may
/// contain spaces (`mp recov.x`), and the reference is an absolute position,
/// not an expression. Keeping the test syntactic avoids a name lookup for
/// every dotted GML expression the game evaluates.
fn is_qualified_reference(text: &str) -> bool {
    let mut parts = text.split('.');
    let (Some(object), Some(field), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    if object.is_empty() || field.is_empty() {
        return false;
    }
    object
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == ' ')
        && field.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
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
        // An empty *string* parameter is empty text, not the number zero. The
        // editor leaves optional captions empty (the stat drawer's
        // `action_draw_life` has `str_params[2] == ""`); turning that into
        // Real(0) made `str_arg` format it as "0" and the stats window drew
        // `LEVEL 01` instead of `LEVEL 1`.
        return match kind {
            1 | 2 => Value::Str("".into()),
            _ => Value::Real(0.0),
        };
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
    // A qualified instance reference (`Monkey.x`, `mp recov.x`) is already an
    // absolute value, even when the action's relative checkbox is set. The
    // editor wrote the target's position, not an offset: `Getmonkyout` creates
    // the pet at `Monkey.x, Monkey.y` and `precdraw` moves to `mp recov.x,
    // mp recov.y`. Adding the caller's position again put the pet at the far
    // edge of the view and walked the MP-recovery preview off its panel.
    // Resolving the reference before the general expression parser also marks
    // it as absolute for the action handlers.
    if is_qualified_reference(t) {
        if let Some(v) = world.resource_reference(t) {
            world.action_param_resource = true;
            return v;
        }
    }
    match world.eval_expression(t) {
        Ok(v) => v,
        // A parameter can also be a resource reference written by the editor:
        // `mp recov.x`, the position of an instance of an object whose name has
        // a space in it. It is not an expression, and the runner resolves it by
        // name.
        Err(_) => match world.resource_reference(t) {
            Some(v) => {
                world.action_param_resource = true;
                v
            }
            // Otherwise it is text the action wants verbatim (a variable name,
            // a message).
            None => Value::Str(t.into()),
        },
    }
}

/// The arguments an action's handler receives, in record order, written
/// into the world's recycled buffer. The caller returns the buffer with
/// `return_action_args` after the handler runs; a re-entrant call (a
/// handler that dispatches another action) gets a fresh vector instead.
fn action_args(world: &mut World, a: &Action) -> Vec<Value> {
    let mut out = if world.action_args_in_use {
        Vec::new()
    } else {
        world.action_args_in_use = true;
        std::mem::take(&mut world.action_args_scratch)
    };
    out.clear();
    if a.str_params.is_empty() {
        out.extend(a.int_params.iter().map(|n| Value::Real(*n as f64)));
    } else {
        for (i, t) in a.str_params.iter().enumerate() {
            let v = eval_param(world, t, a.int_params.get(i).copied().unwrap_or(0));
            out.push(v);
        }
    }
    out
}

/// Hand an argument buffer back for reuse. A re-entrant buffer (allocated
/// while the pooled one was in use) is dropped instead.
fn return_action_args(world: &mut World, mut buf: Vec<Value>) {
    if world.action_args_in_use && world.action_args_scratch.is_empty() {
        buf.clear();
        world.action_args_scratch = buf;
        world.action_args_in_use = false;
    }
}

/// Evaluate a condition action: ask the runtime, then treat 1 as true.
fn condition_holds(world: &mut World, a: &Action) -> Result<bool, Error> {
    world.action_param_resource = false;
    let mut args = action_args(world, a);
    let saved = world.action_relative;
    let saved_box = world.action_checkbox;
    // FUN_005295dc/FUN_00529be4 write the runner's relative global as
    // `CAction+0x10 ? CAction+0x4c : 0`: the record's relative flag only
    // applies when the +0x10 gate is set.
    world.action_relative = a.relative && a.bool16;
    world.action_checkbox = a.bool16;
    let v = world.call(&a.name, &args);
    world.action_relative = saved;
    world.action_checkbox = saved_box;
    return_action_args(world, std::mem::take(&mut args));
    let v = v?;
    if crate::debug::flags().trace {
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
    world.action_param_resource = false;
    let mut args = action_args(world, a);
    let saved = world.action_relative;
    let saved_box = world.action_checkbox;
    // FUN_005295dc/FUN_00529be4 write the runner's relative global as
    // `CAction+0x10 ? CAction+0x4c : 0`: the record's relative flag only
    // applies when the +0x10 gate is set.
    world.action_relative = a.relative && a.bool16;
    world.action_checkbox = a.bool16;
    let result = world.call(&a.name, &args);
    world.action_relative = saved;
    world.action_checkbox = saved_box;
    return_action_args(world, std::mem::take(&mut args));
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
    if !a.invert {
        return call_action(world, a);
    }
    match a.field72 {
        u32::MAX => call_action(world, a),
        4294967294 => {
            if world.other_id == 0 {
                return Ok(());
            }
            let saved = world.self_id;
            world.self_id = world.other_id;
            let r = call_action(world, a);
            world.self_id = saved;
            r
        }
        object => {
            // The object table files an instance under every ancestor
            // (`FUN_004ad930`), so an applies-to parent runs on its children
            // too, not only on the exact object slot.
            // Scratch buffer instead of a fresh `of_object` clone per
            // applies-to dispatch; taken out so the handler can mutate the
            // world (and re-enter this branch) without aliasing it.
            let mut targets = std::mem::take(&mut world.dispatch_ids_scratch);
            world.of_object_into(object as usize, &mut targets);
            let saved = world.self_id;
            let mut outcome = Ok(());
            for index in 0..targets.len() {
                let id = targets[index];
                if !world.get_ref(id).map(|i| i.alive).unwrap_or(false) {
                    continue;
                }
                world.self_id = id;
                let r = call_action(world, a);
                world.self_id = saved;
                if let Err(e) = r {
                    outcome = Err(e);
                    break;
                }
            }
            world.dispatch_ids_scratch = targets;
            outcome
        }
    }
}

/// Run a piece of GML in the action's applies-to scope: the same target rule
/// as `run_for_targets` (FUN_004b1910 binds self from CAction+0x48), for the
/// "Set Variable" and code actions whose body is GML rather than a builtin.
fn run_gml_for_targets(world: &mut World, a: &Action, source: &str) -> Result<(), Error> {
    if crate::debug::flags().mp_watch && source.contains("MP") {
        eprintln!("[GML] action {:?} source: {}", a.name, source);
    }
    if crate::debug::flags().jp_watch && source.contains("jpcontrol") {
        let sid = world.self_id;
        let onrope = world.eval_expression("Monkey.onrope").ok();
        let jp = world.eval_expression("jpcontrol").ok();
        let pressed = world
            .eval_expression("keyboard_check_pressed(jpcontrol)")
            .ok();
        let lit = world.eval_expression("keyboard_check_pressed(18)").ok();
        let pm = world.eval_expression("place_meeting(x,y+1,Wall)").ok();
        let spdb = world.eval_expression("spdb").ok();
        eprintln!("[JP] self={sid} onrope={onrope:?} jp={jp:?} pressed_gate={pressed:?} literal18={lit:?} place_meeting={pm:?} spdb={spdb:?}");
    }
    let watch = crate::debug::flags().jp_watch && source.contains("jpcontrol");
    if !a.invert {
        return world.run_instance_code(source).map(|_| ());
    }
    let result = match a.field72 {
        u32::MAX => world.run_instance_code(source).map(|_| ()),
        4294967294 => {
            if world.other_id == 0 {
                return Ok(());
            }
            let saved = world.self_id;
            world.self_id = world.other_id;
            let r = world.run_instance_code(source).map(|_| ());
            world.self_id = saved;
            r
        }
        object => {
            // The object table files an instance under every ancestor
            // (FUN_004ad930), and a concrete instance id is a selector too.
            // This branch used to compare the object slot exactly, so a
            // parent or id applies-to on a Set Variable/code action silently
            // ran on no instance.
            // Same scratch pattern as the action applies-to above.
            let mut targets = std::mem::take(&mut world.dispatch_ids_scratch);
            world.of_object_into(object as usize, &mut targets);
            let saved = world.self_id;
            let mut outcome = Ok(());
            for index in 0..targets.len() {
                let id = targets[index];
                world.self_id = id;
                let r = world.run_instance_code(source);
                world.self_id = saved;
                if let Err(e) = r {
                    outcome = Err(e);
                    break;
                }
            }
            world.dispatch_ids_scratch = targets;
            outcome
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
