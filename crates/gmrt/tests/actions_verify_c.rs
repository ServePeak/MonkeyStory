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
//! (actions.rs `change_object_carries_the_state`),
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
    if let Ok(mut inst) = w.get(id) {
        inst.hspeed = 0.0;
        inst.vspeed = 0.0;
        inst.x = 100.0;
        inst.y = 100.0;
    }
    // Target up-and-right of the instance: dx = +50, dy = -100.
    call(
        &mut w,
        "action_move_point",
        &[real(150.0), real(0.0), real(10.0)],
    );
    let inst = w.get_ref(id).unwrap();
    assert_eq!(
        (inst.x, inst.y),
        (100.0, 100.0),
        "no teleport: only the motion is set"
    );
    assert!(
        (inst.speed() - 10.0).abs() < 1e-9,
        "speed is the given speed"
    );
    assert!(
        inst.vspeed < 0.0,
        "a target ABOVE must give negative vspeed (y-down): {}",
        inst.vspeed
    );
    assert!(
        inst.hspeed > 0.0,
        "a target to the right gives positive hspeed: {}",
        inst.hspeed
    );
    let ratio = inst.vspeed / inst.hspeed;
    assert!(
        (ratio + 2.0).abs() < 1e-6,
        "the direction is toward the point (dy/dx = -2): {ratio}"
    );
}

/// `FUN_004ab2dc`/`FUN_004ab310` refresh direction and speed through
/// `FUN_004aade8` only when the component they write actually changes, and
/// that refresh stores 0 when both components are zero. A move to the
/// instance's own position therefore resets the heading, so the following
/// speed setter moves along +x. Kills the stale-heading reading (a mover
/// facing up would keep vspeed = -speed).
#[test]
fn move_point_to_the_current_position_resets_the_heading() {
    let mut w = world();
    let id = w.live().next().expect("an instance").id;
    w.self_id = id;
    if let Ok(mut inst) = w.get(id) {
        inst.x = 100.0;
        inst.y = 100.0;
        // Face up: hspeed 0, vspeed -10, stored direction 90.
        inst.set_speed_direction(10.0, 90.0);
    }
    call(
        &mut w,
        "action_move_point",
        &[real(100.0), real(100.0), real(10.0)],
    );
    let inst = w.get_ref(id).unwrap();
    assert_eq!((inst.x, inst.y), (100.0, 100.0), "no teleport");
    assert_eq!(
        inst.hspeed, 10.0,
        "the both-zero refresh resets direction to 0"
    );
    assert_eq!(inst.vspeed, 0.0, "no stale upward heading: {}", inst.vspeed);
}

/// `FUN_004ab2a8` compares the new speed with the stored field and calls the
/// component re-derivation (`FUN_004aafe0`) only when they differ. A target
/// whose distance rounds to the current speed therefore leaves the raw delta
/// components untouched, even when they are a few 1e-5 off the speed circle.
/// Kills the unconditional `set_speed_direction` re-normalisation.
#[test]
fn move_point_keeps_raw_components_when_the_speed_is_unchanged() {
    let mut w = world();
    let id = w.live().next().expect("an instance").id;
    w.self_id = id;
    if let Ok(mut inst) = w.get(id) {
        inst.x = 0.0;
        inst.y = 0.0;
        inst.hspeed = 10.0;
        inst.vspeed = 0.0;
    }
    // hypot(6.00005, 8) = 10.00003, which the runner snaps to stored 10.
    call(
        &mut w,
        "action_move_point",
        &[real(6.00005), real(-8.0), real(10.0)],
    );
    let inst = w.get_ref(id).unwrap();
    assert_eq!(
        inst.hspeed, 6.00005,
        "the guarded speed setter leaves the delta alone"
    );
    assert_eq!(
        inst.vspeed, -8.0,
        "the guarded speed setter leaves the delta alone"
    );
}

