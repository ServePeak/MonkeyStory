//! Alarms: the runner's `a7dc` phase (FUN_0053a7dc).
//!
//! The runner walks SLOT-OUTER: for each of the 12 alarm slots it takes the
//! event table's registered object list (only objects that actually have that
//! Alarm event — inherited from a parent counts), then each of that object's
//! instances in room order, decrementing and firing inline. An alarm set to 1
//! fires on the next frame, not this one; a fired alarm reads 0 until the next
//! frame's decrement retires it to -1.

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
            let Some(def) = self.objects.get(o) else { break };
            if def.actions_for(2, slot as u32).is_empty() {
                current = if def.parent >= 0 { Some(def.parent as usize) } else { None };
            } else {
                return true;
            }
        }
        false
    }
}

/// Count down and fire every instance's alarms, slot-outer, in the runner's
/// object-grouped order. Returns the alarms that fired.
pub fn phase(world: &mut World) -> Result<Vec<(i32, usize)>, Error> {
    let mut fired = Vec::new();
    for slot in 0..ALARM_COUNT {
        // The registered objects for this slot, ascending object id — the
        // event table's own order.
        let objects: Vec<usize> = (0..world.objects.len())
            .filter(|o| world.has_alarm_event(*o, slot))
            .collect();
        for object in objects {
            let ids: Vec<i32> = world
                .instances
                .iter()
                .filter(|i| i.alive && i.object == object)
                .map(|i| i.id)
                .collect();
            for id in ids {
                let Some(inst) = world.instances.iter_mut().find(|i| i.id == id) else {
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
                if inst.alarms[slot] == 0 {
                    fired.push((id, slot));
                    dispatch(world, id, 2, slot as u32)?;
                    if world.room_change.is_some() {
                        return Ok(fired);
                    }
                }
            }
        }
    }
    Ok(fired)
}
