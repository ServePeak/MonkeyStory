//! M7: the twin's and the port's MSAV writers produce byte-identical
//! files for the same state.
//!
//! The twin's harness (twin/src/test_save.c) saves this exact state:
//! game id 0x539, room 7, transition 1, score 12345, lives 3, health
//! 87.5, frame 1048576, draw flag on, an empty globals block, one room
//! (index 7), trailing dwords 777/888. The twin's file is committed at
//! fixtures/twin.msav; this test writes the same state through the
//! port's writer and compares the bytes.

use gmrt::save::{write, Save};

#[test]
fn m7_port_bytes_match_the_twins_msav() {
    let save = Save {
        game_id: 0x539,
        room: 7,
        transition: 1,
        score: 12345.0,
        lives: 3.0,
        health: 87.5,
        frame: 1048576,
        instances: Vec::new(), // the twin harness's room dump has none
        globals: Vec::new(),   // the twin harness's globals block is empty
        trailing: [777, 888],
        room_count: 0,  // the runner's trailing dwords
        named_globals: Vec::new(),
    };

    let dir = std::env::temp_dir().join("monkeystory-m7-bytes");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("port.msav");
    write(&path, &save).expect("port write");

    let port = std::fs::read(&path).unwrap();
    let twin = include_bytes!("fixtures/twin.msav");

    assert_eq!(
        port.len(),
        twin.len(),
        "size differs: port {} vs twin {}",
        port.len(),
        twin.len()
    );
    for (i, (p, t)) in port.iter().zip(twin.iter()).enumerate() {
        assert_eq!(p, t, "byte {} differs (port {:#x} twin {:#x})", i, p, t);
    }
}
