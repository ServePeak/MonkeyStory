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
            // The runner iterates its **object-pair table**, not every pair
            // of live instances. A pair is in that table only when one of the
            // objects registers a Collision event for the other (including the
            // parent-object walk). The solid flag does not add a pair: Nubv2
            // is solid, but it has no Collision event naming the Monkey or the
            // other NUB types, so the runners pass through each other. Adding
            // every solid pair made enemies block the player, other enemy
            // types, and each other.
            if !has_collision_event(world, oa, ob) && !has_collision_event(world, ob, oa) {
                continue;
            }
            if world.collides(ida, idb) {
                if crate::debug::flags().coll_trace {
                    let pa = world.get_ref(ida).map(|i| (i.x, i.y, i.vspeed)).unwrap_or_default();
                    let pb = world.get_ref(idb).map(|i| (i.x, i.y)).unwrap_or_default();
                    eprintln!("[COLL] pair {} obj{} {:?} vs {} obj{} {:?}", ida, oa, pa, idb, ob, pb);
                }
                pairs.push((ida, idb));
            }
        }
    }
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
        // The runner's `9bb4`: for a solid pair, `FUN_004abf7c(inst)` copies
        // xprevious/yprevious back into x/y before the Collision events. It is
        // a full reset, not a per-axis one: the event's own move_contact is
        // what turns the reset into a landing.
        let solid = world.get_ref(*a).map(|i| i.solid).unwrap_or(false)
            || world.get_ref(*b).map(|i| i.solid).unwrap_or(false);
        if solid {
            world.revert_to_previous(*a);
            world.revert_to_previous(*b);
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
        if !solid
            || !world.get_ref(*a).map(|i| i.alive).unwrap_or(false)
            || !world.get_ref(*b).map(|i| i.alive).unwrap_or(false)
            || !world.collides(*a, *b)
        {
            continue;
        }
        // Still solid-overlapping after the events. `FUN_004ac2d4` updates a
        // path position (the game's enemies are not on paths), then `9bb4`
        // re-applies exactly one frame of motion from the previous position:
        //     x = xprevious + hspeed, y = yprevious + vspeed
        // and re-tests. If that still overlaps, the full previous position is
        // restored again. The runner does NOT search for a free cell or push
        // either actor out by its bbox; the earlier push-out was the source of
        // the player being shoved by invisible solid actors and of monsters
        // climbing around geometry.
        world.move_from_previous(*a);
        world.move_from_previous(*b);
        if world.collides(*a, *b) {
            world.revert_to_previous(*a);
            world.revert_to_previous(*b);
        }
    }
    Ok(pairs)
}
