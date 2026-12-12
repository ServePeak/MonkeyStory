//! Platform-agnostic component tests for the runtime's UI-facing seams:
//! the recorded draw list, the message style/hosts, frame timing and the
//! built-in constants table. None of these need a window, a GPU or the game
//! binary, so they run everywhere `cargo test` does.
//!
//! Each test names the regression it kills in a `Kills:` comment.

use gmrt::draw::{DrawList, Op};
use gmrt::message::{Answer, AutoHost, Message, MessageHost, ScriptedHost, Style};
use gmrt::{constants, timing};

fn line(x: f64) -> Op {
    Op::Line {
        x1: x,
        y1: 0.0,
        x2: x,
        y2: 1.0,
        colour: 0,
        alpha: 1.0,
    }
}

/// Kills: `begin` resetting the draw *state* with the op lists. The runner's
/// colour/alpha/font are process globals; the next frame inherits them.
#[test]
fn begin_clears_ops_but_keeps_the_draw_state() {
    let mut list = DrawList::default();
    list.state.colour = 0x0012_3456;
    list.state.alpha = 0.25;
    list.push(line(1.0));
    list.overlay.push(line(2.0));
    list.begin();
    assert!(list.ops.is_empty(), "world ops cleared");
    assert!(list.overlay.is_empty(), "overlay cleared");
    assert_eq!(list.state.colour, 0x0012_3456, "colour persists");
    assert_eq!(list.state.alpha, 0.25, "alpha persists");
}

/// Kills: `push` reordering or dropping calls. Draw order is observable
/// (painter's algorithm), so recording must be strictly append-only.
#[test]
fn push_appends_in_dispatch_order() {
    let mut list = DrawList::default();
    list.push(line(1.0));
    list.push(line(2.0));
    list.push(line(3.0));
    let xs: Vec<f64> = list
        .ops
        .iter()
        .map(|op| match op {
            Op::Line { x1, .. } => *x1,
            _ => panic!("expected a line op"),
        })
        .collect();
    assert_eq!(xs, vec![1.0, 2.0, 3.0]);
}

/// Kills: `implicit_sprite` drawing a negative sprite, or tinting with the
/// draw-colour state. A sprite of -1 draws nothing; colour is full white.
#[test]
fn implicit_sprite_skips_negative_and_draws_white() {
    let mut list = DrawList::default();
    list.state.colour = 0; // black state must not tint the implicit draw
    list.implicit_sprite(-1, 0.0, 0.0, 0.0, 1.0, 1.0, 0.0);
    assert!(list.ops.is_empty(), "sprite -1 draws nothing");
    list.implicit_sprite(7, 2.0, 10.0, 20.0, 1.0, 1.0, 0.0);
    match &list.ops[0] {
        Op::Sprite { sprite, colour, .. } => {
            assert_eq!(*sprite, 7);
            assert_eq!(*colour, 0x00FF_FFFF, "white, not the draw state");
        }
        other => panic!("expected a sprite op, got {other:?}"),
    }
}

/// Kills: `tile` scrambling its fields (source rect vs destination). The
/// renderer blits `sx/sy/w/h` from background `bg` at `(x, y)`.
#[test]
fn tile_records_source_and_destination() {
    let mut list = DrawList::default();
    list.tile(100.0, 50.0, 3, 8, 9, 16, 32);
    match &list.ops[0] {
        Op::Tile {
            bg,
            sx,
            sy,
            w,
            h,
            x,
            y,
        } => {
            assert_eq!((*bg, *sx, *sy, *w, *h), (3, 8, 9, 16, 32));
            assert_eq!((*x, *y), (100.0, 50.0));
        }
        other => panic!("expected a tile op, got {other:?}"),
    }
}

/// Kills: the phase table drifting from the enum. `Phase` discriminants index
/// both `PHASES` and the accumulator array, so counts must agree.
#[test]
fn phase_names_cover_every_phase() {
    assert_eq!(timing::PHASES.len(), 9, "one name per phase discriminant");
    assert_eq!(timing::Phase::EndStepPresent as usize, 8);
}

/// Kills: `add` writing the wrong accumulator slot. The snapshot must show
/// the duration under exactly the phase it was added to.
#[test]
fn timing_add_lands_in_the_named_phase() {
    let before = timing::snapshot();
    timing::add(
        timing::Phase::Collision,
        std::time::Duration::from_micros(7),
    );
    let after = timing::snapshot();
    assert_eq!(
        after[timing::Phase::Collision as usize],
        before[timing::Phase::Collision as usize] + 7_000
    );
    for (i, (a, b)) in before.iter().zip(after.iter()).enumerate() {
        if i != timing::Phase::Collision as usize {
            assert_eq!(a, b, "phase slot {i} untouched");
        }
    }
}

/// Kills: colours folded as RGB instead of the runner's BGR. `c_red` is 255
/// because Direct3D reads the integer as 0x00BBGGRR.
#[test]
fn constant_colours_are_bgr() {
    let table = constants::table();
    assert_eq!(table["c_red"], 255.0);
    assert_eq!(table["c_blue"], 0xFF_0000 as f64);
    assert_eq!(table["c_black"], 0.0);
    assert_eq!(table["c_white"], 0xFF_FFFF as f64);
}

/// Kills: the default message style drifting from what the Load object sets
/// (`message_background`, `message_text_font`, `message_size` before showing).
#[test]
fn the_default_style_is_the_unset_style() {
    let style = Style::default();
    assert_eq!(
        style.background, None,
        "no background until the game sets one"
    );
    assert_eq!(
        (style.width, style.height),
        (320, 120),
        "the runner's fallback box size"
    );
    assert_eq!(
        style.alpha, 1.0,
        "fully opaque until the game sets otherwise"
    );
}

/// Kills: `ScriptedHost` wrapping or panicking once its queue runs out. Tests
/// drive a finite script; exhaustion answers the first button, like AutoHost.
#[test]
fn a_scripted_host_falls_back_to_the_first_button() {
    let mut host = ScriptedHost::new(vec![3]);
    assert_eq!(host.ask(&Message::message("one")), Answer::button(3));
    assert_eq!(host.ask(&Message::message("two")), Answer::button(1));
}

/// Kills: `AutoHost` answering a prompt with a button instead of the game's
/// own default text. `get_string` must return the default it was handed.
#[test]
fn the_auto_host_answers_prompts_with_the_default() {
    let mut host = AutoHost::default();
    let answer = host.ask(&Message::input(
        "name?",
        "Monkey",
        gmrt::message::Input::Text,
    ));
    assert_eq!(
        answer.text, "Monkey",
        "the typed answer carries the default"
    );
}
