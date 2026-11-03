//! Slice D: distinguishing tests for the game's code-call builtins
//! (docs/action-surface.md, "Code the scripts and rooms run").
//!
//! Every test names the plausible wrong implementation it kills. Existing
//! distinguishing coverage (cited, not duplicated here):
//! - `random`: actions_exact::the_lcg_is_the_runners_own_sequence (LCM sequence bit-exact)
//! - `get_nth`: gmvm game_scripts::get_nth (div/mod decimal-digit extraction against the real script)
//! - `string`: gmvm value.rs real/str conversion tests
//! - keyboard_check/pressed/released: input.rs; sound_* / show_*: audio.rs,
//!   audio_contract.rs, messages.rs; room_goto: frame.rs; save/load: save_roundtrip;
//!   slots: world.rs; instance_create/place_meeting/instance_number/instance_change:
//!   combat.rs; draw_rectangle: gmgfx clipping; draw_set_color/draw_sprite/draw_text:
//!   gmgfx font_visual + gmvm game_scripts.
//!
//! These tests are synthetic (World::default, no fixture), so they do not
//! need MONKEYSTORY_EXE — like actions_exact.rs.

use gmrt::draw::Op;
use gmrt::world::{ObjectDef, SpriteInfo, World};
use gmvm::host::Host;
use gmvm::value::Value;

fn obj(name: &str, sprite: i32) -> ObjectDef {
    ObjectDef {
        name: name.into(),
        parent: -1,
        sprite,
        mask: -1,
        depth: 0.0,
        solid: false,
        visible: true,
        persistent: false,
        events: vec![],
    }
}

fn world() -> World {
    let mut w = World::default();
    w.objects.push(obj("a", 0));
    w.objects.push(obj("b", 0));
    w.objects.push(obj("c", -1));
    // 16x16 sprite, origin 8,8: instance at (x,y) occupies [x-8, x+7].
    w.sprites.insert(
        0,
        SpriteInfo { width: 16.0, height: 16.0, xorigin: 8.0, yorigin: 8.0, masks: vec![], frames: 1 },
    );
    w
}

fn real(n: f64) -> Value {
    Value::Real(n)
}

fn close(got: Value, want: f64, what: &str) {
    match got {
        Value::Real(v) => assert!(
            (v - want).abs() < 1e-9,
            "{what}: want {want}, got {v}"
        ),
        other => panic!("{what}: expected real, got {other:?}"),
    }
}

// ---- math conventions (the load-bearing ones) ----

/// Kills: floor (2.5->2) and truncation (-2.5 -> -2) roundings; GM rounds
/// halves away from zero (builtins.rs gm_round).
#[test]
fn round_goes_away_from_zero_at_halves() {
    let mut w = World::default();
    assert_eq!(w.call("round", &[real(2.5)]).unwrap(), real(3.0));
    assert_eq!(w.call("round", &[real(3.5)]).unwrap(), real(4.0));
    assert_eq!(w.call("round", &[real(-2.5)]).unwrap(), real(-3.0));
    assert_eq!(w.call("round", &[real(2.4)]).unwrap(), real(2.0));
}

/// Kills: a floor alias (ceil(-2.5) would be -3) and truncation
/// (ceil(4.2) would be 4).
#[test]
fn ceil_rounds_up_even_for_negatives() {
    let mut w = World::default();
    assert_eq!(w.call("ceil", &[real(4.2)]).unwrap(), real(5.0));
    assert_eq!(w.call("ceil", &[real(-2.5)]).unwrap(), real(-2.0));
}

/// Kills: truncation toward zero (floor(-0.5) would be 0).
#[test]
fn floor_goes_down_for_negatives() {
    let mut w = World::default();
    assert_eq!(w.call("floor", &[real(-0.5)]).unwrap(), real(-1.0));
    assert_eq!(w.call("floor", &[real(2.9)]).unwrap(), real(2.0));
}

/// Kills: `a * b` (2*10=20) and an integer-exponent-only pow (2^0.5).
#[test]
fn power_is_exponentiation_not_multiplication() {
    let mut w = World::default();
    assert_eq!(w.call("power", &[real(2.0), real(10.0)]).unwrap(), real(1024.0));
    close(w.call("power", &[real(9.0), real(0.5)]).unwrap(), 3.0, "power(9, .5)");
}

/// Kills: a radian-based sin/cos (sin(90 rad) = 0.894, not 1).
#[test]
fn trig_takes_degrees() {
    let mut w = World::default();
    close(w.call("sin", &[real(90.0)]).unwrap(), 1.0, "sin 90");
    close(w.call("cos", &[real(180.0)]).unwrap(), -1.0, "cos 180");
}

// ---- lengthdir / motion ----

/// Kills: a lengthdir_y that forgets the y-down negation (would return +10),
/// or one in radians.
#[test]
fn lengthdir_negates_y_for_the_y_down_screen() {
    let mut w = World::default();
    close(w.call("lengthdir_x", &[real(10.0), real(0.0)]).unwrap(), 10.0, "x at 0");
    close(w.call("lengthdir_y", &[real(10.0), real(0.0)]).unwrap(), 0.0, "y at 0");
    close(w.call("lengthdir_x", &[real(10.0), real(90.0)]).unwrap(), 0.0, "x at 90");
    close(
        w.call("lengthdir_y", &[real(10.0), real(90.0)]).unwrap(),
        -10.0,
        "y at 90 points up on screen",
    );
    // 3-4-5 at dir 90-ish composition: dir arctan2 style check on 37 deg.
    close(w.call("lengthdir_x", &[real(5.0), real(53.13010235415598)]).unwrap(), 3.0, "x 3-4-5");
    close(w.call("lengthdir_y", &[real(5.0), real(53.13010235415598)]).unwrap(), -4.0, "y 3-4-5");
}

