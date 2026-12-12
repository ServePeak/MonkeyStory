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
        events: vec![].into(),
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

fn real(n: f64) -> Value {
    Value::Real(n)
}

fn close(got: Value, want: f64, what: &str) {
    match got {
        Value::Real(v) => assert!((v - want).abs() < 1e-9, "{what}: want {want}, got {v}"),
        other => panic!("{what}: expected real, got {other:?}"),
    }
}

// ---- math conventions (the load-bearing ones) ----

/// The runner's round() and every integer argument coercion go through the
/// x87 fistp helper, whose rounding mode is round-to-nearest-even:
/// round(2.5) = 2, round(3.5) = 4, round(-2.5) = -2.
#[test]
fn round_goes_to_even_at_halves() {
    let mut w = World::default();
    assert_eq!(w.call("round", &[real(2.5)]).unwrap(), real(2.0));
    assert_eq!(w.call("round", &[real(3.5)]).unwrap(), real(4.0));
    assert_eq!(w.call("round", &[real(-2.5)]).unwrap(), real(-2.0));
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

/// Kills: routing `random` through the runner's integer drawer. GameMaker's
/// `random(1)` is the half-open real interval [0,1), which the game uses for
/// crit and mastery rolls; the integer version always answered 0.
#[test]
fn random_is_real_valued_and_irandom_is_integral() {
    let mut w = World::default();
    let mut saw_fraction = false;
    let mut saw_nonzero = false;
    for _ in 0..64 {
        match w.call("random", &[real(1.0)]).unwrap() {
            Value::Real(v) => {
                assert!((0.0..1.0).contains(&v), "random(1) in [0,1): {v}");
                saw_nonzero |= v != 0.0;
                saw_fraction |= v.fract() != 0.0;
            }
            other => panic!("random returned {other:?}"),
        }
        match w.call("irandom", &[real(1.0)]).unwrap() {
            Value::Real(v) => assert!(v == 0.0 || v == 1.0, "irandom(1) is 0 or 1: {v}"),
            other => panic!("irandom returned {other:?}"),
        }
    }
    assert!(saw_nonzero, "random(1) is not a constant zero");
    assert!(saw_fraction, "random(1) has a fractional part");
    assert_eq!(w.call("random", &[real(0.0)]).unwrap(), real(0.0));
}

/// Kills: the `irandom` zero-range short-circuit. `table_00550680` floors
/// the argument (`FUN_004238e8` is `fistp` under a truncating control word,
/// minus one when the input is negative) and then always calls
/// `FUN_0040338c(floor + 1)`, which advances the LCG even when the only
/// possible answer is 0. `irandom(0.5)` must therefore consume one draw.
#[test]
fn irandom_consumes_a_draw_even_for_a_zero_range() {
    let mut with = World::default();
    assert_eq!(with.call("irandom", &[real(0.5)]).unwrap(), real(0.0));
    let after = match with.call("random", &[real(1.0)]).unwrap() {
        Value::Real(v) => v,
        other => panic!("random returned {other:?}"),
    };

    let mut without = World::default();
    let direct = match without.call("random", &[real(1.0)]).unwrap() {
        Value::Real(v) => v,
        other => panic!("random returned {other:?}"),
    };
    assert_ne!(after, direct, "irandom(0.5) must consume a draw");
}

/// Kills: `a * b` (2*10=20) and an integer-exponent-only pow (2^0.5).
#[test]
fn power_is_exponentiation_not_multiplication() {
    let mut w = World::default();
    assert_eq!(
        w.call("power", &[real(2.0), real(10.0)]).unwrap(),
        real(1024.0)
    );
    close(
        w.call("power", &[real(9.0), real(0.5)]).unwrap(),
        3.0,
        "power(9, .5)",
    );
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
    close(
        w.call("lengthdir_x", &[real(10.0), real(0.0)]).unwrap(),
        10.0,
        "x at 0",
    );
    close(
        w.call("lengthdir_y", &[real(10.0), real(0.0)]).unwrap(),
        0.0,
        "y at 0",
    );
    close(
        w.call("lengthdir_x", &[real(10.0), real(90.0)]).unwrap(),
        0.0,
        "x at 90",
    );
    close(
        w.call("lengthdir_y", &[real(10.0), real(90.0)]).unwrap(),
        -10.0,
        "y at 90 points up on screen",
    );
    // 3-4-5 at dir 90-ish composition: dir arctan2 style check on 37 deg.
    close(
        w.call("lengthdir_x", &[real(5.0), real(53.13010235415598)])
            .unwrap(),
        3.0,
        "x 3-4-5",
    );
    close(
        w.call("lengthdir_y", &[real(5.0), real(53.13010235415598)])
            .unwrap(),
        -4.0,
        "y 3-4-5",
    );
}

/// `table_00551db4`/`table_00551e48` round the component with the x87 round
/// and, when it is within the inline 80-bit `0.0001` constant at
/// `0x551e3c`/`0x551ed4` of the integer, store the integer as a double. So the
/// runner's axis components are exactly `+0.0`, not the `~1e-15` radian-trig
/// residue, and a direction `0.0001` off the axis is snapped as well. The
/// game's thrown banana is positioned from these two calls.
#[test]
fn lengthdir_snaps_a_near_integer_component_to_the_integer() {
    let mut w = World::default();
    let component = |w: &mut World, name: &str, dir: f64| -> f64 {
        let Value::Real(v) = w.call(name, &[real(25.0), real(dir)]).unwrap() else {
            panic!("{name} did not return a real");
        };
        v
    };
    for dir in [90.0, 270.0, 89.9999, 270.0001] {
        let got = component(&mut w, "lengthdir_x", dir);
        assert_eq!(got.to_bits(), 0.0f64.to_bits(), "lengthdir_x(25, {dir})");
    }
    for dir in [0.0, 180.0, 360.0, 0.0001, 179.9999] {
        let got = component(&mut w, "lengthdir_y", dir);
        assert_eq!(got.to_bits(), 0.0f64.to_bits(), "lengthdir_y(25, {dir})");
    }
}

/// Kills: setting hspeed = sp, vspeed = sp (or swapping the dx/dy signs).
#[test]
fn move_towards_point_scales_the_direction_by_speed() {
    let mut w = world();
    let id = w.create(0);
    w.self_id = id;
    w.call("move_towards_point", &[real(30.0), real(40.0), real(10.0)])
        .unwrap();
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
    assert!(
        !w.get_ref(a).map(|i| i.alive).unwrap_or(false),
        "the caller is gone"
    );
    assert!(
        w.get_ref(b).map(|i| i.alive).unwrap_or(false),
        "the other instance of the same object survives"
    );
    assert!(w.get_ref(c).map(|i| i.alive).unwrap_or(false));
    assert_eq!(w.count(), 2);
}

/// Kills: counting object slots instead of live instances (a destroyed
/// instance would still count), and -1/-2 treated as object indices.
#[test]
fn instance_number_counts_only_live_instances() {
    let mut w = world();
    let a = w.create(0);
    let b1 = w.create(1);
    let b2 = w.create(1);
    close(
        w.call("instance_number", &[real(1.0)]).unwrap(),
        2.0,
        "two live b instances",
    );
    // FUN_004e40f0's >=100000 branch is an exact instance id, not an object
    // slot: `with (id)` and `instance_number(id)` must find that one instance.
    close(
        w.call("instance_number", &[real(b2 as f64)]).unwrap(),
        1.0,
        "a concrete instance id",
    );
    close(
        w.call("instance_number", &[real(-3.0)]).unwrap(),
        3.0,
        "all = every live instance",
    );
    w.destroy(b1);
    close(
        w.call("instance_number", &[real(1.0)]).unwrap(),
        1.0,
        "destroyed instance no longer counts",
    );
    // -1 asks about self: 1 while self is alive, 0 once it is gone.
    w.self_id = a;
    close(
        w.call("instance_number", &[real(-1.0)]).unwrap(),
        1.0,
        "self alive",
    );
    w.destroy(a);
    close(
        w.call("instance_number", &[real(-1.0)]).unwrap(),
        0.0,
        "self destroyed",
    );
    // -2 asks about other.
    w.other_id = b2;
    close(
        w.call("instance_number", &[real(-2.0)]).unwrap(),
        1.0,
        "other alive",
    );
    w.destroy(b2);
    close(
        w.call("instance_number", &[real(-2.0)]).unwrap(),
        0.0,
        "other destroyed",
    );
    // An object index with no live instances is 0, not an error.
    close(
        w.call("instance_number", &[real(2.0)]).unwrap(),
        0.0,
        "object c has no instances",
    );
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
    // dx gap = 208 - 15 = 193, dy gap = 108 - 15 = 93. FUN_0055b438 squares
    // both gaps and calls the x87 sqrt, so the answer is
    // sqrt(193^2 + 93^2) = 214.25…, not the Manhattan 286.
    w.get(me).unwrap().x = 8.0;
    w.get(me).unwrap().y = 8.0;
    {
        let mut o = w.get(other).unwrap();
        o.x = 216.0;
        o.y = 116.0;
    }
    w.self_id = me;
    close(
        w.call("distance_to_object", &[real(1.0)]).unwrap(),
        (193.0f64 * 193.0 + 93.0 * 93.0).sqrt(),
        "Euclidean box gap diagonal",
    );
    // A different object id does not match: -3 matches any.
    close(
        w.call("distance_to_object", &[real(2.0)]).unwrap(),
        1000000.0,
        "no match sentinel",
    );
    close(
        w.call("distance_to_object", &[real(-3.0)]).unwrap(),
        (193.0f64 * 193.0 + 93.0 * 93.0).sqrt(),
        "any object matches",
    );
    // The argument is rounded by the x87 round (`FUN_00403498`): 1.5 is
    // object 2, which has no instances — a truncating read would answer
    // object 1's diagonal instead.
    close(
        w.call("distance_to_object", &[real(1.5)]).unwrap(),
        1000000.0,
        "a fractional argument is rounded",
    );
    // `-2` is the event's `other` instance (`FUN_0055b538`'s -2 branch),
    // not "no match": the runner passes it straight to the distance
    // routine (`FUN_0055b438`).
    w.other_id = other;
    close(
        w.call("distance_to_object", &[real(-2.0)]).unwrap(),
        (193.0f64 * 193.0 + 93.0 * 93.0).sqrt(),
        "other instance distance",
    );
    // A null other answers the sentinel, as `FUN_0055b438` does.
    w.other_id = 0;
    close(
        w.call("distance_to_object", &[real(-2.0)]).unwrap(),
        1000000.0,
        "no other instance",
    );
}

// ---- strings / runtime compile ----

/// Kills: a sprite_get_name that returns the slot number, a placeholder, or
/// looks the name up in the wrong table.
#[test]
fn sprite_get_name_returns_the_data_name() {
    let mut w = World::default();
    w.sprite_names.insert(7, "FangBlade".into());
    assert_eq!(
        w.call("sprite_get_name", &[real(7.0)]).unwrap(),
        Value::Str("FangBlade".into())
    );
    w.sprite_names.insert(12, "s_empty".into());
    assert_eq!(
        w.call("sprite_get_name", &[real(12.0)]).unwrap(),
        Value::Str("s_empty".into())
    );
}

/// The game builds sprite names at runtime and resolves them through
/// `execute_string`: `SPR = string(sprite_get_name(Monkey.sprite_index)) +
/// "C"; SIR = execute_string("return " + string(SPR))`. In GML a resource
/// name is a compile-time identifier for its slot (`MonkeyC` -> index), so a
/// bare identifier must resolve through the resource table, not default to 0.
/// Kills: an execute_string that only knows instance variables, or a resource
/// table that holds objects but not sprites.
#[test]
fn execute_string_resolves_a_sprite_asset_name() {
    let mut w = world();
    let id = w.create(0);
    w.self_id = id;
    w.sprite_names.insert(7, "Monkey".into());
    // The slot the constructed name must resolve to; deliberately not an
    // instance variable and not the calling object's sprite.
    w.resources.insert("MonkeyC".into(), 7.0);
    let name = match w.call("sprite_get_name", &[real(7.0)]).unwrap() {
        Value::Str(s) => s.to_string(),
        other => panic!("sprite_get_name must return the name, got {other:?}"),
    };
    let source = format!("return {name}C;");
    assert_eq!(
        w.call("execute_string", &[Value::Str(source.as_str().into())])
            .unwrap(),
        Value::Real(7.0),
        "the constructed sprite name resolves to its slot"
    );
}

/// `point_distance`/`point_direction` are not in the game's static GML (only
/// reachable through hand-written execute_string), so these pin the runner's
/// conventions: Euclidean distance via `table_00551c84` -> `FUN_00403488`
/// (`fld tbyte; fsqrt`), and the counterclockwise, y-down direction from
/// `FUN_00551cc8` (fpatan, then 360-angle for a positive angle), including
/// its hard-coded dx == 0 axis results. Kills: a y-up direction, a clockwise
/// direction, and a point_distance that forgets the square root.
#[test]
fn point_distance_and_direction_use_the_gm_trig_conventions() {
    let mut w = world();
    close(
        w.call(
            "point_distance",
            &[real(0.0), real(0.0), real(3.0), real(4.0)],
        )
        .unwrap(),
        5.0,
        "3-4-5 distance",
    );
    close(
        w.call(
            "point_direction",
            &[real(0.0), real(0.0), real(10.0), real(0.0)],
        )
        .unwrap(),
        0.0,
        "right is 0",
    );
    close(
        w.call(
            "point_direction",
            &[real(0.0), real(0.0), real(0.0), real(-10.0)],
        )
        .unwrap(),
        90.0,
        "up is 90",
    );
    close(
        w.call(
            "point_direction",
            &[real(0.0), real(0.0), real(-10.0), real(0.0)],
        )
        .unwrap(),
        180.0,
        "left is 180",
    );
    close(
        w.call(
            "point_direction",
            &[real(0.0), real(0.0), real(0.0), real(10.0)],
        )
        .unwrap(),
        270.0,
        "down is 270",
    );
    close(
        w.call(
            "point_direction",
            &[real(0.0), real(0.0), real(10.0), real(10.0)],
        )
        .unwrap(),
        315.0,
        "down-right is 315",
    );
    close(
        w.call(
            "point_direction",
            &[real(0.0), real(0.0), real(0.0), real(0.0)],
        )
        .unwrap(),
        0.0,
        "the zero vector is 0",
    );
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
        w.call("execute_string", &[Value::Str("return 6*7;".into())])
            .unwrap(),
        42.0,
        "return value",
    );
    w.call("execute_string", &[Value::Str("magic = 7;".into())])
        .unwrap();
    assert_eq!(
        w.get(id).unwrap().vars.get("magic"),
        Some(&Value::Real(7.0)),
        "the assignment landed on the calling instance"
    );
}

