//! Input: the key-state table the runner reads.

use gmrt::frame::Input;
use gmrt::world::World;
use gmvm::host::{Host, Who};
use gmvm::value::Value;

fn r(v: f64) -> Value {
    Value::Real(v)
}

fn held(keys: &[u32]) -> Input {
    Input {
        keys: keys.to_vec(),
        ..Input::empty()
    }
}

fn with_mouse(buttons: &[u32]) -> Input {
    Input {
        mouse: buttons.to_vec(),
        ..Input::empty()
    }
}

#[test]
fn a_held_key_is_checkable_and_a_released_key_is_not() {
    let mut w = World::default();
    w.set_input(held(&[37]));
    assert_eq!(w.call("keyboard_check", &[r(37.0)]).unwrap(), r(1.0));
    assert_eq!(w.call("keyboard_check", &[r(39.0)]).unwrap(), r(0.0));
    w.set_input(held(&[]));
    assert_eq!(w.call("keyboard_check", &[r(37.0)]).unwrap(), r(0.0));
    assert_eq!(
        w.call("keyboard_check_released", &[r(37.0)]).unwrap(),
        r(1.0)
    );
}

#[test]
fn pressed_is_the_edge_between_frames() {
    let mut w = World::default();
    // Frame 1: the key appears, so it is pressed this frame.
    w.set_input(held(&[37]));
    assert_eq!(
        w.call("keyboard_check_pressed", &[r(37.0)]).unwrap(),
        r(1.0)
    );
    // Frame 2: still held, but no longer a fresh press.
    w.set_input(held(&[37]));
    assert_eq!(
        w.call("keyboard_check_pressed", &[r(37.0)]).unwrap(),
        r(0.0)
    );
    assert_eq!(w.call("keyboard_check", &[r(37.0)]).unwrap(), r(1.0));
}

#[test]
fn key_codes_are_rounded_and_out_of_range_is_nothing() {
    let mut w = World::default();
    w.set_input(held(&[37]));
    assert_eq!(
        w.call("keyboard_check", &[r(36.6)]).unwrap(),
        r(1.0),
        "rounded to 37"
    );
    // Out of range is a miss even when the table is empty. Folding it onto
    // vk_nokey made -1, 256 and 300 answer 1 with nothing held.
    w.set_input(held(&[]));
    assert_eq!(w.call("keyboard_check", &[r(-1.0)]).unwrap(), r(0.0));
    assert_eq!(w.call("keyboard_check", &[r(256.0)]).unwrap(), r(0.0));
    assert_eq!(w.call("keyboard_check", &[r(300.0)]).unwrap(), r(0.0));
}

/// `FUN_00403498` is the default x87 `fistp`: ties go to the even integer, not
/// away from zero (`round()`).
#[test]
fn key_codes_round_to_nearest_even() {
    let mut w = World::default();
    w.set_input(held(&[36, 38]));
    assert_eq!(
        w.call("keyboard_check", &[r(36.5)]).unwrap(),
        r(1.0),
        "36.5 ties to 36"
    );
    assert_eq!(
        w.call("keyboard_check", &[r(37.5)]).unwrap(),
        r(1.0),
        "37.5 ties to 38"
    );
}

/// vk_nokey (0) is 1 when NOTHING is held; vk_anykey (1) is 1 when anything
/// is. Both scan the same 256-entry table the runner indexes.
#[test]
fn vk_nokey_and_vk_anykey_scan_the_table() {
    let mut w = World::default();
    w.set_input(held(&[]));
    assert_eq!(
        w.call("keyboard_check", &[r(0.0)]).unwrap(),
        r(1.0),
        "vk_nokey with nothing held"
    );
    assert_eq!(
        w.call("keyboard_check", &[r(1.0)]).unwrap(),
        r(0.0),
        "vk_anykey with nothing held"
    );
    w.set_input(held(&[37]));
    assert_eq!(
        w.call("keyboard_check", &[r(0.0)]).unwrap(),
        r(0.0),
        "vk_nokey with a key held"
    );
    assert_eq!(
        w.call("keyboard_check", &[r(1.0)]).unwrap(),
        r(1.0),
        "vk_anykey with a key held"
    );
}

