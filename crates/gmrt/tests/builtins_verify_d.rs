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
    assert!(!w.get_ref(a).map(|i| i.alive).unwrap_or(false), "the caller is gone");
    assert!(w.get_ref(b).map(|i| i.alive).unwrap_or(false), "the other instance of the same object survives");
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
    close(w.call("instance_number", &[real(1.0)]).unwrap(), 2.0, "two live b instances");
    // FUN_004e40f0's >=100000 branch is an exact instance id, not an object
    // slot: `with (id)` and `instance_number(id)` must find that one instance.
    close(w.call("instance_number", &[real(b2 as f64)]).unwrap(), 1.0, "a concrete instance id");
    close(w.call("instance_number", &[real(-3.0)]).unwrap(), 3.0, "all = every live instance");
    w.destroy(b1);
    close(w.call("instance_number", &[real(1.0)]).unwrap(), 1.0, "destroyed instance no longer counts");
    // -1 asks about self: 1 while self is alive, 0 once it is gone.
    w.self_id = a;
    close(w.call("instance_number", &[real(-1.0)]).unwrap(), 1.0, "self alive");
    w.destroy(a);
    close(w.call("instance_number", &[real(-1.0)]).unwrap(), 0.0, "self destroyed");
    // -2 asks about other.
    w.other_id = b2;
    close(w.call("instance_number", &[real(-2.0)]).unwrap(), 1.0, "other alive");
    w.destroy(b2);
    close(w.call("instance_number", &[real(-2.0)]).unwrap(), 0.0, "other destroyed");
    // An object index with no live instances is 0, not an error.
    close(w.call("instance_number", &[real(2.0)]).unwrap(), 0.0, "object c has no instances");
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
        let o = w.get(other).unwrap();
        o.x = 216.0;
        o.y = 116.0;
    }
    w.self_id = me;
    close(w.call("distance_to_object", &[real(1.0)]).unwrap(), (193.0f64 * 193.0 + 93.0 * 93.0).sqrt(), "Euclidean box gap diagonal");
    // A different object id does not match: -3 matches any.
    close(w.call("distance_to_object", &[real(2.0)]).unwrap(), 1000000.0, "no match sentinel");
    close(w.call("distance_to_object", &[real(-3.0)]).unwrap(), (193.0f64 * 193.0 + 93.0 * 93.0).sqrt(), "any object matches");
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