/// Kills: dropping the extra arguments (the game passes values into its
/// runtime-built code) or binding them one slot late.
#[test]
fn execute_string_binds_extra_arguments_as_argument0_n() {
    let mut w = world();
    let id = w.create(0);
    w.self_id = id;
    close(
        w.call(
            "execute_string",
            &[
                Value::Str("return argument0 + argument1;".into()),
                real(5.0),
                real(3.0),
            ],
        )
        .unwrap(),
        8.0,
        "argument0 + argument1",
    );
    w.call(
        "execute_string",
        &[Value::Str("got = argument0;".into()), real(11.0)],
    )
    .unwrap();
    assert_eq!(
        w.get(id).unwrap().vars.get("got"),
        Some(&Value::Real(11.0)),
        "argument0 reached the assignment"
    );
}

// ---- drawing state and ops ----

/// Kills: an in-place object swap (same instance id survives — the runner
/// destroys the old instance and creates a NEW one), a dropped state copy,
/// or a skipped Create event.
#[test]
fn instance_change_creates_a_new_instance_and_copies_state() {
    let mut w = world();
    w.objects[1].depth = 7.0;
    let (def_sprite, def_solid, def_visible, def_depth) = {
        let d = &w.objects[1];
        (d.sprite, d.solid, d.visible, d.depth)
    };
    let old = w.create(0);
    w.self_id = old;
    if let Ok(mut inst) = w.get(old) {
        inst.x = 40.0;
        inst.y = 60.0;
        inst.depth = -3.0;
        inst.sprite_index = -1;
        inst.solid = !def_solid;
        inst.visible = !def_visible;
        inst.last_direction = 123.0;
        inst.alarms[3] = 7;
        inst.image_xscale = 2.0;
        inst.vars.insert("carry".into(), Value::Real(9.0));
    }
    w.call("instance_change", &[real(1.0), real(1.0)]).unwrap();
    assert!(
        !w.get_ref(old).map(|i| i.alive).unwrap_or(false),
        "the old instance is destroyed"
    );
    assert_eq!(w.count(), 1, "exactly one instance remains");
    let replacement = w.live().next().cloned().expect("the replacement is live");
    let new = replacement.id;
    assert_ne!(new, old, "the replacement is a NEW instance id");
    assert_eq!(replacement.object, 1, "it is now object b");
    assert_eq!(replacement.x, 40.0, "position carried over");
    assert_eq!(
        replacement.vars.get("carry"),
        Some(&Value::Real(9.0)),
        "user vars carried over"
    );
    assert_eq!(
        replacement.last_direction, 123.0,
        "the direction is carried over"
    );
    assert_eq!(replacement.alarms[3], 7, "armed alarms are carried over");
    assert_eq!(
        replacement.image_xscale, 2.0,
        "animation state is carried over"
    );
    assert_eq!(
        replacement.sprite_index, def_sprite,
        "the sprite is the new object's"
    );
    assert_eq!(replacement.solid, def_solid, "solidity is the new object's");
    assert_eq!(
        replacement.visible, def_visible,
        "visibility is the new object's"
    );
    assert_eq!(
        replacement.depth, def_depth,
        "depth is the new object's, not the old one's"
    );
    assert_eq!(w.self_id, new, "self follows the new instance");
}

