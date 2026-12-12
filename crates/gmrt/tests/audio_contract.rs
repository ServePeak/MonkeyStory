//! M5: the audio contract — the runner's mixer semantics, from
//! `decompile/notes/subsystem-io.md`'s "Reachability" section, checked
//! against the port's re-hosting.
//!
//! The contract, each clause cited:
//!
//! 1. The mixer keeps a slot array (`DAT_00593854`, 20 bytes per slot:
//!    occupied byte, type at +4, function pointer at +8, string at
//!    +0x10). Type 3 is music; anything else is an effect.
//! 2. Music (type 3) plays from the extracted file through MCI with
//!    the loop flag passed in; a music name of 127 bytes or more fails
//!    with "Music file name too long for player." — a silent
//!    no-music, not a crash.
//! 3. Effects play from memory through `sndPlaySound`.
//! 4. `sound_isplaying` (73 call sites): a music slot reports the MCI
//!    status; an effect slot reports the buffer's playing state.
//! 5. Loop keepalives: `sound_loop` (81 sites) restarts a stopped loop
//!    — the game's own code re-calls `sound_loop` when
//!    `sound_isplaying` answers 0.

use gmrt::world::World;
use gmsnd::table::Table;
use gmvm::host::Host;
use gmvm::value::Value;

fn r(v: f64) -> Value {
    Value::Real(v)
}

/// A world whose sound table carries the two kinds the data file
/// carries: one MP3 (music) and one WAV (effect), built through the
/// real `Table::from_sounds` path.
fn world_with_sounds() -> World {
    use gmdata::sound::Sound;
    let mut w = World::default();
    let mk = |name: &str, ext: &str, bytes: Vec<u8>| Sound {
        name: name.to_string(),
        field4: 0,
        extension: ext.to_string(),
        original_file: format!("{name}{ext}"),
        embedded: true,
        audio: Some(bytes.into()),
        field18: 0,
        volume: 1.0,
        pan: 0.0,
        field14: 0,
    };
    w.sounds = std::sync::Arc::new(Table::from_sounds(&[
        mk("HenesysBGM", ".mp3", gmsnd_src_music()),
        mk("Jump", ".wav", gmsnd_src_effect()),
    ]));
    w
}

fn gmsnd_src_music() -> Vec<u8> {
    // A minimal MP3-shaped payload: the port's music path hands the
    // bytes to the backend, whose decode is the backend's business.
    b"\xff\xfb\x90\x00".to_vec()
}

fn gmsnd_src_effect() -> Vec<u8> {
    // A minimal WAV-shaped payload: "RIFF" + a size + "WAVE".
    let mut v = b"RIFF".to_vec();
    v.extend_from_slice(&4u32.to_le_bytes());
    v.extend_from_slice(b"WAVE");
    v
}

/// Clause 2: the 127-byte name limit — a music name that long is a
/// silent no-music, not a crash.
#[test]
fn m5_music_name_at_127_bytes_is_a_silent_no() {
    let mut w = world_with_sounds();
    let long_name = "M".repeat(127);
    assert!(
        Table::name_too_long(&long_name),
        "127 bytes trips the limit"
    );
    let started = w
        .call("sound_loop", &[Value::Str(long_name.clone().into())])
        .unwrap();
    // The runner returns success only when the device accepted the
    // play; a name that cannot be handed to MCI plays nothing.
    assert_eq!(started, r(0.0), "a 127-byte music name must not start");
    // ...and the game's own isplaying checks read 0 for it.
    assert_eq!(
        w.call("sound_isplaying", &[Value::Str(long_name.into())])
            .unwrap(),
        r(0.0)
    );
}

/// Clause 4 + 5: the keepalive pattern — `sound_isplaying` reads 1
/// while the loop runs, 0 after a stop, and the game's keepalive
/// re-calls `sound_loop` to restart it (the pattern its 73 call sites
/// follow).
#[test]
fn m5_loop_keepalive_restarts_a_stopped_music() {
    let mut w = world_with_sounds();
    w.call("sound_loop", &[Value::Str("HenesysBGM".into())])
        .unwrap();
    assert_eq!(
        w.call("sound_isplaying", &[Value::Str("HenesysBGM".into())])
            .unwrap(),
        r(1.0)
    );

    // The music stops (the MCI device reports stopped → the game's
    // keepalive reads 0).
    w.call("sound_stop", &[Value::Str("HenesysBGM".into())])
        .unwrap();
    assert_eq!(
        w.call("sound_isplaying", &[Value::Str("HenesysBGM".into())])
            .unwrap(),
        r(0.0)
    );

    // The keepalive: the game's code calls sound_loop again.
    w.call("sound_loop", &[Value::Str("HenesysBGM".into())])
        .unwrap();
    assert_eq!(
        w.call("sound_isplaying", &[Value::Str("HenesysBGM".into())])
            .unwrap(),
        r(1.0)
    );
}

/// Clause 1 + 3: an effect slot (type != 3) reports through its own
/// playing state, independent of a music slot's.
#[test]
fn m5_effect_and_music_slots_report_independently() {
    let mut w = world_with_sounds();
    w.call("sound_play", &[Value::Str("Jump".into())]).unwrap();
    w.call("sound_loop", &[Value::Str("HenesysBGM".into())])
        .unwrap();
    assert_eq!(
        w.call("sound_isplaying", &[Value::Str("Jump".into())])
            .unwrap(),
        r(1.0)
    );
    assert_eq!(
        w.call("sound_isplaying", &[Value::Str("HenesysBGM".into())])
            .unwrap(),
        r(1.0)
    );

    w.call("sound_stop", &[Value::Str("Jump".into())]).unwrap();
    assert_eq!(
        w.call("sound_isplaying", &[Value::Str("Jump".into())])
            .unwrap(),
        r(0.0)
    );
    assert_eq!(
        w.call("sound_isplaying", &[Value::Str("HenesysBGM".into())])
            .unwrap(),
        r(1.0)
    );

    // sound_stop_all (1 site): every slot clears.
    w.call("sound_stop_all", &[]).unwrap();
    assert_eq!(
        w.call("sound_isplaying", &[Value::Str("Jump".into())])
            .unwrap(),
        r(0.0)
    );
    assert_eq!(
        w.call("sound_isplaying", &[Value::Str("HenesysBGM".into())])
            .unwrap(),
        r(0.0)
    );
}

/// Clause 1: a name that is not in the mixer's slot table reads 0 —
/// the runner's FUN_00487354 range check (the slot array's occupied
/// byte) answers 0 for it.
#[test]
fn m5_unknown_sound_reads_zero() {
    let mut w = world_with_sounds();
    assert_eq!(
        w.call("sound_isplaying", &[Value::Str("NotASound".into())])
            .unwrap(),
        r(0.0)
    );
    assert_eq!(
        w.call("sound_isplaying", &[Value::Real(-1.0)]).unwrap(),
        r(0.0),
        "the range check rejects a negative index"
    );
}
