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

/// Candidate pairs whose bounding boxes overlap, in lower-global-slot-first
/// order, for the grid-vs-brute-force equivalence test. The phase itself walks
/// the runner's object-grouped order (`PairKey`), not this slot order.
/// A uniform grid keeps the cost near the number of nearby instances instead
/// of the room's square: the cage has 615 instances and the old walk tested
/// ~189k pairs every frame, which was the enemy-count lag.
#[cfg(test)]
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
    // A bitset deduplicates the cell members in place and yields them in
    // ascending slot order, which is exactly what sort_unstable + dedup did,
    // without a Vec allocation (and its growth) for every one of the room's
    // ~600 boxes. The pair order the events dispatch in is unchanged.
    let mut seen = vec![0u64; boxes.len().div_ceil(64)];
    for (a, (_, box_a)) in boxes.iter().enumerate() {
        seen.fill(0);
        let x0 = (box_a.left / CELL).floor() as i32;
        let x1 = (box_a.right / CELL).floor() as i32;
        let y0 = (box_a.top / CELL).floor() as i32;
        let y1 = (box_a.bottom / CELL).floor() as i32;
        for x in x0..=x1 {
            for y in y0..=y1 {
                if let Some(cell) = grid.get(&(x, y)) {
                    for &b in cell {
                        if b > a {
                            seen[b / 64] |= 1u64 << (b % 64);
                        }
                    }
                }
            }
        }
        for (word_index, word) in seen.iter().enumerate() {
            let mut bits = *word;
            while bits != 0 {
                let b = word_index * 64 + bits.trailing_zeros() as usize;
                if box_a.overlaps(&boxes[b].1) {
                    pairs.push((a, b));
                }
                bits &= bits - 1;
            }
        }
    }
    pairs
}

/// The sub-event is the *other object's index* (the Monkey's collision with the
/// Wall is 4/3), which is also what makes the pair filter cheap: a pair whose
/// objects register no matching event never reaches the mask test. The object
/// pairs themselves come from the game's 4/<object> events
/// (`CollisionTable::from_defs`), the same records `FUN_00539878` reads.
const CELL: f64 = 128.0;

fn cell_bounds(b: &Box2) -> (i32, i32, i32, i32) {
    (
        (b.left / CELL).floor() as i32,
        (b.right / CELL).floor() as i32,
        (b.top / CELL).floor() as i32,
        (b.bottom / CELL).floor() as i32,
    )
}

/// Candidate slots in any of `a`'s cells, deduplicated, ascending.
/// The bitset and output buffer are caller-owned scratch space: rebuilding
/// both for each of the room's ~600 boxes was a per-frame allocation storm.
fn cell_candidates(
    grid: &std::collections::HashMap<
        (i32, i32),
        Vec<usize>,
        std::hash::BuildHasherDefault<crate::world::IdHasher>,
    >,
    a: usize,
    boxes: &[(i32, Box2)],
    seen: &mut [u64],
    out: &mut Vec<usize>,
) {
    seen.fill(0);
    out.clear();
    let b = &boxes[a].1;
    let x0 = (b.left / CELL).floor() as i32;
    let x1 = (b.right / CELL).floor() as i32;
    let y0 = (b.top / CELL).floor() as i32;
    let y1 = (b.bottom / CELL).floor() as i32;
    for x in x0..=x1 {
        for y in y0..=y1 {
            if let Some(members) = grid.get(&(x, y)) {
                for &other in members {
                    if other != a {
                        seen[other / 64] |= 1u64 << (other % 64);
                    }
                }
            }
        }
    }
    for (wi, word) in seen.iter().enumerate() {
        let mut bits = *word;
        while bits != 0 {
            let other = wi * 64 + bits.trailing_zeros() as usize;
            if b.overlaps(&boxes[other].1) {
                out.push(other);
            }
            bits &= bits - 1;
        }
    }
}

/// The runner's pair order, from `FUN_00539878` (the pair-list writer) and
/// `FUN_00539bb4` (the phase): object index A ascending, then object index
/// B >= A ascending, then instance slot within A, then within B. The object
/// pair is the outer loop, so global instance-slot order is NOT the same walk
/// when a room's instances of two object types are interleaved in creation
/// order. `(objA, objB, slotA, slotB)`, with objA <= objB.
type PairKey = (usize, usize, usize, usize);

