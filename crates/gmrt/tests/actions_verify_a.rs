//! Distinguishing tests for the remaining DnD actions of the slice-A ticket
//! (G2 of docs/parity-plan.md): every test here fails under a plausible wrong
//! implementation, stated in each test's comment. The already-distinguishing
//! coverage for `action_if_variable`/`action_if_number` lives in `dnd_ops.rs`,
//! for `action_if` in `events.rs`, for `action_if_dice`/`action_move` in
//! `combat.rs`, for `action_if_object` in `actions_exact.rs` and for
//! `action_create_object`/`action_kill_object` in `events.rs`.

use gmdata::fixtures::executable;
use gmrt::builtins;
use gmrt::world::World;
use gmvm::value::Value;

fn load() -> (mkboot::Game, gmdata::stream::Stream) {
    let path = executable().expect("MONKEYSTORY_EXE must be set (G1: no vacuous skips)");
    mkboot::load(std::path::Path::new(&path)).expect("the game loads")
}

fn enter(game: &mkboot::Game, index: usize) -> World {
    let room = game.rooms[index].as_ref().expect("a room");
    let mut w = mkboot::world(game, room).expect("a world");
    w.current_room = Some(index as i32);
    w
}

/// The title room's live instance as `self`, per `dnd_ops.rs`.
fn world() -> World {
    let (game, _stream) = load();
    let mut w = enter(&game, game.room_order[0] as usize);
    let me = w.live().next().expect("the title has instances").id;
    w.self_id = me;
    w
}

fn real(n: f64) -> Value {
    Value::Real(n)
}

fn call(w: &mut World, name: &str, args: &[Value]) -> Result<Value, gmvm::error::Error> {
    builtins::call(w, name, args)
}

/// FUN_0054bcb4: the record for the Play button is ["15", "0"], so arg 0 is
/// the *steps* and arg 1 the *alarm slot*. A wrong implementation that swaps
/// them would set `alarm[30]` (out of range, ignored) and leave `alarm[3]`
/// untouched, so the assertion kills it.
#[test]
fn set_alarm_takes_steps_then_the_slot() {
    let mut w = world();
    let _before = w
        .get(w.self_id)
        .unwrap()
        .alarm(3)
        .expect("the alarm array is the runtime's shape");
    call(&mut w, "action_set_alarm", &[real(30.0), real(3.0)]).expect("the action runs");
    let inst = w.get_ref(w.self_id).unwrap();
    assert_eq!(inst.alarm(3), Some(30), "alarm 3 fires in 30 steps");
    assert_eq!(
        inst.alarm(4),
        w.get_ref(w.self_id).unwrap().alarm(4),
        "the neighbouring slot is untouched"
    );
}

/// The same rounding applies to the DnD action: `table_0054bcb4` rounds the
/// evaluated steps through `FUN_00403498` before the write, so truncation set a
/// fractional step one short.
#[test]
fn set_alarm_rounds_the_steps_to_the_nearest_even_integer() {
    let mut w = world();
    call(&mut w, "action_set_alarm", &[real(30.6), real(2.0)]).expect("the action runs");
    let inst = w.get_ref(w.self_id).unwrap();
    assert_eq!(inst.alarm(2), Some(31), "30.6 rounds up");
}

/// `table_0054bcb4` rounds the slot too, then `FUN_004ab35c`'s range check
/// rejects negatives. The old cast turned 2.6 into slot 2 and -0.6 into slot
/// 0, writing the wrong alarm both times.
#[test]
fn set_alarm_rounds_the_slot_and_rejects_negative_slots() {
    let mut w = world();
    call(&mut w, "action_set_alarm", &[real(30.0), real(2.6)]).expect("the action runs");
    assert_eq!(
        w.get_ref(w.self_id).unwrap().alarm(3),
        Some(30),
        "2.6 rounds to slot 3"
    );

    let before = w.get_ref(w.self_id).unwrap().alarm(0);
    call(&mut w, "action_set_alarm", &[real(20.0), real(-0.6)]).expect("the action runs");
    assert_eq!(
        w.get_ref(w.self_id).unwrap().alarm(0),
        before,
        "-0.6 rounds to -1 and is out of range; it must not truncate to slot 0"
    );
}

