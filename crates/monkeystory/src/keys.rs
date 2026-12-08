//! The keys the game binds, and the GameMaker virtual key code of each.
//!
//! GameMaker's keyboard events carry the Windows virtual key code (`vk_left` is
//! 37, `vk_up` 38, `vk_enter` 13, `ord("A")` 65, and so on); the window reports
//! [`minifb::Key`] values. This is the one table that joins them, and the
//! `--keymap` flag prints it against the keys the game's own events bind so a
//! missing entry is visible rather than a key that quietly does nothing.

use minifb::Key;

/// `(window key, GameMaker virtual key code)`. The order puts the keys the game
/// leans on first, because the lookup scans.
pub const TABLE: &[(Key, u32)] = &[
    // Movement and the action keys the game's own events bind.
    (Key::Up, 38),
    (Key::Down, 40),
    (Key::Left, 37),
    (Key::Right, 39),
    (Key::Space, 32),
    (Key::Enter, 13),
    (Key::NumPadEnter, 13),
    (Key::Escape, 27),
    (Key::Tab, 9),
    (Key::Backspace, 8),
    (Key::Insert, 45),
    (Key::Delete, 46),
    (Key::Home, 36),
    (Key::End, 35),
    (Key::PageUp, 33),
    (Key::PageDown, 34),
    // F1..F15
    (Key::F1, 112),
    (Key::F2, 113),
    (Key::F3, 114),
    (Key::F4, 115),
    (Key::F5, 116),
    (Key::F6, 117),
    (Key::F7, 118),
    (Key::F8, 119),
    (Key::F9, 120),
    (Key::F10, 121),
    (Key::F11, 122),
    (Key::F12, 123),
    (Key::F13, 124),
    (Key::F14, 125),
    (Key::F15, 126),
    // Digits 0..9
    (Key::Key0, 48),
    (Key::Key1, 49),
    (Key::Key2, 50),
    (Key::Key3, 51),
    (Key::Key4, 52),
    (Key::Key5, 53),
    (Key::Key6, 54),
    (Key::Key7, 55),
    (Key::Key8, 56),
    (Key::Key9, 57),
    // Letters A..Z, which are their ASCII capitals.
    (Key::A, 65),
    (Key::B, 66),
    (Key::C, 67),
    (Key::D, 68),
    (Key::E, 69),
    (Key::F, 70),
    (Key::G, 71),
    (Key::H, 72),
    (Key::I, 73),
    (Key::J, 74),
    (Key::K, 75),
    (Key::L, 76),
    (Key::M, 77),
    (Key::N, 78),
    (Key::O, 79),
    (Key::P, 80),
    (Key::Q, 81),
    (Key::R, 82),
    (Key::S, 83),
    (Key::T, 84),
    (Key::U, 85),
    (Key::V, 86),
    (Key::W, 87),
    (Key::X, 88),
    (Key::Y, 89),
    (Key::Z, 90),
    // The numeric pad.
    (Key::NumPad0, 96),
    (Key::NumPad1, 97),
    (Key::NumPad2, 98),
    (Key::NumPad3, 99),
    (Key::NumPad4, 100),
    (Key::NumPad5, 101),
    (Key::NumPad6, 102),
    (Key::NumPad7, 103),
    (Key::NumPad8, 104),
    (Key::NumPad9, 105),
    (Key::NumPadDot, 110),
    (Key::NumPadSlash, 111),
    (Key::NumPadAsterisk, 106),
    (Key::NumPadMinus, 109),
    (Key::NumPadPlus, 107),
    // Modifiers.
    (Key::LeftShift, 16),
    (Key::RightShift, 16),
    (Key::LeftCtrl, 17),
    (Key::RightCtrl, 17),
    (Key::LeftAlt, 18),
    (Key::RightAlt, 18),
];

/// The GameMaker virtual key code for a window key.
pub fn vk_code(key: Key) -> Option<u32> {
    TABLE.iter().find(|(k, _)| *k == key).map(|(_, vk)| *vk)
}

/// The character a key types, for `keyboard_string`: GM's name entry reads the
/// typed characters, and its `keyboard_lastkey` reads the code above.
///
/// Windows delivers a lowercase `WM_CHAR` unless Shift is held; the virtual key
/// code is always the capital ASCII letter. The old table returned the VK code
/// directly, so every letter typed into the name prompt came out in caps.
pub fn typed_char(key: Key, shift: bool) -> Option<char> {
    let code = vk_code(key)?;
    match code {
        // WM_CHAR follows the layout and Shift: the VK code alone is not the
        // typed character.
        48..=57 => Some(if shift {
            ")!@#$%^&*(".as_bytes()[(code - 48) as usize] as char
        } else {
            code as u8 as char
        }),
        96..=105 => Some(((code - 96 + 48) as u8) as char),
        65..=90 => {
            let c = code as u8 as char;
            Some(if shift { c } else { c.to_ascii_lowercase() })
        }
        32 => Some(' '),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kills: returning the virtual-key letter unconditionally, which made the
    /// name prompt ignore Shift and turn every typed name into capitals.
    #[test]
    fn letters_follow_shift_but_digits_do_not() {
        assert_eq!(typed_char(Key::J, false), Some('j'));
        assert_eq!(typed_char(Key::J, true), Some('J'));
        assert_eq!(typed_char(Key::A, false), Some('a'));
        assert_eq!(typed_char(Key::A, true), Some('A'));
        assert_eq!(typed_char(Key::Key7, false), Some('7'));
        assert_eq!(typed_char(Key::Key7, true), Some('&'));
        assert_eq!(typed_char(Key::NumPad7, false), Some('7'));
        assert_eq!(typed_char(Key::Space, false), Some(' '));
        assert_eq!(typed_char(Key::Up, true), None);
    }
}
