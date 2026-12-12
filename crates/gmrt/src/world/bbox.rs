//! Bounding-box computation and its per-frame cache, plus memoised event queries.

use super::*;

impl World {
    /// The bounding box of a live instance, when it has a sprite. A miss
    /// is computed once and memoised in `box_by_id` (until the next
    /// invalidation), so the hundreds of per-frame probes against one
    /// instance are hash hits instead of recomputed mask edges.
    pub fn bbox_of(&self, id: i32) -> Option<crate::collision::Box2> {
        if let Some(b) = self.box_by_id.borrow().get(&id).copied() {
            return Some(b);
        }
        let b = {
            let inst = self.get_ref(id)?;
            if !inst.alive {
                return None;
            }
            self.bbox_of_inst(inst)
        }?;
        self.box_by_id.borrow_mut().insert(id, b);
        Some(b)
    }

    /// The same box for an instance already in hand. The collision probes walk
    /// every live instance on every call; resolving each id through `get_ref`
    /// made that loop quadratic in the cage's 600+ instances and was a large
    /// part of the frame time once the precise mask tests replaced the boxes.
    fn bbox_of_inst(&self, inst: &Instance) -> Option<crate::collision::Box2> {
        self.mask_box_at(inst, inst.x, inst.y)
    }

    /// The instance's mask box when its origin is at `(x, y)`. The broad phase
    /// is the MASK's bbox, not the sprite's full rectangle: a teleporter's
    /// trigger is a 14-pixel strip at the bottom of a 136-pixel sprite, and the
    /// runner's `FUN_004aa958` builds +0xb8..+0xc4 from mask+0x10..+0x1c. Using
    /// the sprite rectangle here made every masked trigger (teleporters, hit
    /// boxes, some enemies) collide in the wrong place.
    pub(super) fn mask_box_at(
        &self,
        inst: &Instance,
        x: f64,
        y: f64,
    ) -> Option<crate::collision::Box2> {
        let sprite = self.mask_of(inst);
        let info = self.sprites.get(&sprite)?;
        let xs = inst.image_xscale;
        let ys = inst.image_yscale;
        if xs == 0.0 || ys == 0.0 {
            return None;
        }
        // FUN_004aa958 rounds every edge through FUN_00403498 (x87
        // round-to-nearest-even) after adding the +1 on right/bottom. The box
        // is the broad phase, so a fractional speed (gravity, a 0.5 step)
        // must not leave it half a pixel off.
        let edge = |v: f64| v.round_ties_even();
        let Some(mask) = self.mask_for(inst, info) else {
            let w = info.width * xs.abs();
            let h = info.height * ys.abs();
            let b = crate::collision::bbox(x, y, w, h, info.xorigin * xs, info.yorigin * ys);
            return Some(crate::collision::Box2 {
                left: edge(b.left),
                top: edge(b.top),
                right: edge(b.right),
                bottom: edge(b.bottom),
            });
        };
        // A mask's bbox is in sprite coordinates, but the instance is placed at
        // its origin. FUN_004aa958 subtracts the sprite origin (+0xc/+0x10)
        // before rounding the edges. Omitting it shifted every real masked
        // object by its origin: ropes (origin 3,16) ended 16px too soon, and
        // projectiles/actors collided at the wrong place.
        let (ox, oy) = (info.xorigin * xs, info.yorigin * ys);
        let (mut left, mut right) = ((mask.left * xs) - ox, ((mask.right + 1.0) * xs) - ox);
        let (mut top, mut bottom) = ((mask.top * ys) - oy, ((mask.bottom + 1.0) * ys) - oy);
        if left > right {
            std::mem::swap(&mut left, &mut right);
        }
        if top > bottom {
            std::mem::swap(&mut top, &mut bottom);
        }
        Some(crate::collision::Box2 {
            left: edge(x + left),
            top: edge(y + top),
            right: edge(x + right),
            bottom: edge(y + bottom),
        })
    }

    /// Builtin fields a cached box depends on (position, sprite, scale,
    /// frame). Writing any other variable — the overwhelming majority of
    /// GML assignments — cannot change a mask box, so the per-frame cache
    /// survives it instead of being dropped on every write.
    pub(super) fn box_affecting(name: &str) -> bool {
        matches!(
            name,
            "x" | "y" | "sprite_index" | "image_xscale" | "image_yscale" | "image_index"
        )
    }