/// `keyboard_check_pressed`/`released` also special-case 0/1: vk_nokey asks
/// whether the whole edge table is empty, vk_anykey whether it is not
/// (`table_00564d74`/`table_00564e20`, same loop as `FUN_00564cc8`).
#[test]
fn vk_nokey_and_vk_anykey_scan_the_edge_tables() {
    let mut w = World::default();
    assert_eq!(
        w.call("keyboard_check_pressed", &[r(0.0)]).unwrap(),
        r(1.0),
        "nothing pressed"
    );
    assert_eq!(w.call("keyboard_check_pressed", &[r(1.0)]).unwrap(), r(0.0));
    assert_eq!(
        w.call("keyboard_check_released", &[r(0.0)]).unwrap(),
        r(1.0),
        "nothing released"
    );
    assert_eq!(
        w.call("keyboard_check_released", &[r(1.0)]).unwrap(),
        r(0.0)
    );

    w.set_input(held(&[37]));
    assert_eq!(
        w.call("keyboard_check_pressed", &[r(0.0)]).unwrap(),
        r(0.0),
        "a key was pressed"
    );
    assert_eq!(
        w.call("keyboard_check_pressed", &[r(1.0)]).unwrap(),
        r(1.0),
        "a key was pressed"
    );
    assert_eq!(
        w.call("keyboard_check_released", &[r(0.0)]).unwrap(),
        r(1.0),
        "no release yet"
    );
    assert_eq!(
        w.call("keyboard_check_released", &[r(1.0)]).unwrap(),
        r(0.0)
    );

    w.set_input(held(&[]));
    assert_eq!(
        w.call("keyboard_check_pressed", &[r(0.0)]).unwrap(),
        r(1.0),
        "nothing pressed"
    );
    assert_eq!(w.call("keyboard_check_pressed", &[r(1.0)]).unwrap(), r(0.0));
    assert_eq!(
        w.call("keyboard_check_released", &[r(0.0)]).unwrap(),
        r(0.0),
        "a key was released"
    );
    assert_eq!(
        w.call("keyboard_check_released", &[r(1.0)]).unwrap(),
        r(1.0),
        "a key was released"
    );
}

#[test]
fn mouse_buttons_are_checkable() {
    let mut w = World::default();
    // GML buttons are 1-based (left/right/middle); both shells and the port's
    // event tables are 0-based, so GML 1 is port slot 0.
    w.set_input(with_mouse(&[0]));
    assert_eq!(
        w.call("mouse_check_button", &[r(1.0)]).unwrap(),
        r(1.0),
        "GML 1 is left (slot 0)"
    );
    assert_eq!(w.call("mouse_check_button", &[r(2.0)]).unwrap(), r(0.0));
    assert_eq!(
        w.call("mouse_check_button", &[r(0.0)]).unwrap(),
        r(0.0),
        "something is held, so mb_none is false"
    );
    w.set_input(with_mouse(&[1]));
    assert_eq!(
        w.call("mouse_check_button", &[r(2.0)]).unwrap(),
        r(1.0),
        "GML 2 is right (slot 1)"
    );
    w.set_input(with_mouse(&[2]));
    assert_eq!(
        w.call("mouse_check_button", &[r(3.0)]).unwrap(),
        r(1.0),
        "GML 3 is middle (slot 2)"
    );
}

