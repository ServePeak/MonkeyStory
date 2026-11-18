//! Motion, in the runner's two halves.
//!
//! `FUN_0053e53c` snapshots each instance's previous position in the pre-step,
//! then runs Begin Step, input, Step and the motion loop. `FUN_004ac034` is
//! that loop: it applies friction, then gravity through `FUN_004abfbc`, and
//! finally the resulting `hspeed`/`vspeed` move `x`/`y`. Directions are degrees
//! in GameMaker's y-down space, so gravity down is 270 and positive `vspeed`
//! moves down.

use crate::instance::Instance;

/// Friction first, then gravity, both in the runner's motion pass after Step
/// (`FUN_004ac034` reduces the speed, then calls `FUN_004abfbc` with the
/// gravity vector). Doing gravity in the pre-step instead moved the Monkey a
/// whole event phase early, and doing gravity before friction changed the
/// resulting direction on diagonal gravity.
pub fn pre_step(inst: &mut Instance) {
    if inst.friction != 0.0 {
        let speed = inst.speed();
        if speed > 0.0 {
            // Friction reduces speed by its magnitude, stopping at zero.
            let new_speed = (speed - inst.friction.abs()).max(0.0);
            let direction = inst.direction();
            inst.set_speed_direction(new_speed, direction);
        }
    }
    if inst.gravity != 0.0 {
        let rad = inst.gravity_direction.to_radians();
        inst.hspeed += inst.gravity * rad.cos();
        inst.vspeed -= inst.gravity * rad.sin();
        inst.refresh_direction();
    }
    // Gravity along an axis adds gravity*cos(dir) to the perpendicular
    // component; for the axis directions cos is float noise (~1e-16), not
    // real motion. The runner's real speeds are never this small, so snap
    // negligible components to zero: direction() then reads 0 rather than
    // 180 (atan2(0, -ε)), and a landing move(direction) holds still instead
    // of sliding sideways.
    const NOISE: f64 = 1e-9;
    if inst.hspeed.abs() < NOISE {
        inst.hspeed = 0.0;
    }
    if inst.vspeed.abs() < NOISE {
        inst.vspeed = 0.0;
    }
}

/// Apply the horizontal and vertical speeds. `xprevious`/`yprevious` are taken
/// by the caller before this, which is what the runner's snapshot does.
pub fn apply(inst: &mut Instance) {
    inst.x += inst.hspeed;
    inst.y += inst.vspeed;
}
