//! The drag-and-drop comparison op table, pinned to the runner's decompiled
//! switch (G2 of docs/parity-plan.md): a condition's op code selects the
//! comparison, and each code is exercised with operands that distinguish it
//! from every neighbor.
//!
//! Provenance:
//! - `action_if_number` — FUN_0054c7e0: op 1 `count < value`, op 2
//!   `value < count`, anything else equality. Op 2 is exercised by Banana's
//!   Create, which only consumes an Ilban upgrade when an Ilbanstatus
//!   instance exists (count > 0).
//! - `action_if_variable` — the compare used by its 3-arg record, op table
//!   0 =, 1 <, 2 >.

use gmrt::draw::Op;
use gmrt::world::World;
use gmvm::host::Host;
use gmvm::value::Value;

fn real(n: f64) -> Value {
    Value::Real(n)
}

fn world() -> World {
    let path = gmdata::fixtures::executable().expect("MONKEYSTORY_EXE must be set (G1)");
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).expect("the game loads");
    let index = game.room_order[0] as usize;
    let room = game.rooms[index].as_ref().expect("the title").clone();
    let mut w = mkboot::world(&game, &room).expect("the world builds");
    w.current_room = Some(game.room_order[0] as i32);
    w
}

fn call(w: &mut World, name: &str, args: &[Value]) -> f64 {
    match gmrt::builtins::call(w, name, args) {
        Ok(Value::Real(n)) => n,
        other => panic!("{name} returned {other:?}"),
    }
}

#[test]
fn the_if_number_op_table_matches_the_runner() {
    let mut w = world();
    // One live instance of object 21 (Button) exists in the title room.
    let count = w.of_object(21).len() as f64;
    assert!(count > 0.0, "the title has Button instances");

    // op 1: count < value.
    assert_eq!(call(&mut w, "action_if_number", &[real(21.0), real(count + 10.0), real(1.0)]), 1.0);
    assert_eq!(call(&mut w, "action_if_number", &[real(21.0), real(count - 1.0), real(1.0)]), 0.0);
    // op 2: value < count. Banana's Create uses `action_if_number(587, 0, 2)`
    // to test whether Ilbanstatus is present before consuming an upgrade.
    assert_eq!(call(&mut w, "action_if_number", &[real(21.0), real(0.0), real(2.0)]), 1.0);
    assert_eq!(call(&mut w, "action_if_number", &[real(21.0), real(count), real(2.0)]), 0.0);
    assert_eq!(call(&mut w, "action_if_number", &[real(21.0), real(count - 1.0), real(2.0)]), 1.0);
    // op 0 (and anything else): equality.
    assert_eq!(call(&mut w, "action_if_number", &[real(21.0), real(count), real(0.0)]), 1.0);
    assert_eq!(call(&mut w, "action_if_number", &[real(21.0), real(count + 1.0), real(0.0)]), 0.0);
    // FUN_004e40f0 handles only -3 as "all". Any other negative is an empty
    // object list, so it must not report the room's total.
    let all = w.count() as f64;
    assert_eq!(call(&mut w, "action_if_number", &[real(-3.0), real(all), real(0.0)]), 1.0);
    assert_eq!(call(&mut w, "action_if_number", &[real(-1.0), real(all), real(0.0)]), 0.0);
    assert_eq!(call(&mut w, "action_if_number", &[real(-2.0), real(0.0), real(0.0)]), 1.0);
}

#[test]
fn the_score_setter_rounds_like_the_runner() {
    let mut w = world();
    w.score = 314.0;
    w.action_relative = false;
    assert_eq!(call(&mut w, "action_set_score", &[real(10.5)]), 0.0);
    assert_eq!(w.score, 10.0, "round-to-even, not truncation");
    w.action_relative = true;
    call(&mut w, "action_set_score", &[real(2.5)]);
    assert_eq!(w.score, 12.0, "the relative add rounds before it is added");
}

