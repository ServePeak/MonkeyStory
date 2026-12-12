//! Task 7: the builtin registry, extracted from the runner's own registration
//! calls.

use gmvm::error::Error;
use gmvm::registry::{check_call, lookup, BUILTINS};

#[test]
fn the_table_is_the_runner_registration_count() {
    // Extracted from the 1,222 decompiled FUN_0052939c calls whose names are
    // literals or char arrays. The registration functions' own line counts sum
    // to 1,252, and the thirty-line difference is their comment and definition
    // lines, not registrations. Note also what the runner does NOT have: the
    // image contains no `variable_instance_get` string at all.
    assert_eq!(BUILTINS.len(), 1_222);
}

#[test]
fn the_names_every_category_uses_are_present() {
    for name in [
        "abs",
        "string_length",
        "string_copy",
        "sound_loop",
        "sound_play",
        "keyboard_check",
        "mouse_check_button",
        "show_message",
        "get_integer",
        "file_exists",
        "action_create_object",
        "action_kill_object",
        "draw_text",
        "instance_create",
        "collision_rectangle",
        "room_goto",
        "variable_global_get",
    ] {
        assert!(lookup(name).is_some(), "{name} missing");
    }
}

#[test]
fn minimum_arity_and_the_pro_flag_come_from_the_table() {
    assert_eq!(lookup("abs").unwrap().min_args, 1);
    assert_eq!(lookup("string_copy").unwrap().min_args, 3);
    assert_eq!(lookup("room_goto").unwrap().min_args, 1);
    // MCI_command is a Pro-only builtin in the runner's table.
    assert!(lookup("MCI_command").unwrap().pro);
    assert!(!lookup("abs").unwrap().pro);
}

#[test]
fn a_call_with_too_few_arguments_is_refused() {
    assert!(check_call("string_copy", 2, true).is_err());
    assert!(check_call("string_copy", 3, true).is_ok());
    assert!(check_call("no_such_builtin", 0, true).is_err());
}

#[test]
fn a_pro_builtin_is_refused_without_pro() {
    let err = check_call("MCI_command", 1, false).unwrap_err();
    assert!(
        matches!(err, Error::Message(m) if m.contains("Pro Edition")),
        "{err}"
    );
    assert!(check_call("MCI_command", 1, true).is_ok());
}