#[test]
fn instance_change_into_a_missing_object_is_an_error() {
    let mut w = world();
    let old = w.create(0);
    w.self_id = old;
    let err = w
        .call("instance_change", &[real(9999.0), real(1.0)])
        .unwrap_err();
    assert!(format!("{err}").contains("non-existing object"), "{err}");
    assert!(
        w.get_ref(old).map(|i| i.alive).unwrap_or(false),
        "the caller survives a rejected change"
    );
}

/// Kills: truncating the object argument. `FUN_0055c888` rounds it through
/// `FUN_00403498` (the x87 `fistp`, ties to even) before `FUN_004e532c` uses
/// the slot, so 1.6 is object 2, not object 1. The game's three calls pass
/// literal slots; this pins the coercion.
#[test]
fn instance_change_rounds_the_object_argument() {
    let mut w = world();
    let old = w.create(0);
    w.self_id = old;
    w.call("instance_change", &[real(1.6), real(0.0)])
        .expect("the change runs");
    let new = w.get_ref(w.self_id).expect("the replacement");
    assert_eq!(new.object, 2, "1.6 rounds to object 2");
}

/// Kills: truncating the object on the DnD path too. `FUN_0054b8d0` reads the
/// object from the argument block at `+0x08`, rounds it through
/// `FUN_00403498`, and only then calls `FUN_004e532c`.
#[test]
fn action_change_object_rounds_the_object_argument() {
    let mut w = world();
    let old = w.create(0);
    w.self_id = old;
    w.call("action_change_object", &[real(1.6), real(0.0)])
        .expect("the action runs");
    let new = w.get_ref(w.self_id).expect("the replacement");
    assert_eq!(new.object, 2, "1.6 rounds to object 2");
}

