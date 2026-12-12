//! Task 3: motion.

use gmrt::instance::Instance;
use gmrt::motion::{apply, pre_step};
use gmvm::value::Value;

#[test]
fn gravity_down_is_a_positive_vspeed() {
    let mut i = Instance::new(1, 0);
    i.gravity = 0.5;
    i.gravity_direction = 270.0; // down in y-down space
    pre_step(&mut i);
    assert!(
        i.hspeed.abs() < 1e-9,
        "no horizontal component: {}",
        i.hspeed
    );
    assert!((i.vspeed - 0.5).abs() < 1e-9, "{}", i.vspeed);
}

#[test]
fn gravity_along_a_diagonal_splits_between_the_axes() {
    let mut i = Instance::new(1, 0);
    i.gravity = 1.0;
    i.gravity_direction = 0.0; // right
    pre_step(&mut i);
    assert!((i.hspeed - 1.0).abs() < 1e-9);
    assert!(i.vspeed.abs() < 1e-9);
}

#[test]
fn friction_slows_without_reversing() {
    let mut i = Instance::new(1, 0);
    i.hspeed = 2.0;
    i.friction = 0.75;
    pre_step(&mut i);
    assert!((i.speed() - 1.25).abs() < 1e-9, "{}", i.speed());
    assert!(i.hspeed > 0.0, "friction must not flip the direction");

    i.friction = 100.0;
    pre_step(&mut i);
    assert_eq!(i.speed(), 0.0, "friction stops at zero");
    assert!(i.hspeed.abs() < 1e-9);
}

#[test]
fn apply_moves_by_the_speeds_and_leaves_the_previous_position_alone() {
    let mut i = Instance::new(1, 0);
    i.x = 10.0;
    i.y = 20.0;
    i.xprevious = 1.0;
    i.yprevious = 2.0;
    i.hspeed = 3.0;
    i.vspeed = -4.0;
    apply(&mut i);
    assert_eq!((i.x, i.y), (13.0, 16.0));
    assert_eq!(
        (i.xprevious, i.yprevious),
        (1.0, 2.0),
        "the snapshot is the caller's job"
    );
}

#[test]
fn an_instance_at_rest_stays_put() {
    let mut i = Instance::new(1, 0);
    pre_step(&mut i);
    apply(&mut i);
    assert_eq!((i.x, i.y), (0.0, 0.0));
}

#[test]
fn speed_and_direction_round_trip_through_motion() {
    let mut i = Instance::new(1, 0);
    i.set_speed_direction(5.0, 45.0);
    let (h, v) = (i.hspeed, i.vspeed);
    pre_step(&mut i);
    assert!(
        (i.hspeed - h).abs() < 1e-9,
        "no gravity, no friction, no change"
    );
    assert!((i.vspeed - v).abs() < 1e-9);
}

/// The runner's direction setter (`FUN_004ab23c`) stores the direction and
/// calls `FUN_004aafe0`, which derives `hspeed = cos(dir)*speed` and
/// `vspeed = -sin(dir)*speed` and snaps each component to the nearest
/// integer when it is within the inline 80-bit `0.0001` (`0x4ab0e4`). A
/// cardinal direction therefore leaves the other axis at exactly `+0.0`; the
/// trig residue is `3.06e-16`. The game compares these speeds in
/// `action_if`, so the residue must not survive.
#[test]
fn a_cardinal_direction_leaves_the_other_component_exactly_zero() {
    for dir in [0.0, 90.0, 180.0, 270.0] {
        let mut i = Instance::new(1, 0);
        i.set_speed_direction(5.0, dir);
        let across = if dir == 90.0 || dir == 270.0 {
            i.hspeed
        } else {
            i.vspeed
        };
        assert_eq!(across.to_bits(), 0.0f64.to_bits(), "direction {dir}");
    }
}

/// `FUN_004aade8` refreshes the stored direction and speed after a
/// component write: it snaps each to the nearest integer within the same
/// `0.0001`. `hspeed = 1e-6, vspeed = -5` is 89.9999886 degrees and a
/// 5.0000000000001 speed; the runner reads exactly 90 and 5.
#[test]
fn a_component_write_snaps_direction_and_speed_to_the_integer() {
    let mut i = Instance::new(1, 0);
    assert!(i.set("hspeed", &Value::Real(1e-6)));
    assert!(i.set("vspeed", &Value::Real(-5.0)));
    assert_eq!(i.direction(), 90.0);
    assert_eq!(i.speed(), 5.0);
}

/// `FUN_004aade8` snaps the stored speed too: a `1e-6` horizontal speed
/// alone reads exactly 0, not `1e-6`.
#[test]
fn a_tiny_speed_reads_zero_by_the_runners_snap() {
    let mut i = Instance::new(1, 0);
    assert!(i.set("hspeed", &Value::Real(1e-6)));
    assert_eq!(i.speed().to_bits(), 0.0f64.to_bits());
}

/// The runner normalizes after the snap (`0x4aaf08` subtracts
/// `floor(direction/360)*360`): a heading 1e-5 short of a full turn snaps to
/// 360 and is then stored as 0. Normalizing before the snap answers 360.
#[test]
fn a_heading_that_snaps_full_turn_normalizes_to_zero() {
    let mut i = Instance::new(1, 0);
    assert!(i.set("hspeed", &Value::Real(5.0)));
    assert!(i.set("vspeed", &Value::Real(1e-6)));
    assert_eq!(i.direction(), 0.0);
}

/// The runner's motion pass reduces speed with friction first and only then
/// adds the gravity vector (`FUN_004ac034` then `FUN_004abfbc`). The other
/// order gives a different speed on diagonal gravity; this kills it.
#[test]
fn friction_runs_before_gravity() {
    let mut i = Instance::new(1, 0);
    i.hspeed = 10.0;
    i.friction = 5.0;
    i.gravity = 5.0;
    i.gravity_direction = 90.0; // up in y-down space
    pre_step(&mut i);
    assert!(
        (i.hspeed - 5.0).abs() < 1e-9,
        "friction first: hspeed {}, not 5.526",
        i.hspeed
    );
    assert!(
        (i.vspeed + 5.0).abs() < 1e-9,
        "then gravity: vspeed {}",
        i.vspeed
    );
}