#[test]
fn room_restart_requests_the_current_room_not_the_first_room() {
    let mut w = world();
    w.current_room = Some(5);
    assert_eq!(call(&mut w, "room_restart", &[]), 0.0);
    assert_eq!(w.room_change, Some(5), "room_restart must re-enter the caller's room");
}

#[test]
fn the_if_variable_op_table_matches_the_runner() {
    let mut w = world();
    // op 1: lhs < rhs. op 2: lhs > rhs. op 0: equal.
    assert_eq!(call(&mut w, "action_if_variable", &[real(1.0), real(2.0), real(1.0)]), 1.0);
    assert_eq!(call(&mut w, "action_if_variable", &[real(2.0), real(1.0), real(1.0)]), 0.0);
    assert_eq!(call(&mut w, "action_if_variable", &[real(2.0), real(1.0), real(2.0)]), 1.0);
    assert_eq!(call(&mut w, "action_if_variable", &[real(1.0), real(2.0), real(2.0)]), 0.0);
    assert_eq!(call(&mut w, "action_if_variable", &[real(3.0), real(3.0), real(0.0)]), 1.0);
    assert_eq!(call(&mut w, "action_if_variable", &[real(3.0), real(4.0), real(0.0)]), 0.0);
}

#[test]
fn the_if_score_op_table_matches_the_runner() {
    let mut w = world();
    w.score = 314.0;
    // FUN_0054cf60: op 1 score < value, op 2 score > value, else equal.
    assert_eq!(call(&mut w, "action_if_score", &[real(400.0), real(1.0)]), 1.0);
    assert_eq!(call(&mut w, "action_if_score", &[real(300.0), real(1.0)]), 0.0);
    assert_eq!(call(&mut w, "action_if_score", &[real(300.0), real(2.0)]), 1.0);
    assert_eq!(call(&mut w, "action_if_score", &[real(400.0), real(2.0)]), 0.0);
    assert_eq!(call(&mut w, "action_if_score", &[real(314.0), real(0.0)]), 1.0);
    // The handler's `=` is a plain double compare, not an epsilon: a score one
    // ten-billionth away is not equal.
    assert_eq!(call(&mut w, "action_if_score", &[real(314.0000000001), real(0.0)]), 0.0);
}


/// The DnD rectangle/ellipse record stores Filled/Outline in its numeric
/// fifth parameter; its text parameter is the placeholder "0". Kills reading
/// the placeholder, which made every panel filled and turned the top-right
/// pet panel into a solid slab instead of the outline the data asks for.
#[test]
fn dnd_rectangles_read_the_numeric_outline_flag_not_the_text_placeholder() {
    let mut w = World::default();
    w.action_int_params = vec![0.0, 0.0, 0.0, 0.0, 1.0];
    w.call(
        "action_draw_rectangle",
        &[real(10.0), real(20.0), real(30.0), real(40.0), real(0.0)],
    )
    .unwrap();
    match w.draw.ops.last().expect("a rectangle") {
        Op::Rectangle { filled, .. } => assert!(!*filled, "outline, not a filled slab"),
        other => panic!("expected a rectangle, got {other:?}"),
    }
    // The pet panel's record uses 4. FUN_0054e57c's predicate is
    // `!(value < 0.5)`, so any value at or above 0.5 is the outline path.
    // The old port read the text placeholder "0" and filled this panel,
    // painting a dark slab over the mini monkey.
    w.action_int_params = vec![0.0, 0.0, 0.0, 0.0, 4.0];
    w.call(
        "action_draw_rectangle",
        &[real(10.0), real(20.0), real(30.0), real(40.0), real(0.0)],
    )
    .unwrap();
    match w.draw.ops.last().expect("a rectangle") {
        Op::Rectangle { filled, .. } => assert!(!*filled, "4 is the outline path"),
        other => panic!("expected a rectangle, got {other:?}"),
    }
}
