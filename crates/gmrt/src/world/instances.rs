//! Instance access: id lookup, destroy/purge, persistence handover, live iteration.

use super::*;

impl World {
    /// The slot of an id, with a fast path for `self_id`: dozens of
    /// `get_ref(self_id)` calls per event used to hash-lookup the same id.
    /// The cached slot is validated by id, so a stale entry (after a purge
    /// compaction) falls back to the hash index and refreshes itself.
    fn slot_of(&self, id: i32) -> Option<usize> {
        if id == self.self_id {
            if let Some(slot) = self.self_slot.get() {
                if self.instances.get(slot).map(|i| i.id) == Some(id) {
                    return Some(slot);
                }
            }
            let slot = self.id_index.get(&id).copied()?;
            self.self_slot.set(Some(slot));
            return Some(slot);
        }
        self.id_index.get(&id).copied()
    }

    /// Mutable borrow of one instance (see `MutInstance` for the cache
    /// contract); errors when `id` names no live instance.
    pub fn get(&mut self, id: i32) -> Result<MutInstance<'_>, Error> {
        // The box cache is no longer dropped here (pass 14): the returned
        // guard snapshots the box-affecting fields and invalidates on drop
        // only if the caller changed one. Callers that move an instance
        // through `get` keep the old correctness; callers that only touch
        // hspeed/vspeed/alarms/vars — most of them — stop nuking the cache.
        let slot = self.slot_of(id).ok_or(Error::Message("no such instance"))?;
        // Snapshot the box fields before building the guard: the guard
        // re-reads them through `slot` on drop, so no live `&mut Instance`
        // may alias the `*mut World` it stores.
        let snap = {
            let inst = self
                .instances
                .get(slot)
                .ok_or(Error::Message("no such instance"))?;
            // The index can be one behind a freshly destroyed record until the
            // frame's purge; only the dead self stays addressable during an event.
            if inst.id != id || (!inst.alive && !(self.event_depth > 0 && id == self.self_id)) {
                return Err(Error::Message("no such instance"));
            }
            (
                inst.x,
                inst.y,
                inst.sprite_index,
                inst.image_xscale,
                inst.image_yscale,
                inst.image_index,
            )
        };
        Ok(MutInstance {
            world: self as *mut World,
            slot,
            id,
            snap,
            _borrow: std::marker::PhantomData,
        })
    }

    /// Shared borrow of one live instance, if it exists.
    pub fn get_ref(&self, id: i32) -> Option<&Instance> {
        let slot = self.slot_of(id)?;
        let inst = self.instances.get(slot)?;
        if inst.id != id || (!inst.alive && !(self.event_depth > 0 && id == self.self_id)) {
            return None;
        }
        Some(inst)
    }

    /// Destroy: the runner marks the instance dead. The memory (and therefore
    /// its position/variables) stays valid until the frame's action list has
    /// finished, which is what lets a death chain create its loot relative to
    /// the corpse even after `action_kill_object`. `purge_dead` drops those
    /// records at the end of the frame, so lookups and draws never see them.
    pub fn destroy(&mut self, id: i32) {
        self.invalidate_box(id);
        if let Some(slot) = self.id_index.get(&id).copied() {
            if let Some(inst) = self.instances.get_mut(slot) {
                if inst.id == id {
                    inst.alive = false;
                    self.dead_records = true;
                }
            }
        }
    }

    /// Drop the dead records `destroy` kept for the rest of the current frame.
    ///
    /// The index entries go immediately, so a lookup never resolves a dead id;
    /// the records themselves stay as tombstones until a quarter of the vector
    /// is dead. Compacting (and rebuilding the index) on every frame with a
    /// death re-inserted every surviving id in a combat room.
    pub fn purge_dead(&mut self) {
        let mut dead = 0usize;
        for inst in &self.instances {
            if !inst.alive {
                self.id_index.remove(&inst.id);
                dead += 1;
            }
        }
        if dead == 0 {
            return;
        }
        // `destroy` already removed each dead id's box; only a compaction
        // (which renumbers nothing but drops the tombstones) needs the
        // wholesale clear, because it rebuilds the slot layout.
        if dead * 4 >= self.instances.len() {
            self.invalidate_box_cache();
            self.instances.retain(|i| i.alive);
            self.rebuild_id_index();
            // Every dead record is gone, so the filter can be skipped again.
            self.dead_records = false;
        }
    }

    /// The object slot and creation slot of an id, in O(1).
    pub fn object_and_slot(&self, id: i32) -> Option<(usize, usize)> {
        let slot = self.slot_of(id)?;
        self.instances.get(slot).map(|i| (i.object, slot))
    }

    /// The ids of instances of one object, in creation order, as of the last
    /// mutation. Event phases filter out ones destroyed mid-phase themselves.
    pub fn ids_of_object(&self, object: usize) -> &[i32] {
        self.object_ids
            .get(object)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Live instances in creation order (the runner's slot order).
    /// Take the persistent instances out of the world, for the next room.
    pub fn take_persistent(&mut self) -> Vec<Instance> {
        let (persistent, rest): (Vec<Instance>, Vec<Instance>) = self
            .instances
            .drain(..)
            .partition(|i| i.persistent && i.alive);
        self.invalidate_box_cache();
        self.instances = rest;
        self.rebuild_id_index();
        persistent
    }

    /// Re-attach persistent instances the previous room carried over.
    pub fn restore_persistent(&mut self, carried: Vec<Instance>) {
        self.invalidate_box_cache();
        for mut inst in carried {
            inst.alive = true;
            // The id counter is game-wide in the runner, not per room. A fresh
            // World starts at 100001 again, so without this a carried
            // persistent instance and the next room's first newborn would share
            // an id; get_ref then resolves the stale one and the newborn is
            // unreachable.
            self.next_id = self.next_id.max(inst.id.saturating_add(1));
            self.restored.insert(inst.id);
            self.instances.push(inst);
        }
        self.rebuild_id_index();
    }

    /// Take the carried-in ids for this room's Create pass. The runner runs
    /// Create only for instances whose +0x108 flag is clear; persistent
    /// instances carried in already had theirs.
    pub fn take_restored(&mut self) -> std::collections::BTreeSet<i32> {
        std::mem::take(&mut self.restored)
    }

    /// Every live instance, in storage order.
    pub fn live(&self) -> impl Iterator<Item = &Instance> {
        self.instances.iter().filter(|i| i.alive)
    }

    /// Number of live instances.
    pub fn count(&self) -> usize {
        self.instances.iter().filter(|i| i.alive).count()
    }

    /// Take the audio backend out, for a caller that is about to build the next
    /// room's world and wants the same player to keep going.
    pub fn audio_for_handover(&mut self) -> Box<dyn crate::audio::Backend> {
        std::mem::replace(
            &mut self.audio,
            Box::new(gmsnd::backend::NullBackend::new()),
        )
    }
}