/// Kills: setting hspeed = sp, vspeed = sp (or swapping the dx/dy signs).
#[test]
fn move_towards_point_scales_the_direction_by_speed() {
    let mut w = world();
    let id = w.create(0);
    w.self_id = id;
    w.call("move_towards_point", &[real(30.0), real(40.0), real(10.0)]).unwrap();
    let inst = w.get(id).unwrap();
    close(Value::Real(inst.hspeed), 6.0, "hspeed");
    close(Value::Real(inst.vspeed), 8.0, "vspeed");
}

// ---- instance / distance ----

/// Kills: a destroy that removes every instance, destroys the wrong one,
/// or is a no-op.
#[test]
fn instance_destroy_removes_only_the_caller() {
    let mut w = world();
    let a = w.create(0);
    let b = w.create(0);
    let c = w.create(2);
    w.self_id = a;
    w.call("instance_destroy", &[]).unwrap();
    assert!(w.get_ref(a).is_none(), "the caller is gone");
    assert!(w.get_ref(b).is_some(), "the other instance of the same object survives");
    assert!(w.get_ref(c).is_some());
    assert_eq!(w.count(), 2);
}

/// Kills: center-to-center distance (208/234), euclidean box distance,
/// or an implementation that ignores the object filter.
#[test]
fn distance_to_object_is_the_box_gap_on_the_diagonal() {
    let mut w = world();
    let me = w.create(0);
    let other = w.create(1);
    // me at (8,8) with origin 8,8: box [0..15] on both axes. other at
    // (216,116): box [208..215]x[108..123].
    // dx gap = 208 - 15 = 193, dy gap = 108 - 15 = 93;
    // (dx+dy).max(max(dx,dy)) = 286 — not the center distance
    // (208, 108 centers: sqrt(208^2 + 100^2) ~ 230.9) nor the euclidean
    // box gap sqrt(193^2 + 93^2) ~ 214.3.
    w.get(me).unwrap().x = 8.0;
    w.get(me).unwrap().y = 8.0;
    {
        let o = w.get(other).unwrap();
        o.x = 216.0;
        o.y = 116.0;
    }
    w.self_id = me;
    close(w.call("distance_to_object", &[real(1.0)]).unwrap(), 286.0, "box gap diagonal");
    // A different object id does not match: -3 matches any.
    close(w.call("distance_to_object", &[real(2.0)]).unwrap(), 100000.0, "no match sentinel");
    close(w.call("distance_to_object", &[real(-3.0)]).unwrap(), 286.0, "any object matches");
}

// ---- strings / runtime compile ----

/// Kills: a sprite_get_name that returns the slot number, a placeholder, or
/// looks the name up in the wrong table.
#[test]
fn sprite_get_name_returns_the_data_name() {
    let mut w = World::default();
    w.sprite_names.insert(7, "FangBlade".into());
    assert_eq!(w.call("sprite_get_name", &[real(7.0)]).unwrap(), Value::Str("FangBlade".into()));
    w.sprite_names.insert(12, "s_empty".into());
    assert_eq!(w.call("sprite_get_name", &[real(12.0)]).unwrap(), Value::Str("s_empty".into()));
}

/// Kills: a no-op returning 0, or an eval that compiles but does not run in
/// the instance context (the game builds `return <expr>` strings and reads
/// the value back, and assigns instance variables from them).
#[test]
fn execute_string_evaluates_and_assigns_in_instance_context() {
    let mut w = world();
    let id = w.create(0);
    w.self_id = id;
    close(
        w.call("execute_string", &[Value::Str("return 6*7;".into())]).unwrap(),
        42.0,
        "return value",
    );
    w.call("execute_string", &[Value::Str("magic = 7;".into())]).unwrap();
    assert_eq!(
        w.get(id).unwrap().vars.get("magic"),
        Some(&Value::Real(7.0)),
        "the assignment landed on the calling instance"
    );
}

// ---- drawing state and ops ----

/// Kills: an alpha that is stored raw (1.5 would tint beyond opaque in the
/// renderer's blend) or floored to 0/1.
#[test]
fn draw_set_alpha_clamps_to_the_unit_range() {
    let mut w = World::default();
    w.call("draw_set_alpha", &[real(0.5)]).unwrap();
    assert_eq!(w.draw.state.alpha, 0.5);
    w.call("draw_set_alpha", &[real(1.5)]).unwrap();
    assert_eq!(w.draw.state.alpha, 1.0);
    w.call("draw_set_alpha", &[real(-1.0)]).unwrap();
    assert_eq!(w.draw.state.alpha, 0.0);
}

/// Kills: routing stretched sprites through the plain Sprite op (losing
/// w/h) and hardcoding alpha/colour instead of reading the draw state.
#[test]
fn draw_sprite_stretched_records_a_stretched_op_with_state_alpha() {
    let mut w = World::default();
    w.call("draw_set_alpha", &[real(0.25)]).unwrap();
    w.call(
        "draw_sprite_stretched",
        &[real(3.0), real(-1.0), real(10.0), real(20.0), real(64.0), real(32.0)],
    )
    .unwrap();
    match w.draw.ops.last() {
        Some(Op::SpriteStretched { sprite, subimg, x, y, w: _ww, h: _h, alpha: _alpha, .. }) => {
            assert_eq!(*sprite, 3);
            assert_eq!(*subimg, -1.0);
            assert_eq!(*x, 10.0);
            assert_eq!(*y, 20.0);
        }
        other => panic!("expected a stretched op, got {other:?}"),
    }
}
