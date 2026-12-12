//! Object queries: action lists, of-object id lists, distances, sprite/mask of an instance.

use super::*;

impl World {
    /// The action lists for `(object, group, kind)`, resolved once and shared.
    /// Same lookup as [`crate::events::action_lists`], without copying the
    /// action tree on every call.
    pub fn action_lists(&self, object: usize, group: u32, kind: u32) -> CachedActionLists {
        let key = (object, group, kind);
        if let Some(hit) = self.action_lists_cache.borrow().get(&key) {
            return std::rc::Rc::clone(hit);
        }
        let resolved = crate::events::action_lists(self, object, group, kind)
            .into_iter()
            .map(|l| {
                let jumps = crate::events::block_jumps(&l);
                (std::rc::Rc::new(l), jumps)
            })
            .collect::<Vec<_>>();
        let cached = std::rc::Rc::new(resolved);
        self.action_lists_cache
            .borrow_mut()
            .insert(key, std::rc::Rc::clone(&cached));
        cached
    }

    /// Ids of every live instance of `object`, in creation order.
    pub fn of_object(&self, object: usize) -> Vec<i32> {
        // FUN_004e40f0's >= 100000 branch counts the one instance with that
        // id; object_matches works on object slots, so this branch belongs
        // here, not in a comparison of the slot with the id. `id_index` makes
        // it a direct lookup instead of a room scan.
        if object >= 100_000 {
            let id = object as i32;
            return match self.get_ref(id) {
                Some(inst) if inst.alive => vec![id],
                _ => Vec::new(),
            };
        }
        // The ancestor bucket already holds the answer in creation order;
        // only instances destroyed since the last rebuild have to be dropped.
        // This replaces a scan of every live instance plus a parent-chain walk
        // for each one.
        let Some(ids) = self.tree_ids.get(object) else {
            return Vec::new();
        };
        if !self.dead_records {
            return ids.clone();
        }
        let slots = self
            .tree_slots
            .get(object)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mut out = Vec::with_capacity(ids.len());
        for (&id, &slot) in ids.iter().zip(slots) {
            if let Some(inst) = self.instances.get(slot as usize) {
                if inst.id == id && inst.alive {
                    out.push(id);
                }
            }
        }
        out
    }

    /// First live id in `of_object(object)` without cloning the bucket.
    /// `Obj.field` reads and the view target ask only for that one id:
    /// cloning a 600-id bucket to keep element 0 was pure waste on every
    /// such read (NUB""s Step reads `Monkey.direction` and friends
    /// constantly). Same liveness rule as `of_object`.
    pub(crate) fn first_of_object(&self, object: usize) -> Option<i32> {
        if object >= 100_000 {
            let id = object as i32;
            return match self.get_ref(id) {
                Some(inst) if inst.alive => Some(id),
                _ => None,
            };
        }
        let ids = self.tree_ids.get(object)?;
        if !self.dead_records {
            return ids.first().copied();
        }
        let slots = self
            .tree_slots
            .get(object)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        for (&id, &slot) in ids.iter().zip(slots.iter()) {
            if let Some(inst) = self.instances.get(slot as usize) {
                if inst.id == id && inst.alive {
                    return Some(id);
                }
            }
        }
        None
    }

    /// `of_object` into a caller-owned buffer. The applies-to loops in
    /// `events` dispatch to every target while mutating the world (and can
    /// re-enter through a nested applies-to), so they take
    /// `dispatch_ids_scratch` out, fill it here, iterate by index, and put
    /// it back — the same pattern the frame phases use. A re-entrant fill
    /// finds the buffer already taken and simply allocates its own.
    pub(crate) fn of_object_into(&self, object: usize, out: &mut Vec<i32>) {
        out.clear();
        if object >= 100_000 {
            let id = object as i32;
            if let Some(inst) = self.get_ref(id) {
                if inst.alive {
                    out.push(id);
                }
            }
            return;
        }
        let Some(ids) = self.tree_ids.get(object) else {
            return;
        };
        if !self.dead_records {
            out.extend_from_slice(ids);
            return;
        }
        let slots = self
            .tree_slots
            .get(object)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        for (&id, &slot) in ids.iter().zip(slots) {
            if let Some(inst) = self.instances.get(slot as usize) {
                if inst.id == id && inst.alive {
                    out.push(id);
                }
            }
        }
    }