/// Per-world collision buffers, cleared rather than dropped each frame.
/// `phase` used to allocate the box copy, the grid, three hash maps, the
/// pending/processed sets and two temporary vectors every frame, plus one
/// `Vec` per box for `cells_of`. `HashMap::clear`/`Vec::clear` keep capacity,
/// so after the first frame the phase allocates only for new grid cells.
#[derive(Debug, Default)]
pub struct CollisionScratch {
    boxes: Vec<(i32, Box2)>,
    // Cheap hasher (loop iteration 10 variant): grid iteration order is
    // never observed (candidates come out bitset-ascending; reset clears
    // in any order), and local_slot/processed are lookup-only.
    grid: std::collections::HashMap<
        (i32, i32),
        Vec<usize>,
        std::hash::BuildHasherDefault<crate::world::IdHasher>,
    >,
    local_slot: crate::world::IdMap<usize>,
    slot_of: crate::world::IdMap<usize>,
    // Slot (into `boxes`) -> object index, filled once per phase from the
    // same walk that builds `local_slot`'s ids: object is immutable for a
    // box slot across the phase (refresh only rewrites the box), so
    // enqueue/pair_key/dispatch read this instead of 2-4 get_ref probes
    // per surviving pair.
    box_object: Vec<usize>,
    dirty: std::collections::HashSet<i32>,
    pending: std::collections::BTreeMap<PairKey, (usize, usize)>,
    processed:
        std::collections::HashSet<PairKey, std::hash::BuildHasherDefault<crate::world::IdHasher>>,
    seen: Vec<u64>,
    candidates: Vec<usize>,
    moved: Vec<i32>,
    pairs: Vec<(i32, i32)>,
}

impl CollisionScratch {
    fn reset(&mut self) {
        // Empty the cells but keep each member vector's capacity: dropping
        // the map's values would reallocate every cell every frame.
        for members in self.grid.values_mut() {
            members.clear();
        }
        self.local_slot.clear();
        self.slot_of.clear();
        self.dirty.clear();
        self.pending.clear();
        self.processed.clear();
        self.candidates.clear();
        self.moved.clear();
        self.pairs.clear();
    }
}

fn pair_key(
    world: &World,
    local_slot: &crate::world::IdMap<usize>,
    boxes: &[(i32, Box2)],
    box_object: &[usize],
    a: usize,
    b: usize,
) -> Option<PairKey> {
    let ida = boxes[a].0;
    let idb = boxes[b].0;
    let oa = *box_object.get(a)?;
    let ob = *box_object.get(b)?;
    let local = |id: i32, object: usize| {
        local_slot.get(&id).copied().unwrap_or_else(|| {
            world
                .ids_of_object(object)
                .iter()
                .position(|x| *x == id)
                .unwrap_or(usize::MAX)
        })
    };
    if oa <= ob {
        Some((oa, ob, local(ida, oa), local(idb, ob)))
    } else {
        Some((ob, oa, local(idb, ob), local(ida, oa)))
    }
}

fn enqueue(
    world: &World,
    local_slot: &crate::world::IdMap<usize>,
    boxes: &[(i32, Box2)],
    box_object: &[usize],
    pending: &mut std::collections::BTreeMap<PairKey, (usize, usize)>,
    processed: &std::collections::HashSet<
        PairKey,
        std::hash::BuildHasherDefault<crate::world::IdHasher>,
    >,
    a: usize,
    b: usize,
) {
    // The object-pair rule is symmetric (bits are set both ways and the
    // class policy is symmetric), so a disallowed pair can be dropped here
    // instead of costing a PairKey build, a BTreeMap insert and a later
    // `allows` check in the main loop for every overlapping pair.
    let oa = box_object.get(a).copied();
    let ob = box_object.get(b).copied();
    if let (Some(oa), Some(ob)) = (oa, ob) {
        let allowed = world
            .collision_table
            .as_ref()
            .map(|t| t.allows(oa, ob))
            .unwrap_or(false);
        if !allowed {
            return;
        }
    }
    if let Some(key) = pair_key(world, local_slot, boxes, box_object, a, b) {
        if !processed.contains(&key) {
            let (lo, hi) = if a < b { (a, b) } else { (b, a) };
            pending.entry(key).or_insert((lo, hi));
        }
    }
}