/// `table_00564f04` scans the three-button table for -1 (mb_any) and 0
/// (mb_none) before it tests 1/2/3; any other rounded code is 0.
#[test]
fn mouse_any_and_none_scan_the_button_table() {
    let mut w = World::default();
    w.set_input(with_mouse(&[]));
    assert_eq!(
        w.call("mouse_check_button", &[r(-1.0)]).unwrap(),
        r(0.0),
        "mb_any with nothing held"
    );
    assert_eq!(
        w.call("mouse_check_button", &[r(0.0)]).unwrap(),
        r(1.0),
        "mb_none with nothing held"
    );

    w.set_input(with_mouse(&[1]));
    assert_eq!(w.call("mouse_check_button", &[r(-1.0)]).unwrap(), r(1.0));
    assert_eq!(w.call("mouse_check_button", &[r(0.0)]).unwrap(), r(0.0));

    // The runner's loop is buttons 1..3 only; a port-invalid slot 3 is not one
    // of them.
    w.set_input(with_mouse(&[3]));
    assert_eq!(
        w.call("mouse_check_button", &[r(-1.0)]).unwrap(),
        r(0.0),
        "only slots 0..2 are buttons"
    );
    assert_eq!(w.call("mouse_check_button", &[r(0.0)]).unwrap(), r(1.0));
}

/// The button argument goes through `FUN_00403498` too: `1.5` and `2.5` both
/// round to 2, and `3.5` rounds to 4 (out of range).
#[test]
fn mouse_button_codes_round_ties_even_and_reject_out_of_range() {
    let mut w = World::default();
    w.set_input(with_mouse(&[1])); // right, GML 2
    assert_eq!(w.call("mouse_check_button", &[r(2.0)]).unwrap(), r(1.0));
    assert_eq!(
        w.call("mouse_check_button", &[r(1.5)]).unwrap(),
        r(1.0),
        "1.5 ties to 2"
    );
    assert_eq!(
        w.call("mouse_check_button", &[r(2.5)]).unwrap(),
        r(1.0),
        "2.5 ties to 2"
    );
    assert_eq!(
        w.call("mouse_check_button", &[r(3.5)]).unwrap(),
        r(0.0),
        "3.5 ties to 4, out of range"
    );
    assert_eq!(w.call("mouse_check_button", &[r(4.0)]).unwrap(), r(0.0));
    assert_eq!(
        w.call("mouse_check_button", &[r(-2.0)]).unwrap(),
        r(0.0),
        "not mb_any"
    );
}

/// `table_00565000`/`table_005650fc` run the same -1/0/1..3 branches over the
/// pressed and released slots.
#[test]
fn mouse_edge_tables_use_the_runner_numbering() {
    let mut w = World::default();
    w.set_input(Input {
        mouse_pressed: vec![0],
        mouse_released: vec![2],
        ..Input::empty()
    });
    assert_eq!(
        w.call("mouse_check_button_pressed", &[r(1.0)]).unwrap(),
        r(1.0),
        "left is slot 0"
    );
    assert_eq!(
        w.call("mouse_check_button_pressed", &[r(2.0)]).unwrap(),
        r(0.0)
    );
    assert_eq!(
        w.call("mouse_check_button_pressed", &[r(-1.0)]).unwrap(),
        r(1.0)
    );
    assert_eq!(
        w.call("mouse_check_button_pressed", &[r(0.0)]).unwrap(),
        r(0.0)
    );
    assert_eq!(
        w.call("mouse_check_button_released", &[r(3.0)]).unwrap(),
        r(1.0),
        "middle is slot 2"
    );
    assert_eq!(
        w.call("mouse_check_button_released", &[r(1.0)]).unwrap(),
        r(0.0)
    );
    assert_eq!(
        w.call("mouse_check_button_released", &[r(-1.0)]).unwrap(),
        r(1.0)
    );
    assert_eq!(
        w.call("mouse_check_button_released", &[r(0.0)]).unwrap(),
        r(0.0)
    );

    let mut w = World::default();
    assert_eq!(
        w.call("mouse_check_button_pressed", &[r(0.0)]).unwrap(),
        r(1.0),
        "nothing pressed"
    );
    assert_eq!(
        w.call("mouse_check_button_pressed", &[r(-1.0)]).unwrap(),
        r(0.0)
    );
    assert_eq!(
        w.call("mouse_check_button_released", &[r(0.0)]).unwrap(),
        r(1.0),
        "nothing released"
    );
    assert_eq!(
        w.call("mouse_check_button_released", &[r(-1.0)]).unwrap(),
        r(0.0)
    );
}