    /// `of_object(object).len()` without the clone. `instance_count` and
    /// `instance_number` ask only for the count, and they run inside hot
    /// Step events; copying the whole bucket to count it was pure waste.
    /// Mirrors `of_object` exactly: an id (>= 100000) counts 1 when alive,
    /// otherwise the live ids in the object's tree bucket.
    /// Minimum box-to-box distance from `caller` to any instance the query
    /// selects: `-3` all, `-2` the collision `other`, `>= 100000` that exact
    /// instance, otherwise the ancestor bucket for the object slot (the same
    /// set `object_matches` walked for). `None` where the runner's sentinel
    /// applies (no self box, or `-2` with no other): the caller prints -1.
    /// The bucket makes an object query cost O(bucket), not O(room):
    /// `boxes()` plus a `get_ref` hash lookup and a parent-chain walk per
    /// live instance made `distance_to_object(Monkey)` from 14 NotSolidjump
    /// steps cost ~35 µs each in a 620-instance room — measured ~0.5 ms of
    /// STEP per frame, the single largest Step cost in the cage room.
    pub fn min_distance_to(&self, caller: i32, object: i32) -> Option<f64> {
        let mine = self.bbox_of(caller)?;
        let gap = |b: &crate::collision::Box2| -> f64 {
            let dx = (b.left - mine.right).max(mine.left - b.right).max(0.0);
            let dy = (b.top - mine.bottom).max(mine.top - b.bottom).max(0.0);
            (dx * dx + dy * dy).sqrt()
        };
        if object == -2 {
            if self.other_id == 0 {
                // `FUN_0055b438` answers the same large sentinel for a null
                // `other` as for no matching instance; the caller's -1 is
                // reserved for a caller with no box of its own.
                return Some(f64::INFINITY);
            }
            if self.other_id == caller {
                return Some(f64::INFINITY);
            }
            return self.bbox_of(self.other_id).map(|b| gap(&b));
        }
        if object >= 100_000 {
            if object == caller {
                return Some(f64::INFINITY);
            }
            return match self.box_of(object).or_else(|| self.bbox_of(object)) {
                Some(b) => Some(gap(&b)),
                None => Some(f64::INFINITY),
            };
        }
        if object == -3 {
            let mut best = f64::INFINITY;
            for (other, b) in self.boxes().iter() {
                if *other == caller {
                    continue;
                }
                best = best.min(gap(b));
            }
            return Some(best);
        }
        if object < 0 {
            return Some(f64::INFINITY);
        }
        let mut best = f64::INFINITY;
        let Some(bucket) = self.tree_ids.get(object as usize) else {
            return Some(f64::INFINITY);
        };
        let slots = self
            .tree_slots
            .get(object as usize)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        for (&oid, &slot) in bucket.iter().zip(slots.iter()) {
            if oid == caller {
                continue;
            }
            if self.dead_records {
                match self.instances.get(slot as usize) {
                    Some(inst) if inst.id == oid && inst.alive => {}
                    _ => continue,
                }
            }
            if let Some(b) = self.box_of(oid).or_else(|| self.bbox_of(oid)) {
                best = best.min(gap(&b));
            }
        }
        Some(best)
    }