/// `action_sprite_set` (FUN_0054b98c) takes (sprite, subimage, speed): a wrong
/// implementation that puts the subimage in `image_speed` (or reads the
/// subimage as an index) is killed by the distinct sprite/subimage/speed
/// triple.
#[test]
fn sprite_set_sets_the_index_the_subimage_and_the_speed() {
    let mut w = world();
    call(
        &mut w,
        "action_sprite_set",
        &[real(7.0), real(3.0), real(0.5)],
    )
    .expect("the action runs");
    let inst = w.get_ref(w.self_id).unwrap();
    assert_eq!(inst.sprite_index, 7, "the sprite index");
    assert_eq!(inst.image_index, 3.0, "starts on subimage 3");
    assert_eq!(inst.image_speed, 0.5, "at half speed");
}

/// `FUN_004e55b4` refuses a sprite that is not in the resource table and does
/// not write it; `table_0054b98c` still writes the sub-image and speed after
/// the refusal. The old handler assigned the missing index too.
#[test]
fn sprite_set_refuses_a_missing_sprite_but_still_sets_the_subimage() {
    let mut w = world();
    let missing = w.sprites.keys().next_back().copied().unwrap_or(-1) + 1;
    w.get(w.self_id).unwrap().sprite_index = 7;
    call(
        &mut w,
        "action_sprite_set",
        &[real(missing as f64), real(3.0), real(0.5)],
    )
    .expect("the action runs");
    let inst = w.get_ref(w.self_id).unwrap();
    assert_eq!(inst.sprite_index, 7, "the missing sprite is not assigned");
    assert_eq!(
        inst.image_index, 3.0,
        "the table still writes the sub-image"
    );
    assert_eq!(inst.image_speed, 0.5, "and the speed");
}

/// The table gates the image-index copy on `0.0 <= subimage` (the zero word at
/// `0x54b9d4`), but copies the speed unconditionally. The old handler put a
/// negative sub-image into the animation anyway.
#[test]
fn sprite_set_keeps_the_image_index_for_a_negative_subimage() {
    let mut w = world();
    {
        let mut inst = w.get(w.self_id).unwrap();
        inst.sprite_index = 7;
        inst.image_index = 4.0;
        inst.image_speed = 0.0;
    }
    call(
        &mut w,
        "action_sprite_set",
        &[real(7.0), real(-1.5), real(0.5)],
    )
    .expect("the action runs");
    let inst = w.get_ref(w.self_id).unwrap();
    assert_eq!(inst.image_index, 4.0, "a negative sub-image is not copied");
    assert_eq!(inst.image_speed, 0.5, "the speed is copied regardless");
}

/// `table_0054b98c` rounds the sprite argument through `FUN_00403498` before
/// `FUN_004e55b4` sets it. The old cast selected sprite 1 for 1.6.
#[test]
fn sprite_set_rounds_the_sprite_index() {
    let mut w = world();
    call(
        &mut w,
        "action_sprite_set",
        &[real(1.6), real(0.0), real(0.0)],
    )
    .expect("the action runs");
    assert_eq!(
        w.get_ref(w.self_id).unwrap().sprite_index,
        2,
        "1.6 rounds to sprite 2"
    );
}

/// `action_move_to` (CAction+0x4c) is absolute while the record's relative
/// flag is clear and an offset while it is set: the walking events use
/// ("4+(spdb/5)", "0") with the flag set. A wrong implementation that ignores
/// the flag — either always absolute or always relative — fails one half.
#[test]
fn move_to_is_absolute_and_then_relative() {
    let mut w = world();
    if let Ok(mut inst) = w.get(w.self_id) {
        inst.x = 100.0;
        inst.y = 50.0;
    }
    w.action_relative = false;
    call(&mut w, "action_move_to", &[real(40.0), real(60.0)]).expect("the action runs");
    let inst = w.get_ref(w.self_id).unwrap();
    assert_eq!(
        (inst.x, inst.y),
        (40.0, 60.0),
        "absolute: exactly the asked position"
    );

    w.action_relative = true;
    call(&mut w, "action_move_to", &[real(10.0), real(5.0)]).expect("the action runs");
    let inst = w.get_ref(w.self_id).unwrap();
    assert_eq!(
        (inst.x, inst.y),
        (50.0, 65.0),
        "relative: an offset from it"
    );
}

/// `action_set_gravity` takes (direction, gravity) and writes exactly those
/// two fields; `action_set_vspeed` writes only the vertical speed. A wrong
/// implementation that stores the direction in `gravity` (the old handler)
/// is killed by the distinct pair.
#[test]
fn the_speed_setters_write_only_their_own_field() {
    let mut w = world();
    call(&mut w, "action_set_vspeed", &[real(-3.0)]).expect("the action runs");
    call(&mut w, "action_set_gravity", &[real(90.0), real(0.5)]).expect("the action runs");
    let inst = w.get_ref(w.self_id).unwrap();
    assert_eq!(inst.vspeed, -3.0, "the vertical speed");
    assert_eq!(inst.gravity, 0.5, "and the gravity");
    assert_eq!(inst.gravity_direction, 90.0, "and its direction");
    assert_eq!(inst.hspeed, 0.0, "the horizontal speed is untouched");
}