/// A window loop knows the edges itself, so the lists it passes are honoured
/// rather than thrown away in favour of the difference between held keys.
#[test]
fn an_explicit_press_is_honoured() {
    let mut w = World::default();
    w.set_input(Input {
        pressed: vec![37],
        ..Input::empty()
    });
    assert_eq!(
        w.call("keyboard_check_pressed", &[r(37.0)]).unwrap(),
        r(1.0)
    );
    assert_eq!(
        w.call("keyboard_check", &[r(37.0)]).unwrap(),
        r(0.0),
        "not held"
    );

    let mut w = World::default();
    w.set_input(Input {
        keys: vec![37],
        ..Input::empty()
    });
    w.set_input(Input {
        released: vec![37],
        ..Input::empty()
    });
    assert_eq!(
        w.call("keyboard_check_released", &[r(37.0)]).unwrap(),
        r(1.0)
    );
}

/// The runner edits `keyboard_string` from `WM_CHAR`, so a real window's
/// Backspace shows up as the VK_BACK key edge with no typed character. Both
/// shells report it only in `pressed`/`keys`, which left the name field
/// uncorrectable: the char path's `0x08` pop was never reached. A press edge
/// on 8 must delete one character, and a held key with no new edge must not
/// delete another.
#[test]
fn a_backspace_press_edits_keyboard_string() {
    let mut w = World::default();
    w.keyboard_string = "Jia".into();
    w.set_input(Input {
        keys: vec![8],
        pressed: vec![8],
        ..Input::empty()
    });
    assert_eq!(
        w.keyboard_string, "Ji",
        "the Backspace edge deletes one character"
    );
    w.set_input(Input {
        keys: vec![8],
        ..Input::empty()
    });
    assert_eq!(
        w.keyboard_string, "Ji",
        "holding it does not repeat without a new edge"
    );
}

/// `mouse_lastbutton` is a state variable GML reads directly. Reading the
/// *previous* input in `set_input` made it report the button from one frame
/// earlier, so a script that checked it on the click frame saw the old value.
#[test]
fn mouse_lastbutton_tracks_the_current_frame() {
    let button = |w: &mut World| {
        w.instance_get(Who::Self_, "mouse_lastbutton", None)
            .unwrap()
            .unwrap()
    };
    let mut w = World::default();
    w.set_input(with_mouse(&[]));
    assert_eq!(button(&mut w), r(0.0));
    w.set_input(with_mouse(&[2]));
    assert_eq!(button(&mut w), r(2.0));
    w.set_input(with_mouse(&[]));
    assert_eq!(button(&mut w), r(2.0), "keeps the last one");
    w.set_input(with_mouse(&[0, 1]));
    assert_eq!(button(&mut w), r(0.0), "lowest button");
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
    w.set_input(Input {
        keys: vec![37],
        ..Input::empty()
    });
    assert_eq!(key(&mut w), Some(r(37.0)), "left went down");
    w.set_input(Input {
        keys: vec![37, 39],
        ..Input::empty()
    });
    assert_eq!(key(&mut w), Some(r(39.0)), "then right");
    w.set_input(Input {
        keys: vec![39],
        ..Input::empty()
    });
    assert_eq!(key(&mut w), Some(r(39.0)), "left's release leaves it");
    w.set_input(Input {
        keys: vec![],
        ..Input::empty()
    });
    assert_eq!(key(&mut w), Some(r(0.0)), "its own release clears it");
}