/// `table_0054b560` rounds the DnD object argument through `FUN_00403498`
/// before `FUN_004afcc4` validates it. The old handler checked and truncated
/// the raw value, so 1.6 created object 1 and 2.6 created object 2.
#[test]
fn action_create_object_rounds_the_object_argument() {
    let mut w = world();
    let me = w.create(0);
    w.self_id = me;

    let id = match w.call("action_create_object", &[real(1.6), real(10.0), real(20.0)]) {
        Ok(Value::Real(id)) => id as i32,
        other => panic!("action_create_object returned {other:?}"),
    };
    assert_eq!(w.get_ref(id).unwrap().object, 2, "1.6 rounds to object 2");

    let before = w.count();
    let err = w
        .call("action_create_object", &[real(2.6), real(0.0), real(0.0)])
        .unwrap_err();
    assert!(format!("{err}").contains("non-existing object"), "{err}");
    assert_eq!(w.count(), before, "2.6 rounds to the missing object 3");
}

/// `table_0054b684` has the same round before `FUN_004afcc4` and the spawn.
/// The old handler truncated 1.6 to object 1 and accepted 2.6 as object 2.
#[test]
fn action_create_object_motion_rounds_the_object_argument() {
    let mut w = world();
    let me = w.create(0);
    w.self_id = me;

    w.call(
        "action_create_object_motion",
        &[real(1.6), real(10.0), real(20.0), real(3.0), real(90.0)],
    )
    .expect("the action runs");
    let spawned = w
        .live()
        .find(|i| i.object == 2)
        .expect("object 2 was created");
    assert_eq!((spawned.x, spawned.y), (10.0, 20.0));

    let before = w.count();
    let err = w
        .call(
            "action_create_object_motion",
            &[real(2.6), real(0.0), real(0.0), real(3.0), real(90.0)],
        )
        .unwrap_err();
    assert!(format!("{err}").contains("non-existing object"), "{err}");
    assert_eq!(w.count(), before, "2.6 rounds to the missing object 3");
}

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

/// `draw_set_color` (`FUN_0055352c`) rounds the argument through
/// `FUN_00403498` before `FUN_0049c9cc` packs the 24-bit colour. Kills the
/// truncating cast: 0.6 selects channel 1, not 0; 2.5 ties to even; and -1
/// keeps the runner's 32-bit wrap, masking to white instead of saturating.
#[test]
fn draw_set_color_rounds_like_the_runner_before_masking() {
    let mut w = World::default();
    w.call("draw_set_color", &[real(0.6)]).unwrap();
    assert_eq!(
        w.draw.state.colour, 1,
        "0.6 rounds to 1, it does not truncate"
    );
    w.call("draw_set_color", &[real(2.5)]).unwrap();
    assert_eq!(
        w.draw.state.colour, 2,
        "ties round to even, as FUN_00403498"
    );
    w.call("draw_set_color", &[real(-1.0)]).unwrap();
    assert_eq!(
        w.draw.state.colour, 0x00FF_FFFF,
        "-1 wraps and masks to white"
    );
}

/// GML `draw_sprite` is the runner's opaque white quad path
/// (`table_00554b10` -> `FUN_004a5a58` -> `FUN_004a3a38`): the latter calls
/// `FUN_004a360c` with 0xffffffff as the vertex colour, and that routine
/// never reads the state argument. Kills the "GML draw_sprite keeps the draw
/// state alpha" reading: the map overlay leaves alpha at 0.75 for the rest of
/// the frame, so every later HitNum/monster sprite was faded in the port.
#[test]
fn draw_sprite_is_opaque_white_and_ignores_the_draw_state() {
    let mut w = World::default();
    w.call("draw_set_alpha", &[real(0.25)]).unwrap();
    w.call("draw_set_color", &[real(0x0000_00FF as f64)])
        .unwrap();
    w.call(
        "draw_sprite",
        &[real(0.0), real(0.0), real(10.0), real(20.0)],
    )
    .unwrap();
    match w.draw.ops.last() {
        Some(Op::Sprite { colour, alpha, .. }) => {
            assert_eq!(*colour, 0x00FF_FFFF, "white, not the draw colour");
            assert_eq!(*alpha, 1.0, "draw_set_alpha is discarded");
        }
        other => panic!("expected a Sprite op, got {other:?}"),
    }
}

/// The runner's plain stretched table (`table_00554f8c` -> `FUN_004a5b34`
/// -> `FUN_004a3ad8`) passes the constant `0xffffff` and the double 1.0
/// where `draw_sprite_stretched_ext` passes its colour/alpha arguments.
/// Kills: routing stretched sprites through the plain Sprite op (losing
/// w/h) and reading `draw_set_alpha`/`draw_set_color` here.
#[test]
fn draw_sprite_stretched_is_opaque_white_and_ignores_the_draw_state() {
    let mut w = World::default();
    let id = w.create(0);
    w.self_id = id;
    w.get(id).unwrap().image_index = 2.0;
    w.call("draw_set_alpha", &[real(0.25)]).unwrap();
    w.call("draw_set_color", &[real(0x0000_00FF as f64)])
        .unwrap();
    w.call(
        "draw_sprite_stretched",
        &[
            real(3.0),
            real(-1.0),
            real(10.0),
            real(20.0),
            real(64.0),
            real(32.0),
        ],
    )
    .unwrap();
    match w.draw.ops.last() {
        Some(Op::SpriteStretched {
            sprite,
            subimg,
            x,
            y,
            w: _ww,
            h: _h,
            colour,
            alpha,
            ..
        }) => {
            assert_eq!(*sprite, 3);
            assert_eq!(*subimg, 2.0, "-1 means the caller's current frame");
            assert_eq!(*x, 10.0);
            assert_eq!(*y, 20.0);
            assert_eq!(*colour, 0x00FF_FFFF, "white, not the draw colour");
            assert_eq!(*alpha, 1.0, "draw_set_alpha is discarded");
        }
        other => panic!("expected a stretched op, got {other:?}"),
    }
}

