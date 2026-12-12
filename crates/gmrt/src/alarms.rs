//! Alarms: the runner's `a7dc` phase (FUN_0053a7dc).
//!
//! The runner walks SLOT-OUTER: for each of the 12 alarm slots it takes the
//! event table's registered object list (only objects that actually have that
//! Alarm event — inherited from a parent counts), then each of that object's
//! instances in room order, decrementing and firing inline. An alarm set to 1
//! fires on the next frame, not this one; a fired alarm reads 0 until the next
//! frame's decrement retires it to -1.
//!
//! The phase runs to completion even when an event asks for a room change:
//! `FUN_0053a7dc` never reads the room-state word between dispatches. The
//! frame spine checks it only after the whole phase (and skips the phases
//! that follow), so one alarm's warp does not cancel the remaining alarms —
//! the game's object 953 warps to Florinaarr from Alarm 0 and later slots
//! still run.

use crate::events::dispatch;
use crate::instance::ALARM_COUNT;
use crate::world::World;
use gmvm::error::Error;

impl World {
    /// Does this object (or any parent) have the Alarm event `slot`? The
    /// runner's registered-object list is built from the same event lookup.
    fn has_alarm_event(&self, object: usize, slot: usize) -> bool {
        let mut current = Some(object);
        let mut guard = 0;
        while let Some(o) = current {
            if guard > 64 {
                break;
            }
            guard += 1;
            let Some(def) = self.objects.get(o) else {
                break;
            };
            if !def
                .events
                .iter()
                .any(|e| e.group == 2 && e.kind as u32 == slot as u32)
            {
                current = if def.parent >= 0 {
                    Some(def.parent as usize)
                } else {
                    None
                };
            } else {
                return true;
            }
        }
        false
    }

    /// Fill `alarm_objects` from the object table. Objects never change during
    /// a room, so this is room-build work, not frame work.
    pub fn index_alarm_objects(&mut self) {
        let mut lists: Vec<Vec<usize>> = Vec::with_capacity(ALARM_COUNT);
        for slot in 0..ALARM_COUNT {
            lists.push(
                (0..self.objects.len())
                    .filter(|o| self.has_alarm_event(*o, slot))
                    .collect(),
            );
        }
        self.alarm_objects = lists;
    }
}

/// The runner stores alarm steps as a rounded integer: both the GML alarm
/// setter (`FUN_00524450`) and the DnD Set Alarm handler (`table_0054bcb4`)
/// round the evaluated real with `FUN_00403498` — x87 `ROUND` under Delphi's
/// control word, ties to even. `cooltime = 15-(spdboo/2.5)-(atk/20)` and
/// `Monkey.spdboo = banboost/2.5` are the game's real values, so truncation
/// fired a cooldown one step early whenever the fraction was at least .5.
pub fn steps(v: f64) -> i32 {
    v.round_ties_even() as i32
}

/// Count down and fire every instance's alarms, slot-outer, in the runner's
/// object-grouped order. Returns the alarms that fired.
pub fn phase(world: &mut World) -> Result<Vec<(i32, usize)>, Error> {
    if world.alarm_objects.len() != ALARM_COUNT {
        world.index_alarm_objects();
    }
    let mut fired = Vec::new();
    // One id buffer for the whole phase. Each object used to copy its instance
    // list into a fresh `Vec`; a room with many instances paid that per object
    // per alarm slot.
    let mut ids = std::mem::take(&mut world.dispatch_ids_scratch);
    for slot in 0..ALARM_COUNT {
        // The registered objects for this slot, ascending object id — the
        // event table's own order. Take the list out while its objects' events
        // mutate the world, then put it back: no per-frame allocation and no
        // rescan of the 957-object table.
        let objects = std::mem::take(&mut world.alarm_objects[slot]);
        for &object in &objects {
            ids.clear();
            ids.extend_from_slice(world.ids_of_object(object));
            for index in 0..ids.len() {
                let id = ids[index];
                // Decrement inside a scope so the MutInstance guard drops
                // (releasing the world borrow) before the dispatch below,
                // which mutates the world and may grow the instance vector.
                let fire = {
                    let Ok(mut inst) = world.get(id) else {
                        continue;
                    };
                    // An earlier alarm in this slot may have killed this instance
                    // (Kaioken's buff is destroyed by the player's death before its
                    // own alarm fires). The runner removes dead instances from the
                    // phase; dispatching to one is not an error in the game.
                    if !inst.alive {
                        continue;
                    }
                    if inst.alarms[slot] > -1 {
                        inst.alarms[slot] -= 1;
                    }
                    inst.alarms[slot] == 0
                };
                if fire {
                    fired.push((id, slot));
                    if let Err(e) = dispatch(world, id, 2, slot as u32) {
                        // Restore the taken lists before propagating: a
                        // dropped `alarm_objects[slot]` would silently
                        // disable that alarm slot for the rest of the room
                        // (the `len != ALARM_COUNT` rebuild cannot see it).
                        world.alarm_objects[slot] = objects;
                        world.dispatch_ids_scratch = ids;
                        return Err(e);
                    }
                }
            }
        }
        world.alarm_objects[slot] = objects;
    }
    world.dispatch_ids_scratch = ids;
    Ok(fired)
}