/// Kills: dropping the extra arguments (the game passes values into its
/// runtime-built code) or binding them one slot late.
#[test]
fn execute_string_binds_extra_arguments_as_argument0_n() {
    let mut w = world();
    let id = w.create(0);
    w.self_id = id;
    close(
        w.call("execute_string", &[
            Value::Str("return argument0 + argument1;".into()),
            real(5.0),
            real(3.0),
        ])
        .unwrap(),
        8.0,
        "argument0 + argument1",
    );
    w.call("execute_string", &[Value::Str("got = argument0;".into()), real(11.0)]).unwrap();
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
    if let Ok(inst) = w.get(old) {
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
    assert!(!w.get_ref(old).map(|i| i.alive).unwrap_or(false), "the old instance is destroyed");
    assert_eq!(w.count(), 1, "exactly one instance remains");
    let replacement = w.live().next().cloned().expect("the replacement is live");
    let new = replacement.id;
    assert_ne!(new, old, "the replacement is a NEW instance id");
    assert_eq!(replacement.object, 1, "it is now object b");
    assert_eq!(replacement.x, 40.0, "position carried over");
    assert_eq!(replacement.vars.get("carry"), Some(&Value::Real(9.0)), "user vars carried over");
    assert_eq!(replacement.last_direction, 123.0, "the direction is carried over");
    assert_eq!(replacement.alarms[3], 7, "armed alarms are carried over");
    assert_eq!(replacement.image_xscale, 2.0, "animation state is carried over");
    assert_eq!(replacement.sprite_index, def_sprite, "the sprite is the new object's");
    assert_eq!(replacement.solid, def_solid, "solidity is the new object's");
    assert_eq!(replacement.visible, def_visible, "visibility is the new object's");
    assert_eq!(replacement.depth, def_depth, "depth is the new object's, not the old one's");
    assert_eq!(w.self_id, new, "self follows the new instance");
}

#[test]
fn instance_change_into_a_missing_object_is_an_error() {
    let mut w = world();
    let old = w.create(0);
    w.self_id = old;
    let err = w.call("instance_change", &[real(9999.0), real(1.0)]).unwrap_err();
    assert!(format!("{err}").contains("non-existing object"), "{err}");
    assert!(w.get_ref(old).map(|i| i.alive).unwrap_or(false), "the caller survives a rejected change");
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

/// Kills: routing stretched sprites through the plain Sprite op (losing
/// w/h) and hardcoding alpha/colour instead of reading the draw state.
#[test]
fn draw_sprite_stretched_records_a_stretched_op_with_state_alpha() {
    let mut w = World::default();
    let id = w.create(0);
    w.self_id = id;
    w.get(id).unwrap().image_index = 2.0;
    w.call("draw_set_alpha", &[real(0.25)]).unwrap();
    w.call(
        "draw_sprite_stretched",
        &[real(3.0), real(-1.0), real(10.0), real(20.0), real(64.0), real(32.0)],
    )
    .unwrap();
    match w.draw.ops.last() {
        Some(Op::SpriteStretched { sprite, subimg, x, y, w: _ww, h: _h, alpha, .. }) => {
            assert_eq!(*sprite, 3);
            assert_eq!(*subimg, 2.0, "-1 means the caller's current frame");
            assert_eq!(*x, 10.0);
            assert_eq!(*y, 20.0);
            assert_eq!(*alpha, 0.25, "draw_set_alpha is used");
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
        &[real(980.0), real(-1.0), real(0.0), real(0.0), real(40.0), real(14.0), real(5.0), real(6.0)],
    )
    .unwrap();
    match w.draw.ops.last() {
        Some(Op::SpritePart { subimg, .. }) => assert_eq!(*subimg, 3.0),
        other => panic!("expected a SpritePart op, got {other:?}"),
    }
}

/// `draw_sprite_part` has no colour argument: the runner passes the
/// hard-coded white blend (`FUN_00540a3c`). The game calls
/// `draw_set_color(c_blue)` before it for the MP bar, so a port that reads the
/// draw state here paints the MP/EXP fill blue/green instead of the sprite's
/// own colours.
#[test]
fn draw_sprite_part_uses_white_not_the_draw_state() {
    let mut w = World::default();
    w.call("draw_set_color", &[real(0x0000_00FF as f64)]).unwrap();
    w.call(
        "draw_sprite_part",
        &[
            real(980.0), real(0.0),
            real(0.0), real(0.0), real(105.0), real(14.0),
            real(10.0), real(20.0),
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

/// The EXP bar wrapper sets `draw_set_alpha(0.5)` before `draw_sprite_part`.
/// A port that hardcodes alpha to 1 (as the first white-blend fix did) makes
/// the EXP strip opaque; alpha still comes from the draw state.
#[test]
fn draw_sprite_part_keeps_the_draw_state_alpha() {
    let mut w = World::default();
    w.call("draw_set_alpha", &[real(0.5)]).unwrap();
    w.call(
        "draw_sprite_part",
        &[
            real(980.0), real(0.0),
            real(0.0), real(0.0), real(105.0), real(14.0),
            real(10.0), real(20.0),
        ],
    )
    .unwrap();
    match w.draw.ops.last() {
        Some(Op::SpritePart { colour, alpha, .. }) => {
            assert_eq!(*colour, 0x00FF_FFFF);
            assert_eq!(*alpha, 0.5, "the draw state's alpha is kept");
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
    w.call("draw_set_color", &[real(0x0011_2233 as f64)]).unwrap();
    w.call("draw_set_alpha", &[real(0.5)]).unwrap();
    w.call(
        "draw_sprite_part_ext",
        &[
            real(3.0), real(2.0),      // sprite, subimg
            real(4.0), real(5.0),      // left, top
            real(6.0), real(7.0),      // w, h
            real(10.0), real(20.0),    // x, y
            real(2.0), real(3.0),      // xscale, yscale
            real(0x00AB_CDEF as f64), real(0.25), // colour, alpha
        ],
    )
    .unwrap();
    match w.draw.ops.last() {
        Some(Op::SpritePart { sprite, subimg, left, top, w: ww, h: hh, x, y, xscale, yscale, colour, alpha }) => {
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
    w.sprites.insert(0, SpriteInfo { width: 8.0, height: 8.0, xorigin: 0.0, yorigin: 0.0, masks: vec![], frames: 4 });
    // -1 is GM's "use the instance's image_index" (0 here), not a wrap.
    for (given, expected) in [(-1.0, 0.0), (4.0, 0.0), (5.0, 1.0), (2.0, 2.0)] {
        w.call("draw_sprite", &[real(0.0), real(given), real(0.0), real(0.0)]).unwrap();
        match w.draw.ops.last() {
            Some(Op::Sprite { subimg, .. }) => {
                assert_eq!(*subimg, expected, "subimg {given} wraps to {expected}");
            }
            other => panic!("expected a Sprite op, got {other:?}"),
        }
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
    if let Ok(inst) = w.get(me) {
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
    assert_eq!((inst.xstart, inst.ystart), (10.0, 20.0), "start is the spawn");
    assert_eq!((inst.xprevious, inst.yprevious), (10.0, 20.0));
}

#[test]
fn instance_create_into_a_missing_object_is_an_error() {
    let mut w = world();
    let me = w.create(0);
    w.self_id = me;
    let before = w.count();
    let err = w.call("instance_create", &[real(0.0), real(0.0), real(9999.0)]).unwrap_err();
    assert!(format!("{err}").contains("non-existing object"), "{err}");
    assert_eq!(w.count(), before, "nothing was created");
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
    w.call("draw_text", &[real(0.0), real(0.0), real(12.5)]).unwrap();
    match &w.draw.ops[0] {
        Op::Text { text, .. } => assert_eq!(text, "12.50"),
        other => panic!("expected a text op, got {other:?}"),
    }
}

#[test]
fn string_of_a_string_is_the_same_string() {
    let mut w = World::default();
    let got = w.call("string", &[Value::Str("Monkey".into())]).expect("string runs");
    assert_eq!(got, Value::Str("Monkey".into()), "the string branch is a copy");
    let got = w.call("string", &[Value::Real(12.0)]).expect("string runs");
    assert_eq!(got, Value::Str("12".into()), "an integral real is formatted without a fraction");
    let got = w.call("string", &[Value::Real(12.5)]).expect("string runs");
    assert_eq!(got, Value::Str("12.50".into()), "a fractional real keeps two decimals");
}
