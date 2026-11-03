//! Fidelity pass: the actions whose first implementation was an approximation.

use gmrt::world::{ObjectDef, SpriteInfo, World};
use gmvm::host::Host;

fn obj(name: &str) -> ObjectDef {
    ObjectDef { name: name.into(), parent: -1, sprite: 0, mask: -1, depth: 0.0, solid: false, visible: true, persistent: false, events: vec![] }
}

fn world() -> World {
    let mut w = World::default();
    w.objects.push(obj("a"));
    w.objects.push(obj("b"));
    w.sprites.insert(0, SpriteInfo { width: 16.0, height: 16.0, xorigin: 8.0, yorigin: 8.0, masks: vec![], frames: 1 });
    w
}

#[test]
fn action_if_object_requires_an_actual_collision() {
    let mut w = world();
    let a = w.create(0);
    let b = w.create(1);
    w.self_id = a;
    // b is far away: no collision, so the answer is 0 even though it exists.
    w.get(b).unwrap().x = 1000.0;
    assert!(!w.object_colliding_with(a, 1), "presence is not enough");
    assert_eq!(w.call("action_if_object", &[gmvm::value::Value::Real(1.0)]).unwrap(), gmvm::value::Value::Real(0.0));
    // Move it onto a: now it collides.
    w.get(b).unwrap().x = 8.0;
    w.get(b).unwrap().y = 8.0;
    assert!(w.object_colliding_with(a, 1));
    assert_eq!(w.call("action_if_object", &[gmvm::value::Value::Real(1.0)]).unwrap(), gmvm::value::Value::Real(1.0));
}

#[test]
fn action_if_object_with_any_excludes_the_caller_itself() {
    let mut w = world();
    let a = w.create(0);
    w.self_id = a;
    assert!(!w.object_colliding_with(a, -3), "an instance does not collide with itself");
    let b = w.create(1);
    w.get(b).unwrap().x = 8.0;
    w.get(b).unwrap().y = 8.0;
    assert!(w.object_colliding_with(a, -3));
}

#[test]
fn the_lcg_is_the_runners_own_sequence() {
    // state = state * 0x8088405 + 1, result = (range * state) >> 32.
    let mut w = World::default();
    let first = w.random(1000);
    let mut expected = 0u32.wrapping_mul(0x8088405).wrapping_add(1);
    let want = ((1000u64 * expected as u64) >> 32) as u32;
    assert_eq!(first, want);
    let second = w.random(1000);
    expected = expected.wrapping_mul(0x8088405).wrapping_add(1);
    let want = ((1000u64 * expected as u64) >> 32) as u32;
    assert_eq!(second, want);
    // Deterministic from the seed: a second world gives the same sequence.
    let mut w2 = World::default();
    assert_eq!(w2.random(1000), first);
}