/// The EXP bar calls `draw_sprite_part(Expfilled,-1,...)`. A negative subimage
/// must resolve to the caller's current frame instead of wrapping to the last
/// frame of the strip.
#[test]
fn draw_sprite_part_with_a_negative_subimage_uses_the_callers_frame() {
    let mut w = World::default();
    let id = w.create(0);
    w.self_id = id;
    w.get(id).unwrap().image_index = 3.0;
    w.call(
        "draw_sprite_part",
        &[
            real(980.0),
            real(-1.0),
            real(0.0),
            real(0.0),
            real(40.0),
            real(14.0),
            real(5.0),
            real(6.0),
        ],
    )
    .unwrap();
    match w.draw.ops.last() {
        Some(Op::SpritePart { subimg, .. }) => assert_eq!(*subimg, 3.0),
        other => panic!("expected a SpritePart op, got {other:?}"),
    }
}

/// `draw_sprite_part` has no colour argument: the runner passes the
/// hard-coded white blend (`table_00554c84` -> `FUN_004a5bf8` ->
/// `FUN_004a3d84`). The game calls
/// `draw_set_color(c_blue)` before it for the MP bar, so a port that reads the
/// draw state here paints the MP/EXP fill blue/green instead of the sprite's
/// own colours.
#[test]
fn draw_sprite_part_uses_white_not_the_draw_state() {
    let mut w = World::default();
    w.call("draw_set_color", &[real(0x0000_00FF as f64)])
        .unwrap();
    w.call(
        "draw_sprite_part",
        &[
            real(980.0),
            real(0.0),
            real(0.0),
            real(0.0),
            real(105.0),
            real(14.0),
            real(10.0),
            real(20.0),
        ],
    )
    .unwrap();
    match w.draw.ops.last() {
        Some(Op::SpritePart { colour, alpha, .. }) => {
            assert_eq!(*colour, 0x00FF_FFFF, "white, not the current draw colour");
            assert_eq!(*alpha, 1.0, "alpha is the draw state (default 1)");
        }
        other => panic!("expected a SpritePart op, got {other:?}"),
    }
}

/// The EXP bar wrapper sets `draw_set_alpha(0.5)` before `draw_sprite_part`,
/// but the plain part table (`table_00554c84` -> `FUN_004a5bf8` ->
/// `FUN_004a3d84`) passes the constant `0xffffff` and the double 1.0, just
/// where `draw_sprite_part_ext` passes its colour/alpha arguments. The
/// wrapper's alpha is therefore discarded, exactly as `draw_sprite` discards
/// the map overlay's 0.75.
#[test]
fn draw_sprite_part_is_opaque_white_and_ignores_the_draw_state() {
    let mut w = World::default();
    w.call("draw_set_alpha", &[real(0.5)]).unwrap();
    w.call(
        "draw_sprite_part",
        &[
            real(980.0),
            real(0.0),
            real(0.0),
            real(0.0),
            real(105.0),
            real(14.0),
            real(10.0),
            real(20.0),
        ],
    )
    .unwrap();
    match w.draw.ops.last() {
        Some(Op::SpritePart { colour, alpha, .. }) => {
            assert_eq!(*colour, 0x00FF_FFFF);
            assert_eq!(*alpha, 1.0, "draw_set_alpha is discarded");
        }
        other => panic!("expected a SpritePart op, got {other:?}"),
    }
}

/// Kills: dropping the colour/alpha arguments of `draw_sprite_part_ext`
/// (falling back to the draw state), and using the wrong argument positions.
#[test]
fn draw_sprite_part_ext_carries_its_own_colour_and_alpha() {
    let mut w = World::default();
    // A non-white draw state: the op must NOT inherit it.
    w.call("draw_set_color", &[real(0x0011_2233 as f64)])
        .unwrap();
    w.call("draw_set_alpha", &[real(0.5)]).unwrap();
    w.call(
        "draw_sprite_part_ext",
        &[
            real(3.0),
            real(2.0), // sprite, subimg
            real(4.0),
            real(5.0), // left, top
            real(6.0),
            real(7.0), // w, h
            real(10.0),
            real(20.0), // x, y
            real(2.0),
            real(3.0), // xscale, yscale
            real(0x00AB_CDEF as f64),
            real(0.25), // colour, alpha
        ],
    )
    .unwrap();
    match w.draw.ops.last() {
        Some(Op::SpritePart {
            sprite,
            subimg,
            left,
            top,
            w: ww,
            h: hh,
            x,
            y,
            xscale,
            yscale,
            colour,
            alpha,
        }) => {
            assert_eq!(*sprite, 3);
            assert_eq!(*subimg, 2.0);
            assert_eq!((*left, *top, *ww, *hh), (4.0, 5.0, 6.0, 7.0));
            assert_eq!((*x, *y), (10.0, 20.0));
            assert_eq!((*xscale, *yscale), (2.0, 3.0));
            assert_eq!(*colour, 0x00AB_CDEF, "its own colour, not the draw state's");
            assert_eq!(*alpha, 0.25, "its own alpha, not the draw state's");
        }
        other => panic!("expected a SpritePart op, got {other:?}"),
    }
}

/// Kills: leaving a negative or out-of-range sub-image unwrapped (the
/// renderer would clamp, drawing the last frame instead of the correct one).
#[test]
fn sprite_draws_wrap_the_sub_image_into_range() {
    let mut w = World::default();
    w.sprites.insert(
        0,
        SpriteInfo {
            width: 8.0,
            height: 8.0,
            xorigin: 0.0,
            yorigin: 0.0,
            masks: vec![],
            frames: 4,
        },
    );
    // -1 is GM's "use the instance's image_index" (0 here), not a wrap.
    for (given, expected) in [(-1.0, 0.0), (4.0, 0.0), (5.0, 1.0), (2.0, 2.0)] {
        w.call(
            "draw_sprite",
            &[real(0.0), real(given), real(0.0), real(0.0)],
        )
        .unwrap();
        match w.draw.ops.last() {
            Some(Op::Sprite { subimg, .. }) => {
                assert_eq!(*subimg, expected, "subimg {given} wraps to {expected}");
            }
            other => panic!("expected a Sprite op, got {other:?}"),
        }
    }
}

