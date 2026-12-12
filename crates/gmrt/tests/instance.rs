//! Task 1: the instance and its runner variables.

use gmrt::instance::{Instance, ALARM_COUNT};
use gmvm::value::Value;

fn r(v: f64) -> Value {
    Value::Real(v)
}

#[test]
fn a_fresh_instance_has_the_runner_defaults() {
    let i = Instance::new(100000, 0);
    assert_eq!(i.x, 0.0);
    assert_eq!(i.y, 0.0);
    assert_eq!(i.image_speed, 1.0);
    assert!(i.alive);
    assert!(i.visible);
    assert_eq!(ALARM_COUNT, 12);
    assert!(i.alarms.iter().all(|a| *a == -1), "alarms start unarmed");
}

#[test]
fn speed_and_direction_agree_with_hspeed_and_vspeed() {
    let mut i = Instance::new(1, 0);
    i.set_speed_direction(4.0, 0.0);
    assert!((i.hspeed - 4.0).abs() < 1e-9);
    assert!(i.vspeed.abs() < 1e-9);
    assert!((i.speed() - 4.0).abs() < 1e-9);
    assert!((i.direction() - 0.0).abs() < 1e-9);

    // 90 degrees is up in GameMaker's y-down space, so vspeed is negative.
    i.set_speed_direction(2.0, 90.0);
    assert!(i.hspeed.abs() < 1e-9);
    assert!((i.vspeed + 2.0).abs() < 1e-9);
    assert!((i.direction() - 90.0).abs() < 1e-9);
}

#[test]
fn the_accessor_names_the_runner_uses_all_resolve() {
    let mut i = Instance::new(7, 3);
    for (name, _) in [
        ("x", 1.5),
        ("y", 2.5),
        ("hspeed", 0.5),
        ("vspeed", -0.5),
        ("image_index", 2.0),
        ("image_speed", 0.25),
        ("depth", -100.0),
    ] {
        assert!(i.get(name).is_some(), "{name} should read");
    }
    assert!(i.set("x", &r(10.0)));
    assert_eq!(i.x, 10.0);
    assert!(i.set("depth", &r(-5.0)));
    assert_eq!(i.depth, -5.0);
    assert_eq!(i.get("id"), Some(r(7.0)));
    assert_eq!(i.get("object_index"), Some(r(3.0)));
    assert!(!i.set("no_such_field", &r(1.0)));
    assert!(i.get("no_such_field").is_none());
}

#[test]
fn alarms_are_twelve_and_out_of_range_is_refused() {
    let mut i = Instance::new(1, 0);
    assert!(i.set_alarm(0, 5));
    assert_eq!(i.alarm(0), Some(5));
    assert!(i.set_alarm(11, 3));
    assert_eq!(i.alarm(11), Some(3));
    assert!(!i.set_alarm(12, 1), "the runner clamps to 0..11");
    assert_eq!(i.alarm(12), None);
}

#[test]
fn a_string_where_a_number_belongs_does_not_write() {
    let mut i = Instance::new(1, 0);
    assert!(!i.set("x", &Value::Str("nope".into())));
    assert_eq!(i.x, 0.0);
}
