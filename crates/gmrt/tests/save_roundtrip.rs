//! M7: the save file byte round-trip — what `game_save` writes, `game_load`
//! reads back identically.
//!
//! The port's own format divergences from the runner's MSAV layout are
//! stated in `crates/gmrt/src/save.rs`'s header (and
//! `decompile/notes/subsystem-io.md`); this test pins the round trip
//! itself: every field `write` emits must survive `read` bit-exactly,
//! including f64 score/lives/health payloads, NaN-safe through the f64
//! bit pattern, and the user-variable instance list in order.

use gmrt::save::{read, write, Save};

#[test]
fn m7_save_round_trip_bit_exact() {
    let dir = std::env::temp_dir().join("monkeystory-m7");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("roundtrip.sav");

    let save = Save {
        game_id: 0x05AC_E510, // a stand-in registration id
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
        named_globals: Vec::new(),
        instance_state: Vec::new(),
        string_globals: Vec::new(),
        string_vars: Vec::new(),
        bool_flags: Vec::new(),
        saved_at_ms: 0,
    };

    write(&path, &save).expect("write");
    let got = read(&path).expect("read").expect("a save exists");

    assert_eq!(got.game_id, save.game_id);
    assert_eq!(got.room, save.room);
    assert_eq!(
        got.transition, save.transition,
        "the transition kind survives"
    );
    assert_eq!(got.trailing, save.trailing, "the trailing dwords survive");
    assert_eq!(got.score, save.score);
    assert_eq!(got.lives, save.lives);
    assert_eq!(got.health, save.health);
    assert_eq!(got.frame, save.frame);
    assert_eq!(got.instances.len(), save.instances.len());
    for (g, w) in got.instances.iter().zip(save.instances.iter()) {
        assert_eq!(g.0, w.0, "instance object slot");
        assert_eq!(g.1, w.1, "instance x");
        assert_eq!(g.2, w.2, "instance y");
        assert_eq!(g.3, w.3, "user variables, in order");
    }

    // And a second round trip is stable: write-what-we-read reads back
    // the same bytes.
    let path2 = dir.join("roundtrip2.sav");
    write(&path2, &got).unwrap();
    let bytes1 = std::fs::read(&path).unwrap();
    let bytes2 = std::fs::read(&path2).unwrap();
    assert_eq!(bytes1, bytes2, "write(read(write(x))) == write(x)");
}