/// The GML sprite wrappers round both the sprite slot and the sub-image
/// through the x87 `fistp` helper (0x554b1b/0x554b1e in the plain wrapper,
/// and the same pair in the ext/part/stretched ones), then test the ROUNDED
/// sub-image against zero. The game draws animated bodies with
/// `draw_sprite(sprite_index, image_index, x, y)`, so flooring the raw index
/// draws one frame behind for the first half of every step. Red: subimg 2.4
/// stayed 2.4 (renderer frame 2), 2.6 stayed 2.6 (frame 2, not 3), -0.4 took
/// the instance frame 1 instead of frame 0, sprite 1.6 stayed 1, and
/// draw_sprite_ext kept both raw values.
#[test]
fn gml_sprite_draws_round_the_sprite_and_the_subimage() {
    let mut w = World::default();
    let frame = SpriteInfo {
        width: 8.0,
        height: 8.0,
        xorigin: 0.0,
        yorigin: 0.0,
        masks: vec![],
        frames: 4,
    };
    w.sprites.insert(1, frame.clone());
    w.sprites.insert(2, frame);
    let id = w.create(0);
    w.self_id = id;
    w.get(id).unwrap().image_index = 1.0;
    // 2.4 -> 2, 2.5 -> 2 (ties-even), 2.6 -> 3.
    for (given, expected) in [(2.4, 2.0), (2.5, 2.0), (2.6, 3.0)] {
        w.call(
            "draw_sprite",
            &[real(1.0), real(given), real(0.0), real(0.0)],
        )
        .unwrap();
        match w.draw.ops.last() {
            Some(Op::Sprite { sprite, subimg, .. }) => {
                assert_eq!(*sprite, 1);
                assert_eq!(*subimg, expected, "subimg {given} rounds to {expected}");
            }
            other => panic!("expected a Sprite op, got {other:?}"),
        }
    }
    // Rounding happens before the negative test: -0.4 rounds to 0 and draws
    // frame 0; -0.6 rounds to -1 and takes the instance's frame, floored.
    for (given, expected) in [(-0.4, 0.0), (-0.6, 1.0)] {
        w.call(
            "draw_sprite",
            &[real(1.0), real(given), real(0.0), real(0.0)],
        )
        .unwrap();
        match w.draw.ops.last() {
            Some(Op::Sprite { subimg, .. }) => {
                assert_eq!(*subimg, expected, "subimg {given} draws {expected}")
            }
            other => panic!("expected a Sprite op, got {other:?}"),
        }
    }
    // The sprite slot rounds too: 1.6 is sprite 2, not sprite 1.
    w.call("draw_sprite", &[real(1.6), real(0.0), real(0.0), real(0.0)])
        .unwrap();
    match w.draw.ops.last() {
        Some(Op::Sprite { sprite, .. }) => assert_eq!(*sprite, 2),
        other => panic!("expected a Sprite op, got {other:?}"),
    }
    // draw_sprite_ext shares the conversion.
    w.call(
        "draw_sprite_ext",
        &[
            real(1.6),
            real(2.6),
            real(0.0),
            real(0.0),
            real(1.0),
            real(1.0),
            real(0.0),
            real(0x00FF_FFFF as f64),
            real(1.0),
        ],
    )
    .unwrap();
    match w.draw.ops.last() {
        Some(Op::Sprite { sprite, subimg, .. }) => {
            assert_eq!((*sprite, *subimg), (2, 3.0), "ext rounds both arguments");
        }
        other => panic!("expected a Sprite op, got {other:?}"),
    }
}

/// The DnD `action_draw_sprite` table (0x54e1b8) rounds the sprite slot with
/// the same 0x403498 helper, but compares the RAW sub-image at CAction+0x50
/// with zero (0x54e1f6) and then floors the survivor through FUN_004238e8.
/// Its 40 shipped records all pass -1, so only the sprite rounding changes a
/// shipped draw; the floor keeps the executor faithful for anything else.
/// Red: sprite 1.6 stayed 1 and subimg 1.7 stayed 1.7.
#[test]
fn the_dnd_draw_sprite_rounds_the_sprite_and_floors_the_subimage() {
    let mut w = World::default();
    let frame = SpriteInfo {
        width: 8.0,
        height: 8.0,
        xorigin: 0.0,
        yorigin: 0.0,
        masks: vec![],
        frames: 4,
    };
    w.sprites.insert(1, frame.clone());
    w.sprites.insert(2, frame);
    let id = w.create(0);
    w.self_id = id;
    w.get(id).unwrap().image_index = 2.7;
    w.call(
        "action_draw_sprite",
        &[real(1.6), real(10.0), real(20.0), real(1.7)],
    )
    .unwrap();
    match w.draw.ops.last() {
        Some(Op::Sprite {
            sprite,
            subimg,
            x,
            y,
            ..
        }) => {
            assert_eq!(*sprite, 2, "the sprite slot rounds to nearest");
            assert_eq!(*subimg, 1.0, "the action floors the sub-image");
            assert_eq!((*x, *y), (10.0, 20.0));
        }
        other => panic!("expected a Sprite op, got {other:?}"),
    }
    // -1 (all 40 records) takes the caller's frame, floored: 2.7 -> 2.
    w.call(
        "action_draw_sprite",
        &[real(1.0), real(0.0), real(0.0), real(-1.0)],
    )
    .unwrap();
    match w.draw.ops.last() {
        Some(Op::Sprite { subimg, .. }) => assert_eq!(*subimg, 2.0),
        other => panic!("expected a Sprite op, got {other:?}"),
    }
}

/// `instance_create` is the GML function: absolute coordinates, and the new
/// instance's `xstart`/`ystart` (and previous position) are its spawn point,
/// so a later `action_move_start` returns there, not to (0,0). The old
/// handler briefly treated it as a relative DnD create and left xstart 0.
#[test]
fn instance_create_is_absolute_and_records_the_start_position() {
    let mut w = world();
    let me = w.create(0);
    w.self_id = me;
    if let Ok(mut inst) = w.get(me) {
        inst.x = 400.0;
        inst.y = 300.0;
    }
    w.action_relative = true;
    let id = match w.call("instance_create", &[real(10.0), real(20.0), real(0.0)]) {
        Ok(Value::Real(id)) => id as i32,
        other => panic!("instance_create returned {other:?}"),
    };
    let inst = w.get_ref(id).expect("the new instance");
    assert_eq!((inst.x, inst.y), (10.0, 20.0), "absolute, not 410/320");
    assert_eq!(
        (inst.xstart, inst.ystart),
        (10.0, 20.0),
        "start is the spawn"
    );
    assert_eq!((inst.xprevious, inst.yprevious), (10.0, 20.0));
}

#[test]
fn instance_create_into_a_missing_object_is_an_error() {
    let mut w = world();
    let me = w.create(0);
    w.self_id = me;
    let before = w.count();
    let err = w
        .call("instance_create", &[real(0.0), real(0.0), real(9999.0)])
        .unwrap_err();
    assert!(format!("{err}").contains("non-existing object"), "{err}");
    assert_eq!(w.count(), before, "nothing was created");
}

