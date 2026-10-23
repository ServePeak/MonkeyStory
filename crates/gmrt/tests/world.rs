//! Task 2: the world, ids and the GML host.

use gmrt::world::{ObjectDef, World};
use gmvm::error::Error;
use gmvm::host::{Host, Who};
use gmvm::value::Value;

fn r(v: f64) -> Value {
    Value::Real(v)
}

fn object(name: &str, parent: i32) -> ObjectDef {
    ObjectDef { name: name.into(), parent, sprite: -1, mask: -1, depth: 0.0, solid: false, visible: true, persistent: false, events: vec![] }
}

fn world() -> World {
    let mut w = World::default();
    w.objects.push(object("Monkey", -1));
    w.objects.push(object("BabyMonkey", 0));
    w.objects.push(object("Slime", -1));
    w
}

#[test]
fn ids_are_unique_and_start_at_100000() {
    let mut w = world();
    let a = w.create(0);
    let b = w.create(0);
    assert_eq!(a, 100_000);
    assert_eq!(b, 100_001);
    w.destroy(a);
    let c = w.create(0);
    assert_eq!(c, 100_002, "the runner never reuses an id");
    assert_eq!(w.count(), 2);
}

#[test]
fn a_destroyed_instance_leaves_the_lists() {
    let mut w = world();
    let a = w.create(0);
    let b = w.create(2);
    w.destroy(a);
    assert!(matches!(w.get(a), Err(Error::Message(_))));
    assert_eq!(w.live().count(), 1);
    assert_eq!(w.of_object(0), Vec::<i32>::new());
    assert_eq!(w.of_object(2), vec![b]);
}

#[test]
fn the_host_reads_and_writes_instance_fields() {
    let mut w = world();
    let id = w.create(0);
    w.self_id = id;
    w.instance_set(Who::Self_, "x", None, r(42.0)).unwrap();
    assert_eq!(w.instance_get(Who::Self_, "x", None).unwrap(), Some(r(42.0)));
    assert_eq!(w.instance_get(Who::Self_, "id", None).unwrap(), Some(r(100_000.0)));
    assert_eq!(w.instance_get(Who::Self_, "object_index", None).unwrap(), Some(r(0.0)));
}

#[test]
fn a_user_variable_reads_zero_until_written() {
    let mut w = world();
    let id = w.create(0);
    w.self_id = id;
    assert_eq!(w.instance_get(Who::Self_, "hp", None).unwrap(), Some(r(0.0)));
    w.instance_set(Who::Self_, "hp", None, r(5.0)).unwrap();
    assert_eq!(w.instance_get(Who::Self_, "hp", None).unwrap(), Some(r(5.0)));
}

#[test]
fn alarms_are_reachable_by_subscript() {
    let mut w = world();
    let id = w.create(0);
    w.self_id = id;
    w.instance_set(Who::Self_, "alarm", Some(3), r(7.0)).unwrap();
    assert_eq!(w.instance_get(Who::Self_, "alarm", Some(3)).unwrap(), Some(r(7.0)));
    assert_eq!(w.instance_get(Who::Self_, "alarm", Some(12)).unwrap(), None, "out of range");
}

#[test]
fn with_an_object_selects_descendants_too() {
    let mut w = world();
    let m = w.create(0);
    let baby = w.create(1);
    let s = w.create(2);
    assert_eq!(w.of_object(0), vec![m, baby], "a child instance answers for its parent");
    assert_eq!(w.of_object(2), vec![s]);
}

#[test]
fn with_can_be_entered_and_left() {
    let mut w = world();
    let a = w.create(0);
    let b = w.create(2);
    w.self_id = a;
    w.enter_instance(b);
    assert_eq!(w.self_id, b);
    assert_eq!(w.other_id, a);
    w.leave_instance();
    assert_eq!(w.self_id, a);
}

#[test]
fn object_accessors_read_the_first_instance() {
    let mut w = world();
    let id = w.create(0);
    w.get(id).unwrap().x = 7.0;
    assert_eq!(w.object_get("Monkey", "x", None).unwrap(), r(7.0));
    assert!(w.object_get("NoSuchObject", "x", None).is_err());
}
