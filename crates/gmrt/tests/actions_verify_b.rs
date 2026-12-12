//! G2 distinguishing tests for the remaining slice-B drag-and-drop actions
//! (docs/parity-plan.md). Each test drives the runner's own decompiled
//! handler through `gmrt::builtins::call` with parameters chosen so a
//! plausible wrong implementation fails; the handler address is cited in
//! each test.
//!
//! Already covered elsewhere (cited in the summary, not retested here):
//! `action_set_score` / `action_set_health` / `action_bounce`
//! (combat.rs), `action_if_question` (messages.rs), `action_next_room`
//! and `action_create_object_motion` (actions.rs).

use gmrt::draw::Op;
use gmrt::message::{AutoHost, ScriptedHost};
use gmrt::world::World;
use gmvm::value::Value;

fn real(n: f64) -> Value {
    Value::Real(n)
}

fn world() -> World {
    let path =
        gmdata::fixtures::executable().expect("MONKEYSTORY_EXE must be set (G1: no vacuous skips)");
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

/// `action_reverse_xdir` (table_0054b2b0 -> FUN_004ab2dc) negates only the
/// horizontal component. Kills the lazy "reverse the movement" reading that
/// flips vspeed too (the DnD icon says "reverse horizontal", but a port that
/// negates the whole speed vector passes every test at vspeed == 0).
#[test]
fn reverse_xdir_flips_only_hspeed() {
    let mut w = world();
    let me = w.live().next().expect("the title has instances").id;
    w.self_id = me;
    if let Ok(mut inst) = w.get(me) {
        inst.hspeed = 4.0;
        inst.vspeed = -7.0;
    }
    call(&mut w, "action_reverse_xdir", &[]);
    let inst = w.get_ref(me).unwrap();
    assert!(
        (inst.hspeed + 4.0).abs() < 1e-9,
        "hspeed flipped: {}",
        inst.hspeed
    );
    assert!(
        (inst.vspeed + 7.0).abs() < 1e-9,
        "vspeed untouched: {}",
        inst.vspeed
    );
}

/// `action_set_hspeed` (table_0054aef8 -> FUN_004ab2dc) writes the horizontal
/// component only. Kills the "set speed and keep the direction" reading,
/// which would scale vspeed as well, and the (x, y) component reading.
#[test]
fn set_hspeed_writes_only_the_horizontal_component() {
    let mut w = world();
    let me = w.live().next().expect("the title has instances").id;
    w.self_id = me;
    if let Ok(mut inst) = w.get(me) {
        inst.hspeed = 1.0;
        inst.vspeed = 3.0;
    }
    call(&mut w, "action_set_hspeed", &[real(-5.0)]);
    let inst = w.get_ref(me).unwrap();
    assert!(
        (inst.hspeed + 5.0).abs() < 1e-9,
        "hspeed set: {}",
        inst.hspeed
    );
    assert!(
        (inst.vspeed - 3.0).abs() < 1e-9,
        "vspeed untouched: {}",
        inst.vspeed
    );
}

/// `action_set_motion` (FUN_0054aeac) is (direction, speed) and GM reads
/// directions counterclockwise on screen: 90 is UP, so with y pointing down
/// vspeed is `-speed * sin`. Kills (a) the swapped (speed, direction)
/// argument order — which at (90, 5) would set direction 5-ish and be
/// visible — and (b) the naive `(cos, sin)` pair, which moves DOWN.
#[test]
fn set_motion_direction_ninety_moves_up() {
    let mut w = world();
    let me = w.live().next().expect("the title has instances").id;
    w.self_id = me;
    call(&mut w, "action_set_motion", &[real(90.0), real(5.0)]);
    let inst = w.get_ref(me).unwrap();
    assert!(
        (inst.vspeed + 5.0).abs() < 1e-9,
        "direction 90 is up: vspeed {}",
        inst.vspeed
    );
    assert!(
        inst.hspeed.abs() < 1e-9,
        "no horizontal part: {}",
        inst.hspeed
    );
    assert!(
        (inst.speed() - 5.0).abs() < 1e-9,
        "the speed is 5: {}",
        inst.speed()
    );
}

/// `FUN_004abfbc` is `action_set_motion`'s relative branch: add
/// `cos(direction) * speed` to hspeed and `-sin(direction) * speed` to vspeed,
/// then refresh the stored direction. The absolute path (direction 90 at speed
/// 5 gives the whole `(0, -5)` vector) would erase the existing motion; the
/// wrong sign would turn `vspeed = 4` into 9 instead of -1.
#[test]
fn relative_set_motion_adds_the_vector() {
    let mut w = world();
    let me = w.live().next().expect("the title has instances").id;
    w.self_id = me;
    if let Ok(mut inst) = w.get(me) {
        inst.hspeed = 3.0;
        inst.vspeed = 4.0;
    }
    w.action_relative = true;
    call(&mut w, "action_set_motion", &[real(90.0), real(5.0)]);
    let inst = w.get_ref(me).unwrap();
    assert!(
        (inst.hspeed - 3.0).abs() < 1e-9,
        "the horizontal motion is kept: {}",
        inst.hspeed
    );
    assert!(
        (inst.vspeed + 1.0).abs() < 1e-9,
        "direction 90 subtracts the speed: {}",
        inst.vspeed
    );
}

/// `action_another_room` (FUN_0054bc28 -> FUN_004e5668) warps to the room
/// *index* asked for, not the next room in the order and not an offset.
/// The game's own value (object 33's alarm) is 19, which is neither the
/// next room nor the room count.
#[test]
fn another_room_asks_for_exactly_the_room_given() {
    let mut w = world();
    assert_ne!(w.room_change, Some(19));
    call(&mut w, "action_another_room", &[real(19.0)]);
    assert_eq!(w.room_change, Some(19), "the asked room, verbatim");
}

/// `action_previous_room` (table_0054bbe0 -> FUN_004e571c) walks the room
/// *order* backwards. The cage (room id 0) sits at order position 1, so its
/// previous room is the title (id 1): raw `room_id - 1` would give -1 and
/// `room_next` gives none. The first room in the order refuses instead.
#[test]
fn previous_room_walks_the_order_backwards() {
    let path =
        gmdata::fixtures::executable().expect("MONKEYSTORY_EXE must be set (G1: no vacuous skips)");
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).expect("the game loads");
    // The cage is second in the order (position 1, room id 0).
    let cage = game.room_order[1] as usize;
    let mut w = crate_enter(&game, cage);
    call(&mut w, "action_previous_room", &[]);
    assert_eq!(
        w.room_change,
        Some(1),
        "the title precedes the cage in the order"
    );

    // From the first room of the order FUN_004e571c prints its message and
    // latches the room-state word, but returns normally; a frame error here
    // would kill the run instead of letting the rest of the event finish.
    let first = game.room_order[0] as usize;
    let mut w = crate_enter(&game, first);
    let answer = gmrt::builtins::call(&mut w, "action_previous_room", &[]).expect("no frame error");
    assert_eq!(
        answer,
        gmvm::value::Value::Real(0.0),
        "the walker answers zero"
    );
    assert_eq!(w.room_change, None, "nothing was asked for");
}