    /// Drop only the named instance's cached box. A create, a destroy, or a
    /// box-affecting write to one instance used to drop the whole room's box
    /// cache, so in the cage (hundreds of creates/destroys a frame) the next
    /// `boxes()` recomputed every live box over and over. The shared `boxes()`
    /// vector is dropped too, because a caller holding it would read a stale
    /// entry for this id; its capacity survives for the rebuild. The other
    /// ids' entries stay in `box_by_id`, which the rebuild reuses instead of
    /// recomputing them.
    pub(super) fn invalidate_box(&self, id: i32) {
        self.box_by_id.borrow_mut().remove(&id);
        if let Some(rc) = self.boxes_cache.borrow_mut().take() {
            if let Ok(vec) = std::rc::Rc::try_unwrap(rc) {
                *self.boxes_scratch.borrow_mut() = vec;
            }
        }
    }

    /// Drop the frame's box cache and its id lookup together. For the
    /// wholesale moves that touch most instances at once (the motion pass,
    /// a purge/compaction, a load): per-instance removal would cost more
    /// than the full clear there.
    pub(super) fn invalidate_box_cache(&self) {
        if let Some(rc) = self.boxes_cache.borrow_mut().take() {
            if let Ok(vec) = std::rc::Rc::try_unwrap(rc) {
                *self.boxes_scratch.borrow_mut() = vec;
            }
        }
        self.box_by_id.borrow_mut().clear();
    }

    /// Every live instance that has a bounding box, in slot order.
    pub fn boxes(&self) -> std::rc::Rc<Vec<(i32, crate::collision::Box2)>> {
        // The cache is per frame: invalidated whenever the world's own state
        // changes through the mutators below, and rebuilt lazily here.
        if let Some(cached) = self.boxes_cache.borrow().as_ref() {
            return std::rc::Rc::clone(cached);
        }
        // The capacity retained by `invalidate_box_cache`. A new `Vec` (and a
        // new `Rc`) every frame was one allocation per rebuild.
        let mut out = std::mem::take(&mut *self.boxes_scratch.borrow_mut());
        out.clear();
        // Entries a per-instance invalidation left behind are hits here, so
        // a rebuild after one create/destroy recomputes only the boxes that
        // actually changed instead of the whole room's.
        for inst in self.live() {
            if let Some(b) = self.bbox_of(inst.id) {
                out.push((inst.id, b));
            }
        }
        let boxed = std::rc::Rc::new(out);
        self.boxes_cache
            .borrow_mut()
            .replace(std::rc::Rc::clone(&boxed));
        boxed
    }

    /// The cached box of one instance, when `boxes()` has filled the cache.
    /// Saves the linear scan that every distance query used to do over the
    /// whole box vector to find its own entry.
    pub fn box_of(&self, id: i32) -> Option<crate::collision::Box2> {
        self.box_by_id.borrow().get(&id).copied()
    }

    /// Drop the per-frame bbox cache. Anything that moves instances outside
    /// the world's own mutators (the frame's motion pass) must call this, or
    /// the collision phase pairs against stale positions — a frame late,
    /// which strands a mover inside the solid it should have landed on.
    /// Drop the resolved action-list cache. The game never edits an object's
    /// events after boot, so a world's cache is valid for its lifetime; only
    /// tests that build a definition and then change it between dispatches
    /// need to refresh it.
    /// Memoised `events::has_actions`: the parent-chain event scan was
    /// repeated for every visible instance of an object on every Draw.
    pub fn has_actions_cached(&self, object: usize, group: u32, kind: u32) -> bool {
        let key = (object, group, kind);
        if let Some(v) = self.has_actions_cache.borrow().get(&key) {
            return *v;
        }
        let v = crate::events::has_actions(self, object, group, kind);
        self.has_actions_cache.borrow_mut().insert(key, v);
        v
    }

    /// The objects (ascending) that run `(group, kind)` in a Step-family
    /// phase: those with an own or inherited event for it. Memoised on the
    /// world — a phase used to probe `has_actions_cached` for all 957
    /// objects (a hash lookup each) every frame.
    pub fn phase_objects(&self, group: u32, kind: u32) -> std::rc::Rc<Vec<usize>> {
        let key = (group, kind);
        if let Some(v) = self.phase_objects_cache.borrow().get(&key) {
            return std::rc::Rc::clone(v);
        }
        let mut objects = Vec::new();
        for object in 0..self.objects.len() {
            if self.has_actions_cached(object, group, kind) {
                objects.push(object);
            }
        }
        let objects = std::rc::Rc::new(objects);
        self.phase_objects_cache
            .borrow_mut()
            .insert(key, std::rc::Rc::clone(&objects));
        objects
    }

    /// Drop the memoised action-list and phase-object caches.
    pub fn clear_action_lists(&self) {
        self.action_lists_cache.borrow_mut().clear();
        self.has_actions_cache.borrow_mut().clear();
        self.phase_objects_cache.borrow_mut().clear();
    }

    /// Drop every cached bounding box; the next query recomputes.
    pub fn invalidate_boxes(&self) {
        self.invalidate_box_cache();
    }
}
