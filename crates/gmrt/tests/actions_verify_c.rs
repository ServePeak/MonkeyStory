//! G2 verification (docs/parity-plan.md) for the slice-C drag-and-drop
//! actions: `action_move_point`, `action_reverse_ydir`, `action_end_game`,
//! `action_restart_game`, `action_set_life`, `action_draw_rectangle`,
//! `action_draw_ellipse`, `action_draw_life`, `action_end_sound` and the
//! missing positive side of `action_if_next_room`.
//!
//! Every test names the decompiled handler it pins and the plausible wrong
//! implementation it kills. Existing distinguishing coverage (cited, not
//! duplicated): `action_move_start` (actions.rs
//! `move_start_returns_to_the_rooms_position`), `action_change_object`
//! (actions.rs `change_object_carries_the_state_and_runs_both_events`),
//! `action_move_contact` (actions.rs
//! `move_contact_direction_ninety_moves_up_toward_a_solid`), `action_if_sound`
//! (actions.rs `if_sound_follows_the_backend`), `action_set_caption`
//! (actions.rs `question_and_caption_write_what_the_runner_writes`),
//! `action_if_score` (dnd_ops.rs `the_if_score_op_table_matches_the_runner`).

use gmdata::fixtures::executable;
use gmrt::draw::Op;
use gmrt::world::World;
use gmvm::value::Value;

fn real(n: f64) -> Value {
    Value::Real(n)
}

fn world() -> World {
    let path = executable().expect("MONKEYSTORY_EXE must be set (G1: no vacuous skips)");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("the game loads");
    let index = game.room_order[0] as usize;
    let room = game.rooms[index].as_ref().expect("the title").clone();
    let mut w = mkboot::world(&game, &room).expect("the world builds");
    w.current_room = Some(game.room_order[0] as i32);
    w
}

fn call(world: &mut World, name: &str, args: &[Value]) -> Value {
    gmrt::builtins::call(world, name, args).expect("the action runs")
}

/// `action_if_next_room` (`&LAB_0054bc80`): true whenever the current room is
/// NOT the last room of the room order. The existing suite only exercises the
/// false side (last room), which an always-false stub would pass; this is the
/// positive half that kills it.
#[test]
fn if_next_room_is_true_before_the_last_room() {
    let mut w = world();
    // The title (room 1) is first in the order and the cage follows it, so
    // there IS a next room here.
    assert_eq!(call(&mut w, "action_if_next_room", &[]), Value::Real(1.0));
}

/// `action_move_point` (`&LAB_0054b000` -> `FUN_004e4c48`): sets
/// hspeed/vspeed to the delta toward the point, then sets speed, so the
/// instance heads TOWARD the point at the given speed without moving yet.
/// Kills the plausible "teleport to the point" reading (position must not
/// change) and the swapped-coordinates reading (a target above must give a
/// NEGATIVE vspeed under GM's y-down convention).
#[test]
fn move_point_aims_at_the_point_without_moving() {
    let mut w = world();
    let id = w.live().next().expect("an instance").id;
    w.self_id = id;
    if let Ok(inst) = w.get(id) {
        inst.hspeed = 0.0;
        inst.vspeed = 0.0;
        inst.x = 100.0;
        inst.y = 100.0;
    }
    // Target up-and-right of the instance: dx = +50, dy = -100.
    call(&mut w, "action_move_point", &[real(150.0), real(0.0), real(10.0)]);
    let inst = w.get_ref(id).unwrap();
    assert_eq!((inst.x, inst.y), (100.0, 100.0), "no teleport: only the motion is set");
    assert!((inst.speed() - 10.0).abs() < 1e-9, "speed is the given speed");
    assert!(inst.vspeed < 0.0, "a target ABOVE must give negative vspeed (y-down): {}", inst.vspeed);
    assert!(inst.hspeed > 0.0, "a target to the right gives positive hspeed: {}", inst.hspeed);
    let ratio = inst.vspeed / inst.hspeed;
    assert!((ratio + 2.0).abs() < 1e-6, "the direction is toward the point (dy/dx = -2): {ratio}");
}

/// `action_reverse_ydir` (`FUN_0054b2cc` -> `FUN_004ab310`): negates ONLY the
/// vertical speed. Kills the reverse-both-components reading (hspeed must
/// survive) and the reverse-xdir mixup (vspeed must flip, not hspeed).
#[test]
fn reverse_ydir_flips_only_the_vertical_speed() {
    let mut w = world();
    let id = w.live().next().expect("an instance").id;
    w.self_id = id;
    if let Ok(inst) = w.get(id) {
        inst.hspeed = 3.0;
        inst.vspeed = 5.0;
    }
    call(&mut w, "action_reverse_ydir", &[]);
    let inst = w.get_ref(id).unwrap();
    assert!((inst.vspeed + 5.0).abs() < 1e-9, "vspeed flipped: {}", inst.vspeed);
    assert!((inst.hspeed - 3.0).abs() < 1e-9, "hspeed untouched: {}", inst.hspeed);
}

/// `action_end_game` (`FUN_0054c308` -> `FUN_004e5818`): sets the quit flag
/// the main loop watches. Kills a no-op stub and distinguishes it from
/// `action_restart_game` (which must set restart, NOT quit).
#[test]
fn end_game_sets_the_quit_flag_only() {
    let mut w = world();
    w.quit = false;
    w.restart = false;
    call(&mut w, "action_end_game", &[]);
    assert!(w.quit, "the quit flag is set");
    assert!(!w.restart, "and it is a quit, not a restart");
}