/// `action_reverse_ydir` (`FUN_0054b2cc` -> `FUN_004ab310`): negates ONLY the
/// vertical speed. Kills the reverse-both-components reading (hspeed must
/// survive) and the reverse-xdir mixup (vspeed must flip, not hspeed).
#[test]
fn reverse_ydir_flips_only_the_vertical_speed() {
    let mut w = world();
    let id = w.live().next().expect("an instance").id;
    w.self_id = id;
    if let Ok(mut inst) = w.get(id) {
        inst.hspeed = 3.0;
        inst.vspeed = 5.0;
    }
    call(&mut w, "action_reverse_ydir", &[]);
    let inst = w.get_ref(id).unwrap();
    assert!(
        (inst.vspeed + 5.0).abs() < 1e-9,
        "vspeed flipped: {}",
        inst.vspeed
    );
    assert!(
        (inst.hspeed - 3.0).abs() < 1e-9,
        "hspeed untouched: {}",
        inst.hspeed
    );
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
    call(
        &mut w,
        "action_draw_rectangle",
        &[real(10.0), real(20.0), real(30.0), real(40.0)],
    );
    assert_eq!(w.draw.ops.len(), before + 1, "exactly one draw op");
    match &w.draw.ops[before] {
        Op::Rectangle { x1, y1, x2, y2, .. } => {
            assert_eq!(
                (*x1, *y1, *x2, *y2),
                (10.0, 20.0, 30.0, 40.0),
                "corners in order"
            );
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
    call(
        &mut w,
        "action_draw_ellipse",
        &[real(5.0), real(6.0), real(25.0), real(46.0)],
    );
    assert_eq!(w.draw.ops.len(), before + 1, "exactly one draw op");
    match &w.draw.ops[before] {
        Op::Ellipse { x1, y1, x2, y2, .. } => {
            assert_eq!((*x1, *y1, *x2, *y2), (5.0, 6.0, 25.0, 46.0));
        }
        other => panic!("an ellipse op, got {other:?}"),
    }
}

/// `action_draw_life` (`&LAB_0054d294` -> `FUN_00549908`): NOT a health
/// bar. It converts the runner's `lives` global to text, concatenates the
/// action's optional caption, and draws it at (x, y), adding the caller's
/// position when the action is relative. The old implementation invented a
/// five-argument health bar, so the game's three-argument stat drawer got two
/// zero-sized rectangles at the origin.
#[test]
fn draw_life_draws_the_lives_count_as_text() {
    let mut w = world();
    let id = w.live().next().expect("an instance").id;
    w.self_id = id;
    if let Ok(mut inst) = w.get(id) {
        inst.x = 100.0;
        inst.y = 200.0;
    }
    w.action_relative = true;
    w.lives = 3.0;
    let before = w.draw.ops.len();
    call(
        &mut w,
        "action_draw_life",
        &[real(70.0), real(29.0), Value::Str("".into())],
    );
    match &w.draw.ops[before] {
        Op::Text { text, x, y, .. } => {
            assert_eq!(text, "3", "the lives global, as text");
            assert_eq!((*x, *y), (170.0, 229.0), "relative to the caller");
        }
        other => panic!("a text op, got {other:?}"),
    }
    // A caption is prepended, as FUN_00405c44 concatenates it.
    let before = w.draw.ops.len();
    call(
        &mut w,
        "action_draw_life",
        &[real(10.0), real(20.0), Value::Str("Lives: ".into())],
    );
    match &w.draw.ops[before] {
        Op::Text { text, .. } => assert_eq!(text, "Lives: 3"),
        other => panic!("a text op, got {other:?}"),
    }
}

/// The DnD draw actions have a "relative" checkbox. The runner's handlers
/// (table_0054e494 for text, table_0054ce34 for a variable, table_0054e1b8
/// for a sprite) add the caller's x/y in that branch. The port used to ignore
/// it, which put 226 relative game draws at absolute screen coordinates.
#[test]
fn relative_draw_actions_add_the_callers_position() {
    let mut w = world();
    let id = w.live().next().expect("an instance").id;
    w.self_id = id;
    if let Ok(mut inst) = w.get(id) {
        inst.x = 100.0;
        inst.y = 200.0;
    }
    w.action_relative = true;

    let before = w.draw.ops.len();
    call(
        &mut w,
        "action_draw_text",
        &[Value::Str("hi".into()), real(10.0), real(20.0)],
    );
    match &w.draw.ops[before] {
        Op::Text { x, y, .. } => assert_eq!((*x, *y), (110.0, 220.0)),
        other => panic!("a text op, got {other:?}"),
    }

    let before = w.draw.ops.len();
    call(
        &mut w,
        "action_draw_variable",
        &[Value::Str("7".into()), real(10.0), real(20.0)],
    );
    match &w.draw.ops[before] {
        Op::Text { x, y, .. } => assert_eq!((*x, *y), (110.0, 220.0)),
        other => panic!("a text op, got {other:?}"),
    }

    let before = w.draw.ops.len();
    call(
        &mut w,
        "action_draw_sprite",
        &[real(3.0), real(10.0), real(20.0), real(-1.0)],
    );
    match &w.draw.ops[before] {
        Op::Sprite { x, y, .. } => assert_eq!((*x, *y), (110.0, 220.0)),
        other => panic!("a sprite op, got {other:?}"),
    }
}

/// `FUN_0054e7c0`/`FUN_0054e57c` take the OUTLINE flag from their fifth
/// parameter (CAction+0x68), not from the record's `bool16` (which is the
/// relative gate). The game's DnD UI actions store 0 for a filled slab and 1
/// for an outline. Reading `bool16` made every such rectangle/ellipse filled,
/// so translucent window backdrops turned opaque.
///
/// Kills: using the record checkbox for the shape mode, and reading the fifth
/// parameter as `filled` instead of `outline`.
#[test]
fn dnd_rectangles_and_ellipses_take_the_outline_flag_from_parameter_five() {
    let mut w = world();
    // bool16 is set on nearly every DnD action; it must not decide the fill.
    w.action_checkbox = true;
    let before = w.draw.ops.len();
    call(
        &mut w,
        "action_draw_rectangle",
        &[real(5.0), real(6.0), real(25.0), real(46.0), real(0.0)],
    );
    match &w.draw.ops[before] {
        Op::Rectangle { filled, .. } => assert!(*filled, "parameter 0 means filled"),
        other => panic!("a rectangle op, got {other:?}"),
    }
    let before = w.draw.ops.len();
    call(
        &mut w,
        "action_draw_rectangle",
        &[real(5.0), real(6.0), real(25.0), real(46.0), real(1.0)],
    );
    match &w.draw.ops[before] {
        Op::Rectangle { filled, .. } => assert!(!*filled, "parameter 1 means outline"),
        other => panic!("a rectangle op, got {other:?}"),
    }
    let before = w.draw.ops.len();
    call(
        &mut w,
        "action_draw_ellipse",
        &[real(5.0), real(6.0), real(25.0), real(46.0), real(0.0)],
    );
    match &w.draw.ops[before] {
        Op::Ellipse { filled, .. } => assert!(*filled, "parameter 0 means filled"),
        other => panic!("an ellipse op, got {other:?}"),
    }
    let before = w.draw.ops.len();
    call(
        &mut w,
        "action_draw_ellipse",
        &[real(5.0), real(6.0), real(25.0), real(46.0), real(1.0)],
    );
    match &w.draw.ops[before] {
        Op::Ellipse { filled, .. } => assert!(!*filled, "parameter 1 means outline"),
        other => panic!("an ellipse op, got {other:?}"),
    }
}

/// `action_end_sound` (`&LAB_0054bb28`): stops exactly the named sound.
/// Kills the stop-everything reading: the other playing sound must survive.
#[test]
fn end_sound_stops_only_the_named_sound() {
    let mut w = world();
    let a = w.sound_name(6).expect("sound 6 exists");
    let b = w
        .sound_name(7)
        .or_else(|| w.sound_name(5))
        .expect("another sound exists");
    w.audio.play_effect(&a, &[], false);
    w.audio.play_effect(&b, &[], false);
    assert!(
        w.audio.is_playing(&a) && w.audio.is_playing(&b),
        "both are playing"
    );

    call(&mut w, "action_end_sound", &[real(6.0)]);
    assert!(!w.audio.is_playing(&a), "sound 6 stopped");
    assert!(w.audio.is_playing(&b), "the other sound is untouched");
}

/// The stat drawer's `action_draw_life` record has an *empty* third string
/// parameter (the optional caption), and its parameter kind is 1 (text). The
/// action-argument evaluator treated every empty parameter as Real(0), so the
/// handler prepended "0" to the lives count and the stats window showed
/// `LEVEL 01`.
///
/// Kills: turning an empty text parameter into the number zero before
/// `str_arg` sees it.
#[test]
fn an_empty_text_parameter_is_empty_text_not_zero() {
    use gmdata::object::{Action, Event};
    use gmrt::events::dispatch;
    use gmrt::world::ObjectDef;

    let mut w = world();
    w.lives = 1.0;
    w.objects.push(ObjectDef {
        name: "stat drawer probe".into(),
        parent: -1,
        sprite: -1,
        mask: -1,
        depth: 0.0,
        solid: false,
        visible: true,
        persistent: false,
        events: vec![Event {
            group: 8,
            kind: 0,
            actions: vec![Action {
                f04: 1,
                f08: 713,
                f0c: 0,
                bool16: true,
                bool20: false,
                bool24: true,
                invert: false,
                field28: 1,
                name: "action_draw_life".into(),
                code: String::new(),
                field36: 3,
                int_params: vec![0, 0, 1, 0, 0, 0, 0, 0],
                field72: u32::MAX,
                relative: true,
                negate: false,
                str_params: vec![
                    "70".into(),
                    "29".into(),
                    "".into(),
                    "0".into(),
                    "0".into(),
                    "0".into(),
                    "0".into(),
                    "0".into(),
                ],
            }],
        }]
        .into(),
    });
    let id = w.create(w.objects.len() - 1);
    w.get(id).unwrap().x = 100.0;
    w.get(id).unwrap().y = 200.0;
    let before = w.draw.ops.len();
    dispatch(&mut w, id, 8, 0).expect("the draw event runs");

    match &w.draw.ops[before] {
        Op::Text { text, x, y, .. } => {
            assert_eq!(text, "1", "the lives count alone, not a zero caption");
            assert_eq!((*x, *y), (170.0, 229.0), "relative to the caller");
        }
        other => panic!("a text op, got {other:?}"),
    }
}
