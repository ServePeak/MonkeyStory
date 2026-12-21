//! Transfer codes (`MSAVX/1`): a save as copy-paste text.
//!
//! The code is base32 over CRC32 + length + zlib-deflate(save bytes).
//! These tests pin: bit-exact round trip, determinism, paste tolerance
//! (case, whitespace, missing header), corruption/truncation rejection,
//! runner-format bytes surviving the trip, and the size guard.

use gmrt::save::{
    code_to_save, export_code, from_bytes, import_code, save_to_code, to_bytes, Save,
};

fn rich_save() -> Save {
    Save {
        game_id: 0x05AC_E510,
        transition: 3,
        room: 42,
        score: 12345678.0,
        lives: 3.0,
        health: 87.5,
        frame: 1_048_576,
        instances: vec![
            (
                7,
                320.0,
                240.0,
                vec![
                    ("hp".to_string(), 100.0, String::new()),
                    ("name".to_string(), 0.0, "Monkey".to_string()),
                ],
            ),
            (12, -15.5, 1e9, vec![]),
        ],
        globals: vec![(1, 100.0), (2, 3.5)],
        trailing: [777, 888],
        room_count: 0,
        named_globals: vec![("hero".to_string(), 0.0, "sam".to_string())],
        instance_state: Vec::new(),
        string_globals: Vec::new(),
        string_vars: Vec::new(),
        bool_flags: vec![true, false, true],
        saved_at_ms: 0,
    }
}

#[test]
fn transfer_code_round_trips_bit_exact() {
    let save = rich_save();
    let code = save_to_code(&save);
    let back = code_to_save(&code).expect("the code decodes");
    assert_eq!(
        to_bytes(&back),
        to_bytes(&save),
        "every byte of the save survives the text form"
    );
}

#[test]
fn export_is_header_prefixed_and_deterministic() {
    let save = rich_save();
    let a = save_to_code(&save);
    let b = save_to_code(&save);
    assert_eq!(a, b, "the same save always exports the same code");
    assert!(
        a.starts_with("MSAVX/1\n"),
        "the header names the format and version: {:?}",
        &a[..a.len().min(16)]
    );
}

#[test]
fn paste_tolerates_case_whitespace_and_missing_header() {
    let save = rich_save();
    let code = save_to_code(&save);
    let body = code.trim_start_matches("MSAVX/1");
    // Lowercase, header dropped, extra blank lines and spaces.
    let mangled = format!("  {}\n\n", body.to_lowercase().replace(' ', "  "));
    let back = code_to_save(&mangled).expect("a rough paste still decodes");
    assert_eq!(to_bytes(&back), to_bytes(&save));
}

#[test]
fn a_corrupted_character_is_rejected() {
    let code = save_to_code(&rich_save());
    let body_start = code.find('\n').expect("header line") + 1;
    for pos in [body_start + 2, body_start + 20, code.len() - 12] {
        let mut chars: Vec<char> = code.chars().collect();
        // Flip to a different valid base32 character.
        let replacement = if chars[pos] == 'A' { 'B' } else { 'A' };
        if chars[pos].is_whitespace() {
            continue;
        }
        chars[pos] = replacement;
        let corrupted: String = chars.into_iter().collect();
        assert!(
            import_code(&corrupted).is_none(),
            "flipping the character at {pos} must not decode"
        );
    }
}

#[test]
fn truncated_and_garbage_codes_are_rejected() {
    let code = save_to_code(&rich_save());
    let half = &code[..code.len() / 2];
    assert!(import_code(half).is_none(), "half a code is not a save");
    assert!(import_code("hello world").is_none());
    assert!(import_code("").is_none());
    assert!(
        import_code("MSAVX/1\n").is_none(),
        "a bare header is not a save"
    );
    assert!(
        export_code(b"").is_none(),
        "nothing to export exports nothing"
    );
}

#[test]
fn oversized_input_is_refused_before_allocating() {
    let huge = vec![0u8; 16 * 1024 * 1024 + 1];
    assert!(export_code(&huge).is_none());
}

#[test]
fn runner_format_bytes_survive_a_code_trip() {
    // The twin fixture is genuine runner-format bytes; exporting them
    // must carry the original file, and importing must parse identically.
    let twin = include_bytes!("fixtures/twin.msav");
    let code = export_code(twin).expect("the fixture exports");
    let bytes = import_code(&code).expect("the code imports");
    assert_eq!(&bytes, twin, "the exact runner bytes survive");
    let save = from_bytes(&bytes).expect("the runner file still parses");
    assert_eq!(save.score, 12345.0);
    assert_eq!(save.room, 7);
}
