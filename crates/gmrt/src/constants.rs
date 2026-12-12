//! The runner's built-in constants.
//!
//! They live in the runner's name table (`view_enabled` at 0x122864 is part of
//! the same block; `c_red` is at 0x185xx) and are values the GML compiler folds
//! into the code, not variables. Colours are GM's BGR integers: `c_red` is 255,
//! which Direct3D reads as 0x00BBGGRR.

use std::collections::HashMap;

/// Every built-in name the runner folds at compile time: colours, view and
/// mouse/keyboard constants. Rebuilt per call; callers keep the map.
pub fn table() -> HashMap<String, f64> {
    let mut m = HashMap::new();
    // Colours, BGR.
    for (name, v) in [
        ("c_aqua", 0xFFFF00u32),
        ("c_black", 0x000000),
        ("c_blue", 0xFF0000),
        ("c_dkgray", 0x404040),
        ("c_fuchsia", 0xFF00FF),
        ("c_gray", 0x808080),
        ("c_green", 0x008000),
        ("c_lime", 0x00FF00),
        ("c_ltgray", 0xC0C0C0),
        ("c_maroon", 0x000080),
        ("c_navy", 0x800000),
        ("c_olive", 0x008080),
        ("c_orange", 0x0080FF),
        ("c_purple", 0x800080),
        ("c_red", 0x0000FF),
        ("c_silver", 0xC0C0C0),
        ("c_teal", 0x808000),
        ("c_white", 0xFFFFFF),
        ("c_yellow", 0x00FFFF),
    ] {
        m.insert(name.to_string(), v as f64);
        // GM spells some of them twice.
        if name == "c_aqua" {
            m.insert("c_cyan".into(), v as f64);
        }
        if name == "c_fuchsia" {
            m.insert("c_magenta".into(), v as f64);
        }
        if name == "c_ltgray" {
            m.insert("c_ltgrey".into(), v as f64);
        }
        if name == "c_dkgray" {
            m.insert("c_dkgrey".into(), v as f64);
        }
        if name == "c_gray" {
            m.insert("c_grey".into(), v as f64);
        }
    }
    // Virtual keys (Win32 codes, which is what the runner's keyboard table uses).
    for (name, v) in [
        ("vk_nokey", 0),
        ("vk_anykey", 1),
        ("vk_left", 37),
        ("vk_right", 39),
        ("vk_up", 38),
        ("vk_down", 40),
        ("vk_enter", 13),
        ("vk_escape", 27),
        ("vk_space", 32),
        ("vk_shift", 16),
        ("vk_control", 17),
        ("vk_alt", 18),
        ("vk_backspace", 8),
        ("vk_tab", 9),
        ("vk_home", 36),
        ("vk_end", 35),
        ("vk_delete", 46),
        ("vk_insert", 45),
        ("vk_pageup", 33),
        ("vk_pagedown", 34),
        ("vk_pause", 19),
        ("vk_printscreen", 44),
        ("vk_f1", 112),
        ("vk_f2", 113),
        ("vk_f3", 114),
        ("vk_f4", 115),
        ("vk_f5", 116),
        ("vk_f6", 117),
        ("vk_f7", 118),
        ("vk_f8", 119),
        ("vk_f9", 120),
        ("vk_f10", 121),
        ("vk_f11", 122),
        ("vk_f12", 123),
        ("vk_numpad0", 96),
        ("vk_numpad1", 97),
        ("vk_numpad2", 98),
        ("vk_numpad3", 99),
        ("vk_numpad4", 100),
        ("vk_numpad5", 101),
        ("vk_numpad6", 102),
        ("vk_numpad7", 103),
        ("vk_numpad8", 104),
        ("vk_numpad9", 105),
        ("vk_multiply", 106),
        ("vk_add", 107),
        ("vk_subtract", 109),
        ("vk_decimal", 110),
        ("vk_divide", 111),
        ("vk_lshift", 160),
        ("vk_rshift", 161),
        ("vk_lcontrol", 162),
        ("vk_rcontrol", 163),
        ("vk_lalt", 164),
        ("vk_ralt", 165),
    ] {
        m.insert(name.to_string(), v as f64);
    }
    // Event types (the GML enum), used by event_perform and the like.
    for (name, v) in [
        ("ev_create", 0),
        ("ev_destroy", 1),
        ("ev_alarm", 2),
        ("ev_step", 3),
        ("ev_collision", 4),
        ("ev_keyboard", 5),
        ("ev_mouse", 6),
        ("ev_other", 7),
        ("ev_draw", 8),
        ("ev_keypress", 9),
        ("ev_keyrelease", 10),
        ("ev_trigger", 11),
    ] {
        m.insert(name.to_string(), v as f64);
    }
    m
}
