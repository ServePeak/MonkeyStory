//! Collision: the runner's `9bb4` phase.
//!
//! The bounding box is tested first and is inclusive at both edges; the sprite's
//! mask is consulted only when the boxes overlap. `gmrt` takes masks through the
//! `Masks` source so this module does not depend on how `gmdata` stores them.

use crate::events::dispatch;
use crate::world::World;
use gmvm::error::Error;

/// The information a collision test needs about an instance.
#[derive(Debug, Clone, Copy)]
pub struct Box2 {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Box2 {
    /// Inclusive overlap: boxes that touch at an edge collide.
    pub fn overlaps(&self, o: &Box2) -> bool {
        self.left <= o.right && o.left <= self.right && self.top <= o.bottom && o.top <= self.bottom
    }
}

/// The bounding box of an instance, from its position and its sprite's size.
pub fn bbox(x: f64, y: f64, w: f64, h: f64, xorigin: f64, yorigin: f64) -> Box2 {
    Box2 {
        left: x - xorigin,
        top: y - yorigin,
        right: x - xorigin + w - 1.0,
        bottom: y - yorigin + h - 1.0,
    }
}

/// Whether `owner`'s object registers the collision event (4, `other`): the
/// runner's collision phase only ever tests pairs the events ask for, so a
/// room's tiled walls — no collision events between them — cost nothing beyond
/// the bbox overlap check.
fn has_collision_event(world: &World, owner: usize, other: usize) -> bool {
    // The event kind can name the other object or any of its ancestors: the
    // runner's FUN_004b1e34 walks the other object's parent chain after the
    // self chain. Without this an item child whose parent's collision names a
    // parent of its collider is never even tested as a pair.
    let mut named = vec![other as i32];
    let mut ancestor = world
        .objects
        .get(other)
        .and_then(|d| (d.parent >= 0).then_some(d.parent as usize));
    let mut guard = 0;
    while let Some(o) = ancestor {
        if guard > 64 {
            break;
        }
        guard += 1;
        named.push(o as i32);
        ancestor = world
            .objects
            .get(o)
            .and_then(|d| (d.parent >= 0).then_some(d.parent as usize));
    }
    let mut current = Some(owner);
    let mut guard = 0;
    while let Some(o) = current {
        if guard > 64 {
            break;
        }
        guard += 1;
        let Some(def) = world.objects.get(o) else { break };
        if def
            .events
            .iter()
            .any(|e| e.group == 4 && named.contains(&e.kind))
        {
            return true;
        }
        current = if def.parent >= 0 { Some(def.parent as usize) } else { None };
    }
    false
}

/// Run the collision phase: every instance against every other, dispatching the
/// collision event (def 4) once per overlapping pair in slot order. The
/// sub-event is the *other object's index* (the Monkey's collision with the
/// Wall is 4/3), which is also what makes the pair filter cheap: a pair whose
/// objects register no matching event never reaches the mask test.
pub fn phase(world: &mut World) -> Result<Vec<(i32, i32)>, Error> {
    let boxes = world.boxes();
    let objects: Vec<usize> = boxes
        .iter()
        .filter_map(|(id, _)| world.get_ref(*id).map(|i| i.object))
        .collect();
    let mut pairs = Vec::new();
    // Eventless solid pairs are processed only after every evented pair. A
    // moving NUB touching the platform under it and a wall body beside it used
    // to have the platform pair revert it first, so by the time its 4/<block>
    // event was reached the pair no longer overlapped and the monster never
    // bounced. The runner's event dispatch is what resolves a mover; the
    // solid-only pass is a last-resort block.
    let mut blocking = Vec::new();
    for a in 0..boxes.len() {
        for b in (a + 1)..boxes.len() {
            // The bboxes are already in hand, so a pair whose boxes cannot
            // overlap is skipped without touching the instances: collides()
            // would recompute both boxes and their masks, which is where a
            // 1500-instance room spends its seconds.
            if !boxes[a].1.overlaps(&boxes[b].1) {
                continue;
            }
            let (ida, idb) = (boxes[a].0, boxes[b].0);
            let (oa, ob) = (objects[a], objects[b]);
            // A solid pair blocks even when neither object registers a
            // collision event. `Monsterblock` has no events at all, but it is
            // solid; skipping eventless pairs let enemies walk into it and
            // stay embedded. The runner's phase tests every overlapping pair
            // and only the dispatch is event-driven. Two static solid tiles
            // cannot resolve anything, though, and testing every adjacent
            // pair in a tiled room is both pointless and able to rewrite a
            // tile's position through the revert; only keep a static pair
            // when one of them is actually moving.
            let solid = world.get_ref(ida).map(|i| i.solid).unwrap_or(false)
                || world.get_ref(idb).map(|i| i.solid).unwrap_or(false);
            let moving = |id: i32| {
                world.get_ref(id).map(|i| {
                    i.hspeed != 0.0
                        || i.vspeed != 0.0
                        || i.gravity != 0.0
                }).unwrap_or(false)
            };
            let evented =
                has_collision_event(world, oa, ob) || has_collision_event(world, ob, oa);
            let blocking_pair = !evented && solid && (moving(ida) || moving(idb));
            if !evented && !blocking_pair {
                continue;
            }
            if world.collides(ida, idb) {
                if crate::debug::flags().coll_trace {
                    let pa = world.get_ref(ida).map(|i| (i.x, i.y, i.vspeed)).unwrap_or_default();
                    let pb = world.get_ref(idb).map(|i| (i.x, i.y)).unwrap_or_default();
                    eprintln!("[COLL] pair {} obj{} {:?} vs {} obj{} {:?}", ida, oa, pa, idb, ob, pb);
                }
                if blocking_pair {
                    blocking.push((ida, idb));
                } else {
                    pairs.push((ida, idb));
                }
            }
        }
    }
    pairs.extend(blocking);
    for (a, b) in &pairs {
        if !world.get_ref(*a).map(|i| i.alive).unwrap_or(false) || !world.get_ref(*b).map(|i| i.alive).unwrap_or(false) {
            continue;
        }
        // Re-test immediately before the event. The runner interleaves its
        // collision test and its dispatch pair by pair: after the first pair's
        // event reverts a solid mover to its previous position, the next pair
        // is tested at the reverted position. Collecting every pair up front
        // and dispatching them afterwards made a monster that touched two
        // adjacent wall tiles run its 4/<wall> event twice in one frame, so
        // `action_reverse_xdir` flipped its speed right, then left again, and
        // it stayed wedged on the platform corner. A pair that no longer
        // collides must be skipped.
        if !world.collides(*a, *b) {
            continue;
        }
        // The runner's `9bb4` reverts both instances to their pre-collision
        // positions before the events when the pair is solid (the note's
        // "reset motion before"), which is what turns the event's own
        // `move_contact` into a landing: the revert lifts the mover to where
        // it was, and `move_contact(direction, n)` snaps it onto the surface.
        let solid = world.get_ref(*a).map(|i| i.solid).unwrap_or(false)
            || world.get_ref(*b).map(|i| i.solid).unwrap_or(false);
        let axes = if solid {
            world.collision_axis(*a, *b)
        } else {
            (false, false)
        };
        if solid {
            world.revert_collision_axis(*a, axes);
            world.revert_collision_axis(*b, axes);
        }
        let ob = world.get_ref(*b).map(|i| i.object as u32).unwrap_or(u32::MAX);
        world.other_id = *b;
        dispatch(world, *a, 4, ob)?;
        world.other_id = 0;
        if !world.get_ref(*a).map(|i| i.alive).unwrap_or(false) || !world.get_ref(*b).map(|i| i.alive).unwrap_or(false) {
            continue;
        }
        let oa = world.get_ref(*a).map(|i| i.object as u32).unwrap_or(u32::MAX);
        world.other_id = *a;
        dispatch(world, *b, 4, oa)?;
        world.other_id = 0;
        // Still solid-overlapping after the events: the runner re-reverts.
        if solid && world.get_ref(*a).map(|i| i.alive).unwrap_or(false) && world.get_ref(*b).map(|i| i.alive).unwrap_or(false)
            && world.collides(*a, *b)
        {
            world.revert_collision_axis(*a, axes);
            world.revert_collision_axis(*b, axes);
            // Reverting to `previous` is only enough when that position was
            // free. A solid that was reached while the pair was not tested
            // (or a spawn whose `previous` is the spawn point) leaves the
            // actor embedded; push it out along the axis it was trying to
            // move on. Nubv2 is solid in the data, so do not require a
            // non-solid mover: `separate_from_solid` only moves an instance
            // that is actually trying to move, and leaves walls/blocks alone.
            // Ground contact has a speed of zero on the collision axis, so a
            // walker on a platform is not lifted.
            if world.separate_from_solid(*a, *b) {
                if world.collides(*a, *b) {
                    world.separate_from_solid(*b, *a);
                }
            } else if world.separate_from_solid(*b, *a) {
                // The first instance was static; the second did the moving.
            }
        }
    }
    Ok(pairs)
}
