//! The sound table, the seam, music extraction and the eleven unplayable tracks.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::sound::{read as read_sound, Sound};
use gmdata::stream::parse as parse_stream;
use gmsnd::backend::{Backend, Call, NullBackend};
use gmsnd::music::{MusicPlayer, Outcome};
use gmsnd::table::{Kind, Table};

fn sounds() -> Option<Vec<Sound>> {
    let bytes = std::fs::read(executable()?).ok()?;
    let header = find_header(&bytes).expect("header");
    let preamble = find_preamble(&bytes, header).expect("preamble");
    let data =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let stream = parse_stream(&unshuffle(&preamble, data).expect("key")).expect("stream");
    Some(
        stream.sections[0]
            .records
            .iter()
            .filter_map(|r| read_sound(&r.decode().ok()?).ok())
            .collect(),
    )
}

#[test]
fn the_table_has_forty_six_sounds_classified_by_extension() {
    let list = sounds().expect("fixture present (G1: no vacuous skips)");
    let t = Table::from_sounds(&list);
    assert_eq!(t.len(), 46);
    assert_eq!(t.get("HenesysBGM").unwrap().kind, Kind::Music);
    assert_eq!(t.get("Jump").unwrap().kind, Kind::Effect);
    assert_eq!(t.get("Jump").unwrap().bytes.len(), 5_818);
    assert_eq!(t.get("HenesysBGM").unwrap().bytes.len(), 1_284_306);
}

/// The real backend clears its MCI channel on `stop(name)`. The recorder must
/// do the same or the next `play_music` emits a spurious second Stop.
#[test]
fn stopping_named_music_clears_the_music_channel() {
    let mut backend = NullBackend::new();
    backend.play_music("HenesysBGM", "/tmp/henesis.mp3", true);
    backend.stop("HenesysBGM");
    backend.play_music("DungeonBGM", "/tmp/dungeon.mp3", true);
    let stops = backend
        .calls()
        .iter()
        .filter(|c| matches!(c, Call::Stop { .. }))
        .count();
    assert_eq!(stops, 1, "one Stop, not two: {:?}", backend.calls());
}

#[test]
fn music_is_extracted_to_a_file_and_handed_to_the_backend() {
    let list = sounds().expect("fixture present (G1: no vacuous skips)");
    let t = Table::from_sounds(&list);
    let dir = std::env::temp_dir().join("gmsnd-test");
    std::fs::create_dir_all(&dir).unwrap();
    let mut backend = NullBackend::new();
    let mut player = MusicPlayer::default();
    let out = player.play(&t, &mut backend, "HenesysBGM", true, &dir);
    let path = match &out {
        Outcome::Playing { path } => path.clone(),
        other => panic!("expected playing, got {other:?}"),
    };
    assert!(path.ends_with("HenesysBGM.mp3"));
    let written = std::fs::read(&path).unwrap();
    assert_eq!(written.len(), 1_284_306, "the sample bytes are written out");
    assert_eq!(&written[..3], b"ID3");
    match &backend.calls()[0] {
        Call::Music { name, looping, .. } => {
            assert_eq!(name, "HenesysBGM");
            assert!(looping);
        }
        other => panic!("{other:?}"),
    }
    assert!(backend.is_playing("HenesysBGM"));
    // Playing again reuses the file rather than rewriting it.
    let out2 = player.play(&t, &mut backend, "HenesysBGM", true, &dir);
    assert_eq!(out, out2);
}

#[test]
fn a_music_name_of_127_bytes_is_refused_without_playing() {
    assert!(Table::name_too_long(&"x".repeat(127)));
    assert!(!Table::name_too_long(&"x".repeat(126)));
    let dir = std::env::temp_dir();
    let mut backend = NullBackend::new();
    let mut player = MusicPlayer::default();
    let long = "x".repeat(127);
    let out = player.play(&Table::default(), &mut backend, &long, false, &dir);
    assert_eq!(out, Outcome::NameTooLong);
    assert!(backend.calls().is_empty(), "nothing was even attempted");
}

#[test]
fn the_eleven_ambiguous_tracks_are_handed_through_and_refused() {
    const ELEVEN: [&str; 11] = [
        "FlorinaBGM",
        "LuonBGM",
        "ShipBGM",
        "LeafreBGM",
        "ZomblordsBGM",
        "FangbladeBGM",
        "DeepLeafBGM",
        "RellikBGM",
        "YuriBGM",
        "TreesBGM",
        "CityBGM",
    ];
    let list = sounds().expect("fixture present (G1: no vacuous skips)");
    let t = Table::from_sounds(&list);
    let dir = std::env::temp_dir().join("gmsnd-eleven");
    std::fs::create_dir_all(&dir).unwrap();
    for name in ELEVEN {
        let entry = t.get(name).unwrap_or_else(|| panic!("{name} exists"));
        // Their bytes do not start with a container marker, which is why the
        // original cannot play them either.
        assert!(
            !entry.bytes.starts_with(b"ID3")
                && !(entry.bytes[0] == 0xFF && entry.bytes[1] & 0xE0 == 0xE0),
            "{name} should not look like an MP3"
        );
        let mut backend = NullBackend::new();
        backend.refuse(name);
        let mut player = MusicPlayer::default();
        let out = player.play(&t, &mut backend, name, true, &dir);
        assert!(matches!(out, Outcome::Refused { .. }), "{name}: {out:?}");
        assert!(!backend.is_playing(name), "{name} must not report music");
    }
}

#[test]
fn an_unknown_sound_is_missing_not_an_error() {
    let mut backend = NullBackend::new();
    let mut player = MusicPlayer::default();
    assert_eq!(
        player.play(
            &Table::default(),
            &mut backend,
            "Nope",
            false,
            &std::env::temp_dir()
        ),
        Outcome::Missing
    );
}

/// A deleted cache file must be re-extracted on the next play, not reused as
/// a path to nothing.
#[test]
fn a_deleted_music_cache_is_re_extracted() {
    let list = sounds().expect("fixture present (G1: no vacuous skips)");
    let table = Table::from_sounds(&list);
    let dir = std::env::temp_dir().join("gmsnd-reextract-test");
    let _ = std::fs::remove_dir_all(&dir);
    let mut backend = NullBackend::new();
    let mut player = MusicPlayer::default();
    let first = player.play(&table, &mut backend, "HenesysBGM", true, &dir);
    let path = match first {
        Outcome::Playing { path } => std::path::PathBuf::from(path),
        other => panic!("first play: {other:?}"),
    };
    assert!(path.is_file());
    std::fs::remove_file(&path).expect("delete cached sample");
    let second = player.play(&table, &mut backend, "HenesysBGM", true, &dir);
    assert!(
        matches!(second, Outcome::Playing { .. }),
        "second play: {second:?}"
    );
    assert!(path.is_file(), "the sample was written again");
}
