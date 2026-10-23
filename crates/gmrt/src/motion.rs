//! Motion, in the runner's two halves.
//!
//! `FUN_004ab3e8` runs once per instance in the pre-step: it turns gravity and
//! friction into `hspeed`/`vspeed`. `FUN_004ac034` runs in the draw phase and
//! applies the result to `x`/`y`. Directions are degrees in GameMaker's y-down
//! space, so gravity down is 270 and positive `vspeed` moves down.

use crate::instance::Instance;

/// Gravity along `gravity_direction`, then friction slowing `speed` without
/// reversing it.
pub fn pre_step(inst: &mut Instance) {
    if inst.gravity != 0.0 {
        let rad = inst.gravity_direction.to_radians();
        inst.hspeed += inst.gravity * rad.cos();
        inst.vspeed -= inst.gravity * rad.sin();
    }
    if inst.friction != 0.0 {
        let speed = inst.speed();
        if speed > 0.0 {
            // Friction reduces speed by its magnitude, stopping at zero.
            let new_speed = (speed - inst.friction.abs()).max(0.0);
            let direction = inst.direction();
            inst.set_speed_direction(new_speed, direction);
        }
    }
}

/// Apply the horizontal and vertical speeds. `xprevious`/`yprevious` are taken
/// by the caller before this, which is what the runner's snapshot does.
pub fn apply(inst: &mut Instance) {
    inst.x += inst.hspeed;
    inst.y += inst.vspeed;
}
