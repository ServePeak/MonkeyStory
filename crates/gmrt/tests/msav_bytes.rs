//! Save format versioning contract.
//!
//! The port writes its own clean v2 format (`MSV2`); it must still read
//! runner files. The twin's harness (`twin/src/test_save.c`) saves this
//! exact state: game id 0x539, room 7, transition 1, score 12345, lives
//! 3, health 87.5, frame 1048576, draw flag on, an empty globals block,
//! trailing dwords 777/888. The twin's file is committed at
//! `fixtures/twin.msav`.
//!
//! This test pins the two halves of the contract:
//! - what the port writes now starts with the v2 magic (not runner magic);
//! - the twin's runner-format file still loads to the same state.
//!
//! Rich runner-format compatibility (tagged values, flags, room dump,
//! instance records) lives in `msav_runner_format.rs`.

use gmrt::save::{from_bytes, read, write, Save};

#[test]
fn writer_emits_v2_and_twin_fixture_still_loads() {
    let save = Save {
        game_id: 0x539,
        room: 7,
        transition: 1,
        score: 12345.0,
        lives: 3.0,
        health: 87.5,
        frame: 1048576,
        instances: Vec::new(),
        globals: Vec::new(),
        trailing: [777, 888],
        room_count: 0,
        named_globals: Vec::new(),
        instance_state: Vec::new(),
        string_globals: Vec::new(),
        string_vars: Vec::new(),
        bool_flags: Vec::new(),
        saved_at_ms: 0,
    };

    let dir = std::env::temp_dir().join("monkeystory-m7-bytes");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("port.msav");
    write(&path, &save).expect("port write");

    let port = std::fs::read(&path).unwrap();
    assert_eq!(
        &port[..4],
        b"MSV2",
        "the writer now emits the clean v2 format"
    );

    // And the runner-format fixture loads to the identical state.
    let twin = include_bytes!("fixtures/twin.msav");
    let loaded = from_bytes(twin).expect("twin fixture parses");
    assert_eq!(loaded.game_id, save.game_id);
    assert_eq!(loaded.room, save.room);
    assert_eq!(loaded.transition, save.transition);
    assert_eq!(loaded.score, save.score);
    assert_eq!(loaded.lives, save.lives);
    assert_eq!(loaded.health, save.health);
    assert_eq!(loaded.frame, save.frame);
    assert_eq!(loaded.trailing, save.trailing);

    // The file the port just wrote round-trips through its own reader.
    let back = read(&path).expect("readable").expect("a save");
    assert_eq!(back.score, save.score);
    assert_eq!(back.frame, save.frame);
}