/// Seed the broad phase: fill the grid, local slots and candidate pairs,
/// and queue every plausible pair for its turn.
fn seed_candidates(world: &mut World, s: &mut CollisionScratch) {
    s.reset();
    {
        let cached = world.boxes();
        s.boxes.clear();
        s.boxes.extend_from_slice(&cached);
    }
    for slot in 0..s.boxes.len() {
        let (x0, x1, y0, y1) = cell_bounds(&s.boxes[slot].1);
        for x in x0..=x1 {
            for y in y0..=y1 {
                s.grid.entry((x, y)).or_default().push(slot);
            }
        }
    }
    // A creation slot inside an object, not the global instance slot: the
    // runner's instance list is per object (`room+0x78[obj][slot]`).
    for object in 0..world.objects.len() {
        for (slot, id) in world.ids_of_object(object).iter().enumerate() {
            s.local_slot.insert(*id, slot);
        }
    }
    // Slot -> object for the boxes vec, once per phase (object never
    // changes for a box slot during the phase; refresh rewrites only
    // the box). One get_ref per box replaces 2-4 per surviving pair in
    // enqueue/pair_key below.
    s.box_object.clear();
    s.box_object.extend(
        s.boxes
            .iter()
            .map(|(id, _)| world.get_ref(*id).map(|i| i.object).unwrap_or(usize::MAX)),
    );
    debug_assert_eq!(s.box_object.len(), s.boxes.len());
    s.seen.clear();
    s.seen.resize(s.boxes.len().div_ceil(64), 0);
    for a in 0..s.boxes.len() {
        cell_candidates(&s.grid, a, &s.boxes, &mut s.seen, &mut s.candidates);
        for index in 0..s.candidates.len() {
            let b = s.candidates[index];
            if b > a {
                enqueue(
                    world,
                    &s.local_slot,
                    &s.boxes,
                    &s.box_object,
                    &mut s.pending,
                    &s.processed,
                    a,
                    b,
                );
            }
        }
    }
    s.slot_of.clear();
    s.slot_of
        .extend(s.boxes.iter().enumerate().map(|(i, (id, _))| (*id, i)));
}