fn crate_enter(game: &mkboot::Game, index: usize) -> World {
    let room = game.rooms[index].as_ref().expect("a room");
    let mut w = mkboot::world(game, room).expect("a world");
    w.current_room = Some(index as i32);
    w
}

/// `action_if_health` (table_0054d4e8): op 1 is `health < value`, op 2 is
/// `value < health`, else equality — the global health, not any instance's.
/// Kills the swapped-operand reading (op 1 as `value < health`), which the
/// game's own "if health is larger than" records would silently invert.
#[test]
fn the_if_health_op_table_matches_the_runner() {
    let mut w = world();
    w.health = 50.0;
    // op 1: health < value.
    assert_eq!(
        call(&mut w, "action_if_health", &[real(60.0), real(1.0)]),
        1.0
    );
    assert_eq!(
        call(&mut w, "action_if_health", &[real(40.0), real(1.0)]),
        0.0
    );
    // op 2: value < health.
    assert_eq!(
        call(&mut w, "action_if_health", &[real(40.0), real(2.0)]),
        1.0
    );
    assert_eq!(
        call(&mut w, "action_if_health", &[real(60.0), real(2.0)]),
        0.0
    );
    // op 0 (and default): equality, against the global.
    assert_eq!(
        call(&mut w, "action_if_health", &[real(50.0), real(0.0)]),
        1.0
    );
    assert_eq!(
        call(&mut w, "action_if_health", &[real(49.0), real(0.0)]),
        0.0
    );
}