/// `FUN_0054af68`: the relative branch adds the direction to
/// `gravity_direction` and the magnitude to `gravity`; only the absolute branch
/// replaces them. The old handler always replaced, so a relative action lost
/// both old fields.
#[test]
fn relative_gravity_adds_both_fields() {
    let mut w = world();
    {
        let mut inst = w.get(w.self_id).unwrap();
        inst.gravity_direction = 90.0;
        inst.gravity = 0.5;
    }
    w.action_relative = true;
    call(&mut w, "action_set_gravity", &[real(180.0), real(0.25)]).expect("the action runs");
    let inst = w.get_ref(w.self_id).unwrap();
    assert_eq!(inst.gravity_direction, 270.0, "the direction adds");
    assert_eq!(inst.gravity, 0.75, "the magnitude adds");
}

/// `action_set_vspeed(0)` with `hspeed == 0` goes through the vspeed setter
/// `FUN_004ab310` into `FUN_004aade8`, whose both-zero branch (`0x4aae4f`)
/// stores `direction = 0`; the getter `FUN_00523998` reads that stored field.
/// The speed setter is the other path: `FUN_004ab2a8` calls `FUN_004aafe0`,
/// which writes only the components, so `speed = 0` keeps the heading. Kills
/// a port that treats both stops as one.
#[test]
fn a_both_zero_component_refresh_stores_direction_zero() {
    let mut w = world();
    call(&mut w, "action_set_vspeed", &[real(12.0)]).expect("the action runs");
    assert_eq!(w.get_ref(w.self_id).unwrap().direction(), 270.0, "falling");
    call(&mut w, "action_set_vspeed", &[real(0.0)]).expect("the action runs");
    assert_eq!(
        w.get_ref(w.self_id).unwrap().direction(),
        0.0,
        "the both-zero refresh stores 0, not the last heading"
    );

    let mut w = world();
    call(&mut w, "action_set_vspeed", &[real(12.0)]).expect("the action runs");
    assert!(
        w.get(w.self_id).unwrap().set("speed", &real(0.0)),
        "the speed variable is one the instance carries"
    );
    assert_eq!(
        w.get_ref(w.self_id).unwrap().direction(),
        270.0,
        "speed = 0 goes through FUN_004aafe0 and keeps the stored direction"
    );
}

/// `action_font` (FUN_0054e9f8) sets both the font and, from its second
/// parameter, the alignment. A wrong implementation that sets the alignment
/// from the font parameter is killed by the distinct (5, 2) pair.
#[test]
fn font_sets_the_face_and_the_alignment() {
    let mut w = world();
    w.draw.state.halign = 0;
    call(&mut w, "action_font", &[real(5.0), real(2.0)]).expect("the action runs");
    assert_eq!(w.draw.state.font, 5, "the face");
    assert_eq!(w.draw.state.halign, 2, "right-aligned");
    assert_eq!(w.draw.state.colour, 0x00FF_FFFF, "the colour is untouched");
    // FUN_00549710 clamps any other alignment value to left. The game's
    // SCOREKEEP records `action_font(3, 4)`, which must not become halign 4.
    call(&mut w, "action_font", &[real(3.0), real(4.0)]).expect("the action runs");
    assert_eq!(
        w.draw.state.halign, 0,
        "4 clamps to left, like FUN_00549710"
    );
}

/// `action_draw_variable` (FUN_0054ce34) draws its first parameter, an
/// expression, at the asked position, with the draw state's font and
/// alignment. A wrong implementation that draws the x coordinate as the text,
/// or that drops the position, is killed.
#[test]
fn draw_variable_writes_the_expression_at_the_position() {
    let mut w = world();
    w.draw.state.font = 4;
    w.draw.state.halign = 1;
    call(
        &mut w,
        "action_draw_variable",
        &[Value::Str("7.5".into()), real(10.0), real(20.0)],
    )
    .expect("the action runs");
    let last = w.draw.ops.last().expect("a draw was recorded");
    match last {
        gmrt::draw::Op::Text {
            font,
            text,
            x,
            y,
            halign,
            ..
        } => {
            assert_eq!(text, "7.5", "the value, not a coordinate");
            assert_eq!((*x, *y), (10.0, 20.0), "at the asked position");
            assert_eq!((*font, *halign), (4, 1), "in the current draw state");
        }
        other => panic!("a text op, got {other:?}"),
    }
}