/// `action_restart_game` (`FUN_0054c314` -> `FUN_004e5824`): sets the restart
/// flag. Kills a no-op stub and distinguishes it from `action_end_game`.
#[test]
fn restart_game_sets_the_restart_flag_only() {
    let mut w = world();
    w.quit = false;
    w.restart = false;
    call(&mut w, "action_restart_game", &[]);
    assert!(w.restart, "the restart flag is set");
    assert!(!w.quit, "and it is a restart, not a quit");
}

/// `action_set_life` (`FUN_0054d198`): with the relative flag the value is
/// ADDED to the lives, otherwise it REPLACES them. Kills the always-absolute
/// and always-relative readings; only one of them survives each half.
#[test]
fn set_life_honours_the_relative_flag() {
    let mut w = world();
    w.lives = 3.0;
    w.action_relative = true;
    call(&mut w, "action_set_life", &[real(2.0)]);
    assert_eq!(w.lives, 5.0, "relative: 3 + 2");
    w.action_relative = false;
    call(&mut w, "action_set_life", &[real(7.0)]);
    assert_eq!(w.lives, 7.0, "absolute: replaced");
}

/// `action_draw_rectangle` (`FUN_0054e57c` -> `FUN_0049d270`): records one
/// rectangle op with the corners in the order given. Kills the
/// swapped-coordinates reading: with asymmetric corners any x/y or x1/x2 swap
/// changes the recorded op.
#[test]
fn draw_rectangle_records_the_corner_order() {
    let mut w = world();
    let before = w.draw.ops.len();
    call(&mut w, "action_draw_rectangle", &[real(10.0), real(20.0), real(30.0), real(40.0)]);
    assert_eq!(w.draw.ops.len(), before + 1, "exactly one draw op");
    match &w.draw.ops[before] {
        Op::Rectangle { x1, y1, x2, y2, .. } => {
            assert_eq!((*x1, *y1, *x2, *y2), (10.0, 20.0, 30.0, 40.0), "corners in order");
        }
        other => panic!("a rectangle op, got {other:?}"),
    }
}

/// `action_draw_ellipse` (`FUN_0054e7c0` -> `FUN_0049d90c`): records an
/// ellipse op (not a rectangle) with the given bounding box.
#[test]
fn draw_ellipse_records_an_ellipse_with_the_given_bounds() {
    let mut w = world();
    let before = w.draw.ops.len();
    call(&mut w, "action_draw_ellipse", &[real(5.0), real(6.0), real(25.0), real(46.0)]);
    assert_eq!(w.draw.ops.len(), before + 1, "exactly one draw op");
    match &w.draw.ops[before] {
        Op::Ellipse { x1, y1, x2, y2, .. } => {
            assert_eq!((*x1, *y1, *x2, *y2), (5.0, 6.0, 25.0, 46.0));
        }
        other => panic!("an ellipse op, got {other:?}"),
    }
}

/// `action_draw_life` (`&LAB_0054d294` -> `FUN_00549908`): draws the health
/// bar as a background rectangle plus a FOREGROUND bar whose width is the
/// amount's fraction of the bar, green from 50 up (the GM colour blend).
/// Kills the full-width-bar reading (the width must scale with the amount)
/// and the swapped colour threshold.
#[test]
fn draw_life_scales_the_bar_with_the_amount() {
    let mut w = world();
    let before = w.draw.ops.len();
    // x1=10, x2=110: a 100-wide bar, 75% full.
    call(
        &mut w,
        "action_draw_life",
        &[real(10.0), real(20.0), real(110.0), real(30.0), real(75.0)],
    );
    let ops = &w.draw.ops[before..];
    assert_eq!(ops.len(), 2, "backdrop plus the bar itself");
    let (backdrop, bar) = match (&ops[0], &ops[1]) {
        (Op::Rectangle { .. }, Op::Rectangle { .. }) => (&ops[0], &ops[1]),
        other => panic!("two rectangle ops, got {other:?}"),
    };
    let (Op::Rectangle { x2: back_x2, colour: back_colour, .. }, Op::Rectangle { x1, x2, colour, .. }) =
        (backdrop, bar)
    else {
        unreachable!()
    };
    assert_eq!(*back_x2, 110.0, "the backdrop spans the whole bar");
    assert_eq!(*x1, 10.0, "the bar starts at the left edge");
    assert!((*x2 - 85.0).abs() < 1e-9, "75% of 100 wide: {}", *x2);
    assert_eq!(*colour, 0x00FF00, "green at 75%");
    assert_eq!(*back_colour, 0x0000FF, "the backdrop is the red base");

    // And below half, the bar colour flips: the blend the runner applies.
    let before = w.draw.ops.len();
    call(
        &mut w,
        "action_draw_life",
        &[real(10.0), real(20.0), real(110.0), real(30.0), real(25.0)],
    );
    match &w.draw.ops[w.draw.ops.len() - 1] {
        Op::Rectangle { colour, .. } => assert_eq!(*colour, 0x0000FF, "red at 25%"),
        other => panic!("a rectangle op, got {other:?}"),
    }
}

/// `action_end_sound` (`&LAB_0054bb28`): stops exactly the named sound.
/// Kills the stop-everything reading: the other playing sound must survive.
#[test]
fn end_sound_stops_only_the_named_sound() {
    let mut w = world();
    let a = w.sound_name(6).expect("sound 6 exists");
    let b = w.sound_name(7).or_else(|| w.sound_name(5)).expect("another sound exists");
    w.audio.play_effect(&a, &[], false);
    w.audio.play_effect(&b, &[], false);
    assert!(w.audio.is_playing(&a) && w.audio.is_playing(&b), "both are playing");

    call(&mut w, "action_end_sound", &[real(6.0)]);
    assert!(!w.audio.is_playing(&a), "sound 6 stopped");
    assert!(w.audio.is_playing(&b), "the other sound is untouched");
}
