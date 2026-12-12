//! Task 5: the five sound builtins through the seam.

use gmrt::world::World;
use gmvm::host::Host;
use gmvm::value::Value;

fn r(v: f64) -> Value {
    Value::Real(v)
}

fn world_with_sounds() -> World {
    use gmdata::sound::Sound;
    let wav: Vec<u8> = b"RIFF\0\0\0\0WAVE".to_vec();
    let mp3: Vec<u8> = b"ID3\x03\0\0\0\0\0\0\0".to_vec();
    let mk = |name: &str, ext: &str, bytes: Vec<u8>| Sound {
        name: name.into(),
        field4: 0,
        extension: ext.into(),
        original_file: format!("{name}{ext}"),
        embedded: true,
        audio: Some(bytes.into()),
        field18: 0,
        volume: 1.0,
        pan: 0.0,
        field14: 1,
    };
    let sounds = vec![
        mk("Jump", ".wav", wav),
        mk("HenesysBGM", ".mp3", mp3.clone()),
        mk("ElliniaBGM", ".mp3", mp3),
    ];
    let mut w = World::default();
    w.sounds = std::sync::Arc::new(gmsnd::table::Table::from_sounds(&sounds));
    w
}

/// `FUN_0054baa8` rounds the sound index through `FUN_00403498` before
/// `FUN_00487354` looks it up. The old `sound_key` cast turned 0.6 into slot 0
/// and played the effect instead of the music at slot 1.
#[test]
fn action_sound_rounds_its_resource_index() {
    let mut w = world_with_sounds();
    for (slot, name) in ["Jump", "HenesysBGM"].iter().enumerate() {
        w.sound_names.insert(slot as i32, name.to_string());
        w.resources.insert(name.to_string(), slot as f64);
    }
    let recorder = gmsnd::backend::NullBackend::new();
    w.audio = Box::new(recorder.clone());
    gmrt::builtins::call(&mut w, "action_sound", &[r(0.6), r(0.0)]).expect("the action");
    let names: Vec<String> = recorder
        .calls()
        .into_iter()
        .map(|c| match c {
            gmsnd::backend::Call::Music { name, .. } => name,
            gmsnd::backend::Call::Effect { name, .. } => name,
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(
        names,
        vec!["HenesysBGM".to_string()],
        "0.6 rounds to slot 1"
    );
}

#[test]
fn sound_loop_starts_music_and_sound_isplaying_reports_it() {
    let mut w = world_with_sounds();
    let started = w
        .call("sound_loop", &[Value::Str("HenesysBGM".into())])
        .unwrap();
    assert_eq!(started, r(1.0), "the backend accepted it");
    assert_eq!(
        w.call("sound_isplaying", &[Value::Str("HenesysBGM".into())])
            .unwrap(),
        r(1.0)
    );
    w.call("sound_stop", &[Value::Str("HenesysBGM".into())])
        .unwrap();
    assert_eq!(
        w.call("sound_isplaying", &[Value::Str("HenesysBGM".into())])
            .unwrap(),
        r(0.0)
    );
}

#[test]
fn sound_play_plays_an_effect_from_bytes() {
    let mut w = world_with_sounds();
    w.call("sound_play", &[Value::Str("Jump".into())]).unwrap();
    assert_eq!(
        w.call("sound_isplaying", &[Value::Str("Jump".into())])
            .unwrap(),
        r(1.0)
    );
}

#[test]
fn sound_stop_all_clears_everything() {
    let mut w = world_with_sounds();
    w.call("sound_play", &[Value::Str("Jump".into())]).unwrap();
    w.call("sound_loop", &[Value::Str("HenesysBGM".into())])
        .unwrap();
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

#[test]
fn sound_loop_reports_zero_when_the_backend_refuses() {
    let mut w = world_with_sounds();
    // The null backend refuses names it was told to; this stands in for MCI
    // failing on a file it cannot open.
    let null = gmsnd::backend::NullBackend::new();
    null.refuse("HenesysBGM");
    w.audio = Box::new(null);
    let started = w
        .call("sound_loop", &[Value::Str("HenesysBGM".into())])
        .unwrap();
    assert_eq!(started, r(0.0), "a refused track does not report playing");
    assert_eq!(
        w.call("sound_isplaying", &[Value::Str("HenesysBGM".into())])
            .unwrap(),
        r(0.0)
    );
}

/// The game addresses sounds by index, not by name: its compiler turns
/// `sound_loop(HenesysBGM)` into the slot. The runtime has to resolve that slot,
/// or every one of the game's 46 sounds stays silent.
#[test]
fn a_sound_index_resolves_to_its_resource() {
    let path = std::env::var("MONKEYSTORY_EXE").expect("fixture present (G1: no vacuous skips)");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("the game");
    let room = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Cage")
        .expect("the cage");
    let mut world = mkboot::world(&game, room).expect("a world");
    let recorder = gmsnd::backend::NullBackend::new();
    world.audio = Box::new(recorder.clone());
    let hop = world
        .resources
        .get("Jump")
        .copied()
        .expect("the Jump sound") as i32;
    let bgm = world.resources.get("HenesysBGM").copied().expect("the BGM") as i32;
    assert_eq!(world.sound_name(hop), Some("Jump".to_string()));
    assert_eq!(world.sound_name(bgm), Some("HenesysBGM".to_string()));

    // `action_sound` from the game's own records: (sound, loop).
    gmrt::builtins::call(&mut world, "action_sound", &[r(hop as f64), r(0.0)]).expect("the action");
    let played: Vec<String> = recorder
        .calls()
        .into_iter()
        .map(|c| match c {
            gmsnd::backend::Call::Effect { name, .. } => name,
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(
        played,
        vec!["Jump".to_string()],
        "the effect at that index played"
    );

    // `sound_loop(index)` starts the music, and `sound_isplaying(index)` says so.
    let started =
        gmrt::builtins::call(&mut world, "sound_loop", &[r(bgm as f64)]).expect("the call");
    assert_eq!(started, Value::Real(1.0), "the music started");
    let playing =
        gmrt::builtins::call(&mut world, "sound_isplaying", &[r(bgm as f64)]).expect("the call");
    assert_eq!(playing, Value::Real(1.0));
    let extracted = world.audio_dir.join("HenesysBGM.mp3");
    assert!(
        extracted.exists(),
        "the music was written out: {}",
        extracted.display()
    );
    assert_eq!(
        std::fs::metadata(&extracted).map(|m| m.len()).unwrap_or(0),
        1_284_306,
        "with the sample's own bytes"
    );
}

/// The cage's creation code is `if sound_isplaying(HenesysBGM)=0 { sound_loop(...) }`.
/// Running it must leave the room's music playing — the room's own code, not a
/// stand-in.
#[test]
fn the_cages_creation_code_starts_its_music() {
    let path = std::env::var("MONKEYSTORY_EXE").expect("fixture present (G1: no vacuous skips)");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("the game");
    let room = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Cage")
        .expect("the cage");
    assert!(
        room.creation_code.contains("sound_loop"),
        "the room's own code asks for the music: {:?}",
        room.creation_code
    );
    let mut world = mkboot::world(&game, room).expect("a world");
    let bgm = world.resources.get("HenesysBGM").copied().expect("the BGM") as i32;
    mkboot::start(&mut world, room).expect("the room starts");
    let playing =
        gmrt::builtins::call(&mut world, "sound_isplaying", &[r(bgm as f64)]).expect("the call");
    assert_eq!(playing, Value::Real(1.0), "the room's music is playing");
}

/// The runner's MCI music channel is single. `FUN_004859bc` stops the current
/// music (`FUN_00483f28`) before it extracts the next file, so entering a room
/// with a different BGM cannot leave the old one playing underneath. The port
/// only stopped a sink with the *same name*, which let the previous room's BGM
/// bleed through forever.
#[test]
fn a_second_music_track_stops_the_first_one() {
    let mut w = world_with_sounds();
    w.call("sound_loop", &[Value::Str("HenesysBGM".into())])
        .unwrap();
    assert_eq!(
        w.call("sound_isplaying", &[Value::Str("HenesysBGM".into())])
            .unwrap(),
        r(1.0)
    );
    w.call("sound_loop", &[Value::Str("ElliniaBGM".into())])
        .unwrap();
    assert_eq!(
        w.call("sound_isplaying", &[Value::Str("ElliniaBGM".into())])
            .unwrap(),
        r(1.0)
    );
    assert_eq!(
        w.call("sound_isplaying", &[Value::Str("HenesysBGM".into())])
            .unwrap(),
        r(0.0),
        "the old BGM was stopped, not mixed with the new one"
    );
}
