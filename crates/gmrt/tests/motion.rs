//! Task 3: motion.

use gmrt::instance::Instance;
use gmrt::motion::{apply, pre_step};

#[test]
fn gravity_down_is_a_positive_vspeed() {
    let mut i = Instance::new(1, 0);
    i.gravity = 0.5;
    i.gravity_direction = 270.0; // down in y-down space
    pre_step(&mut i);
    assert!(i.hspeed.abs() < 1e-9, "no horizontal component: {}", i.hspeed);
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
    assert_eq!((i.xprevious, i.yprevious), (1.0, 2.0), "the snapshot is the caller's job");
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
    assert!((i.hspeed - h).abs() < 1e-9, "no gravity, no friction, no change");
    assert!((i.vspeed - v).abs() < 1e-9);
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
    assert!((i.hspeed - 5.0).abs() < 1e-9, "friction first: hspeed {}, not 5.526", i.hspeed);
    assert!((i.vspeed + 5.0).abs() < 1e-9, "then gravity: vspeed {}", i.vspeed);
}