/// `action_if_life` (FUN_0054d1f8): the same op table over the *lives*
/// global (0x0058f56c). Kills reading health (the neighbouring global at
/// 0x0058f5fc) or the caller's own variable instead of lives.
#[test]
fn the_if_life_op_table_matches_the_runner() {
    let mut w = world();
    w.lives = 5.0;
    w.health = 100.0;
    // op 1: lives < value.
    assert_eq!(call(&mut w, "action_if_life", &[real(6.0), real(1.0)]), 1.0);
    assert_eq!(call(&mut w, "action_if_life", &[real(4.0), real(1.0)]), 0.0);
    // op 2: value < lives.
    assert_eq!(call(&mut w, "action_if_life", &[real(4.0), real(2.0)]), 1.0);
    assert_eq!(call(&mut w, "action_if_life", &[real(6.0), real(2.0)]), 0.0);
    // op 0: equality — and not health, which is 100 here.
    assert_eq!(call(&mut w, "action_if_life", &[real(5.0), real(0.0)]), 1.0);
    assert_eq!(
        call(&mut w, "action_if_life", &[real(100.0), real(0.0)]),
        0.0
    );
}

/// `action_if_empty` (LAB_0054c674): the args are (x, y, object), the caller's
/// position is added when the action is relative, and the handler calls
/// place_free for object 0 / place_empty otherwise. The old "does the object
/// have zero live instances" reading made every ledge check meaningless.
#[test]
fn if_empty_checks_the_position_not_the_object_count() {
    let mut w = world();
    // The caller needs a real sprite mask; the title's buttons are tiny.
    let me = w.create(0);
    w.self_id = me;
    if let Ok(mut inst) = w.get(me) {
        inst.x = 320.0;
        inst.y = 240.0;
    }
    // Find a clear spot, then put a solid wall there and ask again.
    let (rw, rh) = (w.room_width as i32, w.room_height as i32);
    let mut spot = None;
    'search: for y in (0..rh).step_by(8) {
        for x in (0..rw).step_by(8) {
            if w.place_free_at(me, x as f64, y as f64) {
                spot = Some((x as f64, y as f64));
                break 'search;
            }
        }
    }
    let (x, y) = spot.expect("the title room has a clear spot");
    assert_eq!(
        call(&mut w, "action_if_empty", &[real(x), real(y), real(0.0)]),
        1.0,
        "no solid there"
    );
    let wall = w.create(3);
    if let Ok(mut inst) = w.get(wall) {
        // Inside the caller's mask, not at its transparent top-left corner:
        // place_empty is a box/mask test, not a point test.
        inst.x = x + 20.0;
        inst.y = y + 20.0;
        inst.solid = true;
    }
    assert_eq!(
        call(&mut w, "action_if_empty", &[real(x), real(y), real(0.0)]),
        0.0,
        "the wall occupies the position"
    );
    // The runner does not filter place_empty by the object argument: any
    // non-zero object means "no instance at all here" (FUN_004e48b4). The
    // wall occupying the spot must therefore fail the check even when the
    // action names an unrelated object (540 here).
    assert_eq!(
        call(&mut w, "action_if_empty", &[real(x), real(y), real(3.0)]),
        0.0,
        "place_empty finds the wall"
    );
    assert_eq!(
        call(&mut w, "action_if_empty", &[real(x), real(y), real(540.0)]),
        0.0,
        "place_empty is not filtered by the object index"
    );
    // And once the wall is gone, the same probe is empty again.
    w.destroy(wall);
    assert_eq!(
        call(&mut w, "action_if_empty", &[real(x), real(y), real(540.0)]),
        1.0,
        "the position is empty again"
    );
}

/// `action_message` (table_0054bf00 -> FUN_004e32ec) shows the parameter as a
/// plain message through the host and returns the pressed button. Kills (a)
/// asking a *question* (which would route through a different host call) and
/// (b) showing a hardcoded or default text instead of the parameter.
#[test]
fn the_message_action_asks_the_host_with_the_parameter_text() {
    let mut w = world();
    let host = AutoHost::new();
    w.messages = Box::new(host.clone());
    let answer = call(
        &mut w,
        "action_message",
        &[Value::Str("You got a banana!".into())],
    );
    assert_eq!(answer, 1.0, "the auto host's first button");
    let seen = host.seen();
    assert_eq!(seen.len(), 1, "the host was asked once");
    assert_eq!(
        seen[0].text, "You got a banana!",
        "the parameter text, verbatim"
    );
    assert!(
        seen[0].buttons.is_empty(),
        "a message, not a question with buttons"
    );

    // The message action returns the pressed button verbatim (unlike
    // action_if_question, which maps button 2 to "no" = 0): kills the
    // question-style 1/0 remapping.
    let mut w = world();
    w.messages = Box::new(ScriptedHost::new(vec![2]));
    assert_eq!(
        call(&mut w, "action_message", &[Value::Str("Well?".into())]),
        2.0
    );
}