/// Run the collision phase: every overlapping pair, in the runner's
/// object-grouped order, tested at its own turn like `FUN_00539bb4`. A uniform
/// grid keeps the candidate walk local; instances moved by an earlier event
/// are refreshed in the grid and can create new pairs for later turns.
pub fn phase(world: &mut World) -> Result<Vec<(i32, i32)>, Error> {
    if world.collision_table.is_none() {
        world.collision_table = Some(std::sync::Arc::new(
            crate::collision_table::CollisionTable::from_defs(&world.objects),
        ));
    }
    let mut s = world.collision_scratch.replace(CollisionScratch::default());
    seed_candidates(world, &mut s);
    // Refresh one instance in the grid after an event moved it.
    fn refresh(
        world: &World,
        id: i32,
        boxes: &mut [(i32, Box2)],
        grid: &mut std::collections::HashMap<
            (i32, i32),
            Vec<usize>,
            std::hash::BuildHasherDefault<crate::world::IdHasher>,
        >,
        dirty: &mut std::collections::HashSet<i32>,
        slot_of: &crate::world::IdMap<usize>,
    ) -> Option<usize> {
        if !dirty.remove(&id) {
            return slot_of.get(&id).copied();
        }
        let slot = *slot_of.get(&id)?;
        let (x0, x1, y0, y1) = cell_bounds(&boxes[slot].1);
        for x in x0..=x1 {
            for y in y0..=y1 {
                if let Some(members) = grid.get_mut(&(x, y)) {
                    members.retain(|s| *s != slot);
                }
            }
        }
        if let Some(fresh) = world.bbox_of(id) {
            boxes[slot].1 = fresh;
        }
        let (x0, x1, y0, y1) = cell_bounds(&boxes[slot].1);
        for x in x0..=x1 {
            for y in y0..=y1 {
                grid.entry((x, y)).or_default().push(slot);
            }
        }
        Some(slot)
    }

    while let Some((key, (a, b))) = s.pending.iter().next().map(|(k, v)| (*k, *v)) {
        s.pending.remove(&key);
        s.processed.insert(key);
        let mut ida = s.boxes[a].0;
        let mut idb = s.boxes[b].0;
        refresh(
            world,
            ida,
            &mut s.boxes,
            &mut s.grid,
            &mut s.dirty,
            &s.slot_of,
        );
        refresh(
            world,
            idb,
            &mut s.boxes,
            &mut s.grid,
            &mut s.dirty,
            &s.slot_of,
        );
        if !s.boxes[a].1.overlaps(&s.boxes[b].1) {
            continue;
        }
        let (mut oa, mut ob) = (s.box_object[a], s.box_object[b]);
        if oa == usize::MAX || ob == usize::MAX {
            continue;
        }
        // `FUN_00539bb4` takes instA from objA and instB from objB, with
        // objA being the lower object index in the pair table. It fires
        // A's event before B's, so bind self in that order.
        if oa > ob {
            std::mem::swap(&mut ida, &mut idb);
            std::mem::swap(&mut oa, &mut ob);
        }
        let allowed = world
            .collision_table
            .as_ref()
            .map(|table| table.allows(oa, ob))
            .unwrap_or(false);
        if !allowed {
            continue;
        }
        let a_alive = world.get_ref(ida).map(|i| i.alive).unwrap_or(false);
        let b_alive = world.get_ref(idb).map(|i| i.alive).unwrap_or(false);
        // `FUN_004ad1a0` re-tests both instances' alive flags on every pair,
        // so a banana destroyed by the first enemy's handler fails the test
        // for every later pair in the same frame: only the first enemy is
        // hit. The port used to bypass the precise test when either was dead
        // and dispatched anyway, so one banana damaged every enemy it
        // overlapped that frame. Pairs that were queued while both were
        // alive but died since are skipped here; a pair that passes this
        // test still dispatches both directions even if the first event
        // destroys one of them (`FUN_00539bb4` never re-checks between the
        // two `FUN_004b20b0` calls).
        if !a_alive || !b_alive || !world.collides(ida, idb) {
            continue;
        }
        if crate::debug::flags().coll_trace {
            let pa = world
                .get_ref(ida)
                .map(|i| (i.x, i.y, i.vspeed))
                .unwrap_or_default();
            let pb = world.get_ref(idb).map(|i| (i.x, i.y)).unwrap_or_default();
            eprintln!(
                "[COLL] pair {} obj{} {:?} vs {} obj{} {:?}",
                ida, oa, pa, idb, ob, pb
            );
        }
        s.pairs.push((ida, idb));
        // Only actors whose transform actually changed need their grid cells
        // and pairs recomputed. Most pairs do not move either actor.
        let state_of = |w: &World, id: i32| {
            w.get_ref(id).map(|i| {
                (
                    i.x,
                    i.y,
                    i.sprite_index,
                    i.image_index.floor() as i64,
                    i.object,
                )
            })
        };
        let before_a = state_of(world, ida);
        let before_b = state_of(world, idb);
        let solid = world.get_ref(ida).map(|i| i.solid).unwrap_or(false)
            || world.get_ref(idb).map(|i| i.solid).unwrap_or(false);
        if solid {
            world.revert_to_previous(ida);
            world.revert_to_previous(idb);
        }
        world.other_id = idb;
        dispatch_dead(world, ida, 4, ob as u32)?;
        world.other_id = 0;
        world.other_id = ida;
        dispatch_dead(world, idb, 4, oa as u32)?;
        world.other_id = 0;
        if !solid || !a_alive || !b_alive || !world.collides(ida, idb) {
            // fall through to the dirty-pair regeneration below
        } else {
            world.move_from_previous(ida);
            world.move_from_previous(idb);
            if world.collides(ida, idb) {
                world.revert_to_previous(ida);
                world.revert_to_previous(idb);
            }
        }
        if state_of(world, ida) != before_a {
            s.dirty.insert(ida);
        }
        if state_of(world, idb) != before_b {
            s.dirty.insert(idb);
        }
        s.moved.clear();
        s.moved.extend(s.dirty.iter().copied());
        for index in 0..s.moved.len() {
            let id = s.moved[index];
            let Some(slot) = refresh(
                world,
                id,
                &mut s.boxes,
                &mut s.grid,
                &mut s.dirty,
                &s.slot_of,
            ) else {
                continue;
            };
            cell_candidates(&s.grid, slot, &s.boxes, &mut s.seen, &mut s.candidates);
            for index in 0..s.candidates.len() {
                let other = s.candidates[index];
                let (lo, hi) = if other < slot {
                    (other, slot)
                } else {
                    (slot, other)
                };
                enqueue(
                    world,
                    &s.local_slot,
                    &s.boxes,
                    &s.box_object,
                    &mut s.pending,
                    &s.processed,
                    lo,
                    hi,
                );
            }
        }
    }
    let pairs = std::mem::take(&mut s.pairs);
    world.collision_scratch.replace(s);
    Ok(pairs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(left: f64, top: f64, right: f64, bottom: f64) -> Box2 {
        Box2 {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Kills: a grid that drops pairs whose boxes only touch at a cell
    /// boundary, or that reorders the brute-force helper's slot walk.
    #[test]
    fn the_grid_finds_exactly_the_pairs_the_brute_force_walk_finds() {
        let boxes = vec![
            (1, b(0.0, 0.0, 10.0, 10.0)),
            (2, b(10.0, 5.0, 20.0, 15.0)),  // touches box 1 at x=10
            (3, b(127.0, 0.0, 130.0, 4.0)), // straddles a cell boundary
            (4, b(128.0, 1.0, 140.0, 3.0)), // overlaps box 3, other cell
            (5, b(500.0, 500.0, 510.0, 510.0)),
            (6, b(-5.0, -5.0, 1.0, 1.0)), // negative cells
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