/// `FUN_0055c7cc` rounds the object through `FUN_00403498` before
/// `FUN_004e523c` validates and constructs it. The old handler truncated and
/// range-checked the raw value, so 1.6 created object 1 and 2.6 created object
/// 2 instead of rejecting rounded object 3.
#[test]
fn instance_create_rounds_the_object_argument() {
    let mut w = world();
    let me = w.create(0);
    w.self_id = me;

    let id = match w.call("instance_create", &[real(0.0), real(0.0), real(1.6)]) {
        Ok(Value::Real(id)) => id as i32,
        other => panic!("instance_create returned {other:?}"),
    };
    assert_eq!(w.get_ref(id).unwrap().object, 2, "1.6 rounds to object 2");

    let id = match w.call("instance_create", &[real(0.0), real(0.0), real(2.5)]) {
        Ok(Value::Real(id)) => id as i32,
        other => panic!("instance_create returned {other:?}"),
    };
    assert_eq!(w.get_ref(id).unwrap().object, 2, "2.5 ties to 2");

    let before = w.count();
    let err = w
        .call("instance_create", &[real(0.0), real(0.0), real(2.6)])
        .unwrap_err();
    assert!(format!("{err}").contains("non-existing object"), "{err}");
    assert_eq!(w.count(), before, "2.6 rounds to the missing object 3");
}

/// `FUN_0055af4c` resolves -1 to the self pointer's object and -2 to the other
/// pointer's object after rounding; only then does it call `FUN_004e49f0`.
#[test]
fn place_meeting_resolves_self_and_other() {
    let mut w = world();
    let me = w.create(0);
    w.self_id = me;
    let mate = w.create(0);
    for id in [me, mate] {
        w.get(id).unwrap().x = 8.0;
        w.get(id).unwrap().y = 8.0;
    }
    assert_eq!(
        w.call("place_meeting", &[real(8.0), real(8.0), real(-1.0)])
            .unwrap(),
        real(1.0),
        "-1 asks for self's object"
    );

    let b = w.create(1);
    w.other_id = b;
    w.get(b).unwrap().x = 8.0;
    w.get(b).unwrap().y = 8.0;
    assert_eq!(
        w.call("place_meeting", &[real(8.0), real(8.0), real(-2.0)])
            .unwrap(),
        real(1.0),
        "-2 asks for other's object"
    );
}

/// The object argument is rounded ties-even before the lookup. The old
/// truncation turned 1.6 into object 1 (b) instead of object 2 (c).
#[test]
fn place_meeting_rounds_the_object_argument() {
    let mut w = world();
    w.objects[2].sprite = 0;
    let me = w.create(0);
    w.self_id = me;
    w.get(me).unwrap().x = 8.0;
    w.get(me).unwrap().y = 8.0;
    let b = w.create(1);
    w.get(b).unwrap().x = 8.0;
    w.get(b).unwrap().y = 8.0;
    let c = w.create(2);
    w.get(c).unwrap().x = 1000.0;
    w.get(c).unwrap().y = 1000.0;

    assert_eq!(
        w.call("place_meeting", &[real(8.0), real(8.0), real(1.6)])
            .unwrap(),
        real(0.0),
        "1.6 rounds to object 2, which is far"
    );

    w.get(b).unwrap().x = 1000.0;
    w.get(b).unwrap().y = 1000.0;
    w.get(c).unwrap().x = 8.0;
    w.get(c).unwrap().y = 8.0;
    assert_eq!(
        w.call("place_meeting", &[real(8.0), real(8.0), real(1.5)])
            .unwrap(),
        real(1.0),
        "1.5 ties to 2, and c is here"
    );
    assert_eq!(
        w.call("place_meeting", &[real(8.0), real(8.0), real(1.6)])
            .unwrap(),
        real(1.0),
        "1.6 rounds to 2, and c is here"
    );
}

/// `table_0054c88c` rounds the DnD object argument through `FUN_00403498`
/// before `FUN_004e49f0` tests the collision. The old cast truncated it, so
/// 1.6 queried object 1 and 2.6 queried object 2.
#[test]
fn action_if_object_rounds_the_object_argument() {
    let mut w = world();
    w.objects[2].sprite = 0;
    let me = w.create(0);
    w.self_id = me;
    w.get(me).unwrap().x = 8.0;
    w.get(me).unwrap().y = 8.0;
    let b = w.create(1);
    w.get(b).unwrap().x = 1000.0;
    w.get(b).unwrap().y = 1000.0;
    let c = w.create(2);
    w.get(c).unwrap().x = 8.0;
    w.get(c).unwrap().y = 8.0;

    assert_eq!(
        w.call("action_if_object", &[real(1.6), real(8.0), real(8.0)])
            .unwrap(),
        real(1.0),
        "1.6 rounds to object 2, which is here"
    );
    assert_eq!(
        w.call("action_if_object", &[real(2.6), real(8.0), real(8.0)])
            .unwrap(),
        real(0.0),
        "2.6 rounds to missing object 3, not object 2"
    );
}

/// `table_0054c674` rounds its object argument before choosing the
/// place_free/place_empty core. The old cast turned 0.6 into object 0, the
/// solid-only branch, so a non-solid instance at the probe was ignored.
#[test]
fn action_if_empty_rounds_the_object_argument() {
    let mut w = world();
    w.objects[2].sprite = 0;
    let me = w.create(0);
    w.self_id = me;
    w.get(me).unwrap().x = 320.0;
    w.get(me).unwrap().y = 240.0;
    let c = w.create(2);
    w.get(c).unwrap().x = 320.0;
    w.get(c).unwrap().y = 240.0;
    assert!(!w.get_ref(c).unwrap().solid, "the instance is not solid");

    assert_eq!(
        w.call("action_if_empty", &[real(320.0), real(240.0), real(0.6)])
            .unwrap(),
        real(0.0),
        "0.6 rounds to object 1, the all-instances branch"
    );
}

/// `string` (`table_00551338`) has two branches: a string argument is copied
/// through, and only a real is formatted. The old numeric-only path made the
/// name-entry code draw `string(amount)` as "0" after the player typed a name.
/// Kills: a draw_text that formats a real with Rust's Display ("12.5") rather
/// than the runner's real-to-string formatter ("12.50").
#[test]
fn draw_text_formats_a_real_like_the_runner() {
    let mut w = World::default();
    w.self_id = w.create(0);
    w.call("draw_text", &[real(0.0), real(0.0), real(12.5)])
        .unwrap();
    match &w.draw.ops[0] {
        Op::Text { text, .. } => assert_eq!(text, "12.50"),
        other => panic!("expected a text op, got {other:?}"),
    }
}

