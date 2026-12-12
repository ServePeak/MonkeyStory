//! Fidelity pass: the actions whose first implementation was an approximation.

use gmrt::world::{ObjectDef, SpriteInfo, World};
use gmvm::host::Host;

fn obj(name: &str) -> ObjectDef {
    ObjectDef {
        name: name.into(),
        parent: -1,
        sprite: 0,
        mask: -1,
        depth: 0.0,
        solid: false,
        visible: true,
        persistent: false,
        events: vec![].into(),
    }
}

fn world() -> World {
    let mut w = World::default();
    w.objects.push(obj("a"));
    w.objects.push(obj("b"));
    w.sprites.insert(
        0,
        SpriteInfo {
            width: 16.0,
            height: 16.0,
            xorigin: 8.0,
            yorigin: 8.0,
            masks: vec![],
            frames: 1,
        },
    );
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
    assert_eq!(
        w.call("action_if_object", &[gmvm::value::Value::Real(1.0)])
            .unwrap(),
        gmvm::value::Value::Real(0.0)
    );
    // Move it onto a: now it collides.
    w.get(b).unwrap().x = 8.0;
    w.get(b).unwrap().y = 8.0;
    assert!(w.object_colliding_with(a, 1));
    assert_eq!(
        w.call("action_if_object", &[gmvm::value::Value::Real(1.0)])
            .unwrap(),
        gmvm::value::Value::Real(1.0)
    );
}

#[test]
fn place_meeting_accepts_an_instance_id_as_well_as_an_object_index() {
    let mut w = world();
    let a = w.create(0);
    let b = w.create(1);
    w.get(b).unwrap().x = 8.0;
    w.get(b).unwrap().y = 8.0;
    assert!(w.meeting_at(a, 8.0, 8.0, 1), "object index");
    assert!(w.meeting_at(a, 8.0, 8.0, b), "instance id");
    let c = w.create(1);
    w.get(c).unwrap().x = 1000.0;
    w.get(c).unwrap().y = 1000.0;
    assert!(
        !w.meeting_at(a, 8.0, 8.0, c),
        "a different instance of the same object"
    );
}

/// Kills: matching collision queries by the exact object index. The runner
/// files every instance under each ancestor in `FUN_004ad930`, so asking for a
/// parent must see a child's mask; the old exact-index test missed it and the
/// Monkey's attacks against a parent monster never connected.
#[test]
fn a_parent_object_query_sees_a_child_instance() {
    let mut w = world();
    w.objects[1].parent = 0;
    let a = w.create(0);
    let child = w.create(1);
    w.get(child).unwrap().x = 8.0;
    w.get(child).unwrap().y = 8.0;
    assert!(
        w.meeting_at(a, 8.0, 8.0, 0),
        "the child answers for the parent"
    );
    w.self_id = a;
    assert_eq!(
        w.call("distance_to_object", &[gmvm::value::Value::Real(0.0)])
            .unwrap(),
        gmvm::value::Value::Real(0.0),
        "distance_to_object uses the same object table"
    );
    // The box gap is Euclidean: the child's box is 16 wide, so moving it to
    // x=40 leaves a (40-16)=24 gap on x. With a y gap of 10 the answer is
    // sqrt(24^2+10^2), not the Manhattan 34.
    w.get(child).unwrap().x = 40.0;
    w.get(child).unwrap().y = 34.0;
    let d = w
        .call("distance_to_object", &[gmvm::value::Value::Real(0.0)])
        .unwrap();
    let gmvm::value::Value::Real(d) = d else {
        panic!("distance is a real")
    };
    let a_box = w.bbox_of(a).unwrap();
    let c_box = w.bbox_of(child).unwrap();
    let dx = (c_box.left - a_box.right)
        .max(a_box.left - c_box.right)
        .max(0.0);
    let dy = (c_box.top - a_box.bottom)
        .max(a_box.top - c_box.bottom)
        .max(0.0);
    let want = (dx * dx + dy * dy).sqrt();
    assert!(
        (d - want).abs() < 1e-9,
        "Euclidean box gap {want}, got {d} (Manhattan would be {})",
        dx + dy
    );
    // A negative object other than all (-3) selects nothing, as the runner's
    // object-table lookup does.
    assert!(!w.meeting_at(a, 8.0, 8.0, -1));
}

#[test]
fn action_if_object_with_any_excludes_the_caller_itself() {
    let mut w = world();
    let a = w.create(0);
    w.self_id = a;
    assert!(
        !w.object_colliding_with(a, -3),
        "an instance does not collide with itself"
    );
    let b = w.create(1);
    w.get(b).unwrap().x = 8.0;
    w.get(b).unwrap().y = 8.0;
    assert!(w.object_colliding_with(a, -3));
}

/// The real drawer (`FUN_004033a8`, called by `table_00550634` at
/// `0x00550634`) advances the same LCG and scales the state by the static
/// double at `0x00589760`. The executable's `.data` stores that double as
/// exactly `2^-32` (bits `0x3df0000000000000`), and the state is loaded with
/// `fild qword` of a zero-extended 32-bit push, so bit 31 does not make it
/// negative. The builtin then multiplies by the GML argument (`0x550647`).
/// The expected bits below are the runner's exact doubles for products that
/// need at most 45 significant bits, so no x87 intermediate rounding can
/// change them. Kills a signed state, a `1/(2^32-1)` scale, and a drawer that
/// answers before advancing.
#[test]
fn the_real_drawer_is_the_runners_lcg_times_two_to_the_minus_32() {
    let cases: [(u32, u32, f64, u64); 4] = [
        // seed, state after one draw, range, the runner's stored f64 bits
        (0x8000_0000, 0x8000_0001, 1.0, 0x3fe0_0000_0020_0000),
        (1, 0x0808_8406, 1.0, 0x3fa0_1108_0c00_0000),
        (0x8000_0000, 0x8000_0001, 0.5, 0x3fd0_0000_0020_0000),
        (1, 0x0808_8406, 7036.0, 0x406b_9941_929d_0000),
    ];
    for (seed, after, range, want_bits) in cases {
        let mut w = World::default();
        w.rng = seed;
        let got = w.random_real(range);
        assert_eq!(w.rng, after, "seed {seed:#x}: exactly one advance");
        assert_eq!(
            got.to_bits(),
            want_bits,
            "seed {seed:#x} range {range}: got {got:?}"
        );
    }
    // `random(0)` still draws: the builtin calls the drawer before the
    // argument multiply, so the state moves and the result is +0.
    let mut w = World::default();
    w.rng = 1;
    assert_eq!(w.random_real(0.0).to_bits(), 0.0f64.to_bits());
    assert_eq!(w.rng, 0x0808_8406);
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