/// `action_draw_text` (table_0054e494) records a Text op at the asked
/// position with the parameter text, in the current draw state. Kills the
/// argument-order confusion with GML's `draw_text(x, y, text)` — the DnD
/// record is (text, x, y) — and any implementation that drops the text.
#[test]
fn draw_text_records_the_parameter_text_at_the_asked_position() {
    let mut w = world();
    w.draw.state.font = 3;
    w.draw.state.colour = 0x0000FF;
    call(
        &mut w,
        "action_draw_text",
        &[Value::Str("score: 12".into()), real(40.0), real(64.0)],
    );
    let last = w.draw.ops.last().expect("a draw was recorded");
    match last {
        Op::Text {
            font,
            text,
            x,
            y,
            colour,
            ..
        } => {
            assert_eq!(text, "score: 12");
            assert_eq!((*x, *y), (40.0, 64.0), "at the asked position");
            assert_eq!(*font, 3, "the current font");
            assert_eq!(*colour, 0x0000FF, "the current draw colour");
        }
        other => panic!("a text op was recorded, got {other:?}"),
    }
}

/// `action_color` (FUN_0054e9e0 -> FUN_0049c9cc) sets the draw colour, and
/// GM colours are BGR integers masked to 24 bits. Kills the RGB-swapped
/// reading (indistinguishable at grey values like the game's own uses, so
/// the test uses an asymmetric colour) and a naive cast that keeps the
/// alpha byte.
#[test]
fn color_sets_the_draw_colour_masked_to_bgr() {
    let mut w = world();
    call(&mut w, "action_color", &[real(4278190250.0)]);
    assert_eq!(
        w.draw.state.colour, 0x0000AA,
        "masked to 24 bits: 0x{:06x}",
        w.draw.state.colour
    );
    // A clean colour lands verbatim (c_red = 255 in GM's BGR scheme).
    call(&mut w, "action_color", &[real(255.0)]);
    assert_eq!(w.draw.state.colour, 255);
}

/// `action_draw_sprite` (table_0054e1b8) records a sprite op with the DnD
/// parameter order (sprite, x, y, subimage), subimage -1 meaning the
/// instance's current sub-image, and — the part the port got wrong once —
/// white blending (0xFFFFFF), NOT the current draw colour. Kills both the
/// arg-order swap with GML's draw_sprite and the "blend with
/// draw_set_colour" reading that rendered sprites as silhouettes.
#[test]
fn draw_sprite_uses_white_blend_and_resolves_subimg_minus_one() {
    let mut w = world();
    let me = w.live().next().expect("the title has instances").id;
    w.self_id = me;
    if let Ok(mut inst) = w.get(me) {
        inst.image_index = 2.0;
    }
    // The game leaves the draw colour black around text; a silhouette bug
    // shows exactly here.
    w.draw.state.colour = 0x000000;
    // The DnD action's runner handler passes a hard-coded alpha of 1.0; the
    // state alpha around the status bar must not tint it.
    w.draw.state.alpha = 0.5;
    call(
        &mut w,
        "action_draw_sprite",
        &[real(0.0), real(120.0), real(64.0), real(-1.0)],
    );
    let last = w.draw.ops.last().expect("a draw was recorded");
    match last {
        Op::Sprite {
            sprite,
            subimg,
            x,
            y,
            colour,
            alpha,
            ..
        } => {
            assert_eq!(*sprite, 0);
            assert_eq!((*x, *y), (120.0, 64.0), "at the asked position");
            assert!(
                (*subimg - 2.0).abs() < 1e-9,
                "subimg -1 is the instance's: {subimg}"
            );
            assert_eq!(*colour, 0x00FF_FFFF, "white, not the draw colour");
            assert_eq!(*alpha, 1.0, "action_draw_sprite ignores draw_set_alpha");
        }
        other => panic!("a sprite op was recorded, got {other:?}"),
    }
}
