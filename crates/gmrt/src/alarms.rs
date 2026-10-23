//! Alarms: the runner's `a7dc` phase.
//!
//! Each armed alarm counts down by one per frame and fires when it reaches zero,
//! clearing itself to -1. An alarm set to 1 therefore fires on the next frame,
//! not this one.

use crate::events::dispatch;
use crate::instance::ALARM_COUNT;
use crate::world::World;
use gmvm::error::Error;

/// Count down and fire every instance's alarms. Returns the alarms that fired.
pub fn phase(world: &mut World) -> Result<Vec<(i32, usize)>, Error> {
    let ids: Vec<i32> = world.live().map(|i| i.id).collect();
    let mut fired = Vec::new();
    for id in ids {
        for slot in 0..ALARM_COUNT {
            let Some(inst) = world.instances.iter_mut().find(|i| i.id == id) else {
                continue;
            };
            if inst.alarms[slot] > 0 {
                inst.alarms[slot] -= 1;
                if inst.alarms[slot] == 0 {
                    fired.push((id, slot));
                    inst.alarms[slot] = -1;
                }
            }
        }
    }
    for (id, slot) in &fired {
        // An instance may have been destroyed by an earlier alarm this frame.
        if world.get_ref(*id).is_none() {
            continue;
        }
        dispatch(world, *id, 2, *slot as u32)?;
    }
    Ok(fired)
}
