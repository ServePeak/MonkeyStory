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
        audio: Some(bytes),
        field18: 0,
        volume: 1.0,
        pan: 0.0,
        field14: 1,
    };
    let sounds = vec![mk("Jump", ".wav", wav), mk("HenesysBGM", ".mp3", mp3)];
    let mut w = World::default();
    w.sounds = gmsnd::table::Table::from_sounds(&sounds);
    w
}

#[test]
fn sound_loop_starts_music_and_sound_isplaying_reports_it() {
    let mut w = world_with_sounds();
    let started = w.call("sound_loop", &[Value::Str("HenesysBGM".into())]).unwrap();
    assert_eq!(started, r(1.0), "the backend accepted it");
    assert_eq!(w.call("sound_isplaying", &[Value::Str("HenesysBGM".into())]).unwrap(), r(1.0));
    w.call("sound_stop", &[Value::Str("HenesysBGM".into())]).unwrap();
    assert_eq!(w.call("sound_isplaying", &[Value::Str("HenesysBGM".into())]).unwrap(), r(0.0));
}

#[test]
fn sound_play_plays_an_effect_from_bytes() {
    let mut w = world_with_sounds();
    w.call("sound_play", &[Value::Str("Jump".into())]).unwrap();
    assert_eq!(w.call("sound_isplaying", &[Value::Str("Jump".into())]).unwrap(), r(1.0));
}

#[test]
fn sound_stop_all_clears_everything() {
    let mut w = world_with_sounds();
    w.call("sound_play", &[Value::Str("Jump".into())]).unwrap();
    w.call("sound_loop", &[Value::Str("HenesysBGM".into())]).unwrap();
    w.call("sound_stop_all", &[]).unwrap();
    assert_eq!(w.call("sound_isplaying", &[Value::Str("Jump".into())]).unwrap(), r(0.0));
    assert_eq!(w.call("sound_isplaying", &[Value::Str("HenesysBGM".into())]).unwrap(), r(0.0));
}

#[test]
fn sound_loop_reports_zero_when_the_backend_refuses() {
    let mut w = world_with_sounds();
    // The null backend refuses names it was told to; this stands in for MCI
    // failing on a file it cannot open.
    let mut null = gmsnd::backend::NullBackend::new();
    null.refuse("HenesysBGM");
    w.audio = Box::new(null);
    let started = w.call("sound_loop", &[Value::Str("HenesysBGM".into())]).unwrap();
    assert_eq!(started, r(0.0), "a refused track does not report playing");
    assert_eq!(w.call("sound_isplaying", &[Value::Str("HenesysBGM".into())]).unwrap(), r(0.0));
}