/// `DAT_0058f2b4` (horizontal alignment) holds 0x0 in the shipped image, and
/// the game never calls `draw_set_halign` or the DnD font action. SCOREKEEP's
/// overhead name is therefore drawn LEFT-aligned at `Monkey.x+25`, where the
/// runner's `draw_text` adds only the glyph bearing. The runtime used to
/// rewrite exactly this source string to centre the label, shifting it half a
/// width left of the runner's frame.
#[test]
fn the_overhead_name_draws_left_aligned_at_the_monkey() {
    let mut w = World::default();
    w.objects.push(obj("Monkey", -1));
    let id = w.create(0);
    w.self_id = id;
    w.run_instance_code("x = 100; y = 200; txt = \"Buffy\";")
        .expect("the setup runs");
    w.run_instance_code("draw_text(Monkey.x+25,Monkey.y+69,txt);")
        .expect("the draw runs");
    match &w.draw.ops[0] {
        Op::Text {
            text, x, y, halign, ..
        } => {
            assert_eq!(text, "Buffy");
            assert_eq!(
                (*x, *y),
                (125.0, 269.0),
                "drawn at Monkey.x+25, Monkey.y+69"
            );
            assert_eq!(
                *halign, 0,
                "the runner's default halign is left (DAT_0058f2b4 = 0)"
            );
        }
        other => panic!("expected a text op, got {other:?}"),
    }
}

#[test]
fn string_of_a_string_is_the_same_string() {
    let mut w = World::default();
    let got = w
        .call("string", &[Value::Str("Monkey".into())])
        .expect("string runs");
    assert_eq!(
        got,
        Value::Str("Monkey".into()),
        "the string branch is a copy"
    );
    let got = w.call("string", &[Value::Real(12.0)]).expect("string runs");
    assert_eq!(
        got,
        Value::Str("12".into()),
        "an integral real is formatted without a fraction"
    );
    let got = w.call("string", &[Value::Real(12.5)]).expect("string runs");
    assert_eq!(
        got,
        Value::Str("12.50".into()),
        "a fractional real keeps two decimals"
    );
}

/// `table_00551338` compares the x87-rounded integer against the raw real
/// **exactly**: only an exact integer takes the no-decimals path. A value one
/// ulp off still goes through Delphi's fixed two-decimal formatter. The old
/// `abs(diff) < 1e-9` fast path printed "100" for `100.0000000001`, while the
/// runner prints "100.00" — the decimals a player sees are part of the frame.
#[test]
fn string_only_drops_the_decimals_for_an_exact_integer() {
    let mut w = World::default();
    for (value, expected) in [
        (100.0000000001, "100.00"),
        (-100.0000000001, "-100.00"),
        (1e-10, "0.00"),
    ] {
        let got = w
            .call("string", &[Value::Real(value)])
            .expect("string runs");
        assert_eq!(got, Value::Str(expected.into()), "string({value})");
    }
    // The exact values keep the integer form.
    let got = w
        .call("string", &[Value::Real(100.0)])
        .expect("string runs");
    assert_eq!(
        got,
        Value::Str("100".into()),
        "an exact integer keeps the integer form"
    );
}

/// The hspeed/vspeed setters behind `action_set_hspeed`/`action_set_vspeed`
/// and the GML `hspeed = ...`/`vspeed = ...` writes skip both the store and
/// the direction refresh when the new value equals the stored one:
/// `fld [edx+0xa8]; fcomp [ebp+8]; je 0x4ab309` (0x4ab2e1-0x4ab2ee), and the
/// same guard at 0x4ab315-0x4ab322 for vspeed. `FUN_004aade8`'s both-zero
/// branch stores direction 0, so refreshing a same-value stop would reset a
/// heading the runner keeps. Kills: treating every write as a real change.
#[test]
fn a_same_value_speed_write_keeps_the_stored_heading() {
    let mut w = world();
    let id = w.create(0);
    w.self_id = id;
    {
        let mut inst = w.get(id).unwrap();
        assert!(inst.set("direction", &real(90.0)), "zero-speed heading 90");
        assert_eq!((inst.hspeed, inst.vspeed), (0.0, 0.0));
    }
    w.call("action_set_hspeed", &[real(0.0)])
        .expect("the action runs");
    assert_eq!(
        w.get_ref(id).unwrap().direction(),
        90.0,
        "hspeed = 0 with hspeed already 0: the guarded setter is a no-op"
    );
    w.call("action_set_hspeed", &[real(5.0)])
        .expect("the action runs");
    assert_eq!(
        w.get_ref(id).unwrap().direction(),
        0.0,
        "a real change still refreshes the heading from the components"
    );
}

/// `FUN_0054e9f8` (`action_font`) rounds BOTH parameters through
/// `FUN_00403498` before calling the setters: `fld [ebx+8]; call 0x403498;
/// call 0x5496e0; fld [ebx+0x20]; call 0x403498; call 0x549710`
/// (0x54e9fb-0x54ea14). The GML wrappers round their one parameter the same
/// way (`FUN_00554264` font, `FUN_0055427c` halign, `FUN_00554294` valign),
/// and both alignment setters then clamp anything outside 0/1/2 to left.
/// Kills: the truncating `as i32` cast, which turned 1.6 into centre rather
/// than right and 2.6 into font 2 rather than 3.
#[test]
fn the_font_and_alignment_parameters_round() {
    let mut w = world();
    w.call("action_font", &[real(2.6), real(1.6)])
        .expect("the action runs");
    assert_eq!(
        w.draw.state.font, 3,
        "2.6 rounds to font 3 (truncation gives 2)"
    );
    assert_eq!(
        w.draw.state.halign, 2,
        "1.6 rounds to right (truncation gives centre)"
    );
    w.call("draw_set_font", &[real(2.6)])
        .expect("draw_set_font runs");
    assert_eq!(w.draw.state.font, 3, "the GML wrapper rounds its font too");
    w.call("draw_set_halign", &[real(1.6)])
        .expect("draw_set_halign runs");
    assert_eq!(
        w.draw.state.halign, 2,
        "the GML wrapper rounds its alignment"
    );
    w.call("draw_set_valign", &[real(1.6)])
        .expect("draw_set_valign runs");
    assert_eq!(w.draw.state.valign, 2, "draw_set_valign rounds too");
    // 2.6 rounds to 3, which the setter clamps to left; a truncating cast
    // would keep the in-range 2 and never reach the clamp.
    w.call("draw_set_halign", &[real(2.6)])
        .expect("draw_set_halign runs");
    assert_eq!(
        w.draw.state.halign, 0,
        "3 clamps to left (truncation would keep 2)"
    );
}
