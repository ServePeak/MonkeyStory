//! Input: the key-state table the runner reads.

use gmrt::frame::Input;
use gmrt::world::World;
use gmvm::host::{Host, Who};
use gmvm::value::Value;

fn r(v: f64) -> Value {
    Value::Real(v)
}

fn held(keys: &[u32]) -> Input {
    Input { keys: keys.to_vec(), ..Input::empty() }
}

fn with_mouse(buttons: &[u32]) -> Input {
    Input { mouse: buttons.to_vec(), ..Input::empty() }
}

#[test]
fn a_held_key_is_checkable_and_a_released_key_is_not() {
    let mut w = World::default();
    w.set_input(held(&[37]));
    assert_eq!(w.call("keyboard_check", &[r(37.0)]).unwrap(), r(1.0));
    assert_eq!(w.call("keyboard_check", &[r(39.0)]).unwrap(), r(0.0));
    w.set_input(held(&[]));
    assert_eq!(w.call("keyboard_check", &[r(37.0)]).unwrap(), r(0.0));
    assert_eq!(w.call("keyboard_check_released", &[r(37.0)]).unwrap(), r(1.0));
}

#[test]
fn pressed_is_the_edge_between_frames() {
    let mut w = World::default();
    // Frame 1: the key appears, so it is pressed this frame.
    w.set_input(held(&[37]));
    assert_eq!(w.call("keyboard_check_pressed", &[r(37.0)]).unwrap(), r(1.0));
    // Frame 2: still held, but no longer a fresh press.
    w.set_input(held(&[37]));
    assert_eq!(w.call("keyboard_check_pressed", &[r(37.0)]).unwrap(), r(0.0));
    assert_eq!(w.call("keyboard_check", &[r(37.0)]).unwrap(), r(1.0));
}

#[test]
fn key_codes_are_rounded_and_out_of_range_is_nothing() {
    let mut w = World::default();
    w.set_input(held(&[37]));
    assert_eq!(w.call("keyboard_check", &[r(36.6)]).unwrap(), r(1.0), "rounded to 37");
    assert_eq!(w.call("keyboard_check", &[r(-1.0)]).unwrap(), r(0.0));
    assert_eq!(w.call("keyboard_check", &[r(300.0)]).unwrap(), r(0.0));
}

/// vk_nokey (0) is 1 when NOTHING is held; vk_anykey (1) is 1 when anything
/// is. Both scan the same 256-entry table the runner indexes.
#[test]
fn vk_nokey_and_vk_anykey_scan_the_table() {
    let mut w = World::default();
    w.set_input(held(&[]));
    assert_eq!(w.call("keyboard_check", &[r(0.0)]).unwrap(), r(1.0), "vk_nokey with nothing held");
    assert_eq!(w.call("keyboard_check", &[r(1.0)]).unwrap(), r(0.0), "vk_anykey with nothing held");
    w.set_input(held(&[37]));
    assert_eq!(w.call("keyboard_check", &[r(0.0)]).unwrap(), r(0.0), "vk_nokey with a key held");
    assert_eq!(w.call("keyboard_check", &[r(1.0)]).unwrap(), r(1.0), "vk_anykey with a key held");
}

#[test]
fn mouse_buttons_are_checkable() {
    let mut w = World::default();
    w.set_input(with_mouse(&[1]));
    assert_eq!(w.call("mouse_check_button", &[r(1.0)]).unwrap(), r(1.0));
    assert_eq!(w.call("mouse_check_button", &[r(0.0)]).unwrap(), r(0.0));
}

/// A window loop knows the edges itself, so the lists it passes are honoured
/// rather than thrown away in favour of the difference between held keys.
#[test]
fn an_explicit_press_is_honoured() {
    let mut w = World::default();
    w.set_input(Input { pressed: vec![37], ..Input::empty() });
    assert_eq!(w.call("keyboard_check_pressed", &[r(37.0)]).unwrap(), r(1.0));
    assert_eq!(w.call("keyboard_check", &[r(37.0)]).unwrap(), r(0.0), "not held");

    let mut w = World::default();
    w.set_input(Input { keys: vec![37], ..Input::empty() });
    w.set_input(Input { released: vec![37], ..Input::empty() });
    assert_eq!(w.call("keyboard_check_released", &[r(37.0)]).unwrap(), r(1.0));
}

/// `keyboard_key` is the runner's `DAT_006c8670`: the key that went down, and it
/// clears when *that* key goes up — another key's release does not disturb it
/// (`0051432c` clears it only when the released code matches).
#[test]
fn keyboard_key_holds_the_key_that_went_down() {
    // It is a variable, not a function: read it the way GML does.
    let key = |w: &mut World| w.instance_get(Who::Self_, "keyboard_key", None).unwrap();
    let mut w = World::default();
    assert_eq!(key(&mut w), Some(r(0.0)), "nothing is down");
    w.set_input(Input { keys: vec![37], ..Input::empty() });
    assert_eq!(key(&mut w), Some(r(37.0)), "left went down");
    w.set_input(Input { keys: vec![37, 39], ..Input::empty() });
    assert_eq!(key(&mut w), Some(r(39.0)), "then right");
    w.set_input(Input { keys: vec![39], ..Input::empty() });
    assert_eq!(key(&mut w), Some(r(39.0)), "left's release leaves it");
    w.set_input(Input { keys: vec![], ..Input::empty() });
    assert_eq!(key(&mut w), Some(r(0.0)), "its own release clears it");
}