    /// Live instance count of `object` without collecting the ids.
    pub fn count_of_object(&self, object: usize) -> usize {
        if object >= 100_000 {
            return match self.get_ref(object as i32) {
                Some(inst) if inst.alive => 1,
                _ => 0,
            };
        }
        let Some(ids) = self.tree_ids.get(object) else {
            return 0;
        };
        if !self.dead_records {
            return ids.len();
        }
        let slots = self
            .tree_slots
            .get(object)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let mut n = 0;
        for (&id, &slot) in ids.iter().zip(slots) {
            if let Some(inst) = self.instances.get(slot as usize) {
                if inst.id == id && inst.alive {
                    n += 1;
                }
            }
        }
        n
    }

    /// Does an instance of `actual` answer a query for `wanted`? The runner
    /// files every instance under each object in its parent chain
    /// (`FUN_004ad930` walks `CObject+0x14`), so a query for a parent includes
    /// its children. `-3` is `all`, a concrete instance id (>= 100000) is
    /// exact, and any other negative object selects nothing.
    pub fn object_matches(&self, actual: usize, wanted: i32) -> bool {
        if wanted == -3 {
            return true;
        }
        if wanted < 0 {
            return false;
        }
        // Concrete instance ids are handled by `of_object`/the callers that
        // accept an id; this predicate only knows object slots.
        if wanted >= 100_000 {
            return false;
        }
        let mut o = actual as i32;
        let mut guard = 0;
        while guard < 64 {
            guard += 1;
            if o == wanted {
                return true;
            }
            match self.objects.get(o as usize) {
                Some(def) if def.parent >= 0 => o = def.parent,
                _ => return false,
            }
        }
        false
    }

    /// The current instance's sub-image, for `draw_sprite`'s -1.
    pub fn self_image_index(&self) -> f64 {
        self.get_ref(self.self_id)
            .map(|i| i.image_index)
            .unwrap_or(0.0)
    }

    /// The sprite index an instance draws with: its own object's, or the
    /// nearest ancestor's when the object has none.
    pub fn sprite_of(&self, inst: &Instance) -> i32 {
        // The instance's own `sprite_index` wins when it has one: the game sets
        // it for every facing and every attack. The object chain is the fallback,
        // which is what the runner does when the value is -1.
        if inst.sprite_index >= 0 {
            return inst.sprite_index;
        }
        let mut o = inst.object as i32;
        let mut guard = 0;
        while guard < 64 {
            guard += 1;
            let Some(def) = self.objects.get(o as usize) else {
                break;
            };
            if def.sprite >= 0 {
                return def.sprite;
            }
            if def.parent < 0 {
                break;
            }
            o = def.parent;
        }
        -1
    }

    /// The mask index an instance collides with (`mask_index`, falling back to
    /// the sprite).
    pub fn mask_of(&self, inst: &Instance) -> i32 {
        let object = inst.object;
        if let Some(def) = self.objects.get(object) {
            if def.mask >= 0 {
                return def.mask;
            }
        }
        self.sprite_of(inst)
    }

    /// The second half of the runner's solid response: re-apply one frame of
    /// motion from the saved previous position. `9bb4` does this after the
    /// Collision events, then tests again and falls back to a full reset.
    pub fn move_from_previous(&mut self, id: i32) {
        let (x, y) = match self.get_ref(id) {
            Some(inst) => (inst.xprevious + inst.hspeed, inst.yprevious + inst.vspeed),
            None => return,
        };
        if let Ok(mut inst) = self.get(id) {
            inst.x = x;
            inst.y = y;
        }
        self.invalidate_box(id);
    }

    /// The runner's `FUN_004abf7c`: put the instance back where it was before
    /// this frame's motion, then refresh the box cache the way the runner
    /// refreshes its bbox at +0xb8.
    pub fn revert_to_previous(&mut self, id: i32) {
        let (x, y) = match self.get_ref(id) {
            Some(inst) => (inst.xprevious, inst.yprevious),
            None => return,
        };
        if let Ok(mut inst) = self.get(id) {
            inst.x = x;
            inst.y = y;
        }
        self.invalidate_box(id);
    }
}
