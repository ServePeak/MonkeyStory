//! Collision: the runner's `9bb4` phase.
//!
//! The bounding box is tested first and is inclusive at both edges; the sprite's
//! mask is consulted only when the boxes overlap. `gmrt` takes masks through the
//! `Masks` source so this module does not depend on how `gmdata` stores them.

use crate::events::dispatch_dead;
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

/// Candidate pairs whose bounding boxes overlap, in the same order the old
/// all-pairs walk produced (lower instance slot first, then the higher slot).
/// A uniform grid keeps the cost near the number of nearby instances instead
/// of the room's square: the cage has 615 instances and the old walk tested
/// ~189k pairs every frame, which was the enemy-count lag.
fn overlapping_pairs(boxes: &[(i32, Box2)]) -> Vec<(usize, usize)> {
    const CELL: f64 = 128.0;
    use std::collections::HashMap;
    let mut grid: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    for (index, (_, b)) in boxes.iter().enumerate() {
        let x0 = (b.left / CELL).floor() as i32;
        let x1 = (b.right / CELL).floor() as i32;
        let y0 = (b.top / CELL).floor() as i32;
        let y1 = (b.bottom / CELL).floor() as i32;
        for x in x0..=x1 {
            for y in y0..=y1 {
                grid.entry((x, y)).or_default().push(index);
            }
        }
    }
    let mut pairs = Vec::new();
    for (a, (_, box_a)) in boxes.iter().enumerate() {
        let x0 = (box_a.left / CELL).floor() as i32;
        let x1 = (box_a.right / CELL).floor() as i32;
        let y0 = (box_a.top / CELL).floor() as i32;
        let y1 = (box_a.bottom / CELL).floor() as i32;
        let mut candidates = Vec::new();
        for x in x0..=x1 {
            for y in y0..=y1 {
                if let Some(cell) = grid.get(&(x, y)) {
                    candidates.extend(cell.iter().copied().filter(|b| *b > a));
                }
            }
        }
        candidates.sort_unstable();
        candidates.dedup();
        for b in candidates {
            if box_a.overlaps(&boxes[b].1) {
                pairs.push((a, b));
            }
        }
    }
    pairs
}

/// Run the collision phase: every instance against every other, dispatching the
/// collision event (def 4) once per overlapping pair in slot order. The
/// sub-event is the *other object's index* (the Monkey's collision with the
/// Wall is 4/3), which is also what makes the pair filter cheap: a pair whose
/// objects register no matching event never reaches the mask test.
pub fn phase(world: &mut World) -> Result<Vec<(i32, i32)>, Error> {
    // One global reference table per world, built from the object records.
    // Hand-built test worlds have no table yet; build it once before the phase
    // so they follow the same rule as the game.
    if world.collision_table.is_none() {
        world.collision_table = Some(std::sync::Arc::new(
            crate::collision_table::CollisionTable::from_defs(&world.objects),
        ));
    }
    let boxes = world.boxes();
    let objects: Vec<usize> = boxes
        .iter()
        .filter_map(|(id, _)| world.get_ref(*id).map(|i| i.object))
        .collect();
    let mut pairs = Vec::new();
    for (a, b) in overlapping_pairs(&boxes) {
        let (ida, idb) = (boxes[a].0, boxes[b].0);
        let (oa, ob) = (objects[a], objects[b]);
        // Look the object pair up in the global reference table. The table
        // already includes the runner's event pairs and the enemy base-class
        // exclusions (Enemy<->Enemy, Enemy<->Player).
        let allowed = world
            .collision_table
            .as_ref()
            .map(|table| table.allows(oa, ob))
            .unwrap_or(false);
        if !allowed {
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
    // `FUN_00539bb4` tests each pair once and then dispatches in both
    // directions unconditionally. It does not re-test the pair and does not
    // check the destroyed flag between the two events. That is observable:
    // Piercing Banana's event destroys the banana on the first enemy, and the
    // same frame's remaining pairs still have to damage their enemies.
    let object_of = |world: &World, id: i32| {
        world
            .instances
            .iter()
            .find(|i| i.id == id)
            .map(|i| i.object as u32)
            .unwrap_or(u32::MAX)
    };
    for (a, b) in &pairs {
        // The runner tests each instance pair immediately before dispatching
        // it, so an earlier solid reset can hide a later tile. A pair whose
        // instance died during this phase keeps the box it had at test time
        // (destroying an instance does not move it), and the runner still
        // dispatches to it. That is what lets Piercing Banana damage every
        // enemy it overlapped before its own event destroyed it.
        let a_alive = world.get_ref(*a).map(|i| i.alive).unwrap_or(false);
        let b_alive = world.get_ref(*b).map(|i| i.alive).unwrap_or(false);
        if a_alive && b_alive && !world.collides(*a, *b) {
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
        let ob = object_of(world, *b);
        world.other_id = *b;
        dispatch_dead(world, *a, 4, ob)?;
        world.other_id = 0;
        let oa = object_of(world, *a);
        world.other_id = *a;
        dispatch_dead(world, *b, 4, oa)?;
        world.other_id = 0;
        if !solid || !a_alive || !b_alive || !world.collides(*a, *b) {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn b(left: f64, top: f64, right: f64, bottom: f64) -> Box2 {
        Box2 { left, top, right, bottom }
    }

    /// Kills: a grid that drops pairs whose boxes only touch at a cell
    /// boundary, or that reorders the runner's lower-slot-first pair walk.
    #[test]
    fn the_grid_finds_exactly_the_pairs_the_brute_force_walk_finds() {
        let boxes = vec![
            (1, b(0.0, 0.0, 10.0, 10.0)),
            (2, b(10.0, 5.0, 20.0, 15.0)),   // touches box 1 at x=10
            (3, b(127.0, 0.0, 130.0, 4.0)),  // straddles a cell boundary
            (4, b(128.0, 1.0, 140.0, 3.0)),  // overlaps box 3, other cell
            (5, b(500.0, 500.0, 510.0, 510.0)),
            (6, b(-5.0, -5.0, 1.0, 1.0)),    // negative cells
        ];
        let mut expected = Vec::new();
        for a in 0..boxes.len() {
            for b in (a + 1)..boxes.len() {
                if boxes[a].1.overlaps(&boxes[b].1) {
                    expected.push((a, b));
                }
            }
        }
        assert_eq!(overlapping_pairs(&boxes), expected);
        assert_eq!(overlapping_pairs(&boxes), vec![(0, 1), (0, 5), (2, 3)]);
    }
}
