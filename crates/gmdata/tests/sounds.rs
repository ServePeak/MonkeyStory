//! Task 7: sounds. Values from the record bytes and the data-formats note.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::sound::{read, Sound};
use gmdata::stream::parse;

fn sounds() -> Option<Vec<Sound>> {
    let bytes = std::fs::read(executable()?).ok()?;
    let header = find_header(&bytes).expect("a header");
    let preamble = find_preamble(&bytes, header).expect("a preamble");
    let data =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let decoded = unshuffle(&preamble, data).expect("a permutation key");
    let stream = parse(&decoded).expect("a stream");
    Some(
        stream.sections[0]
            .records
            .iter()
            .filter_map(|r| read(&r.decode().ok()?).ok())
            .collect(),
    )
}

#[test]
fn there_are_forty_six_sounds_and_every_one_is_consumed_exactly() {
    let list = sounds().expect("fixture present (G1: no vacuous skips)");
    assert_eq!(list.len(), 46, "46 real sounds; read() rejects any tail");
}

#[test]
fn henesysbgm_is_the_recorded_mp3() {
    let list = sounds().expect("fixture present (G1: no vacuous skips)");
    let bgm = list
        .iter()
        .find(|s| s.name == "HenesysBGM")
        .expect("HenesysBGM");
    assert_eq!(bgm.extension, ".mp3");
    assert_eq!(bgm.original_file, "Bgm01-CavaBien.mp3");
    assert!(bgm.embedded);
    let audio = bgm.audio.as_ref().expect("embedded audio");
    assert_eq!(audio.len(), 1_284_306);
    assert_eq!(&audio[..3], b"ID3", "an ID3-tagged MP3");
    assert_eq!((bgm.volume, bgm.pan, bgm.field14), (1.0, 0.0, 1));
}

#[test]
fn jump_is_a_riff_wave_with_the_recorded_gain() {
    let list = sounds().expect("fixture present (G1: no vacuous skips)");
    let jump = list.iter().find(|s| s.name == "Jump").expect("Jump");
    assert_eq!(jump.extension, ".wav");
    assert_eq!(jump.original_file, "Game-Jump.wav");
    let audio = jump.audio.as_ref().expect("embedded audio");
    assert_eq!(audio.len(), 5_818);
    assert_eq!(&audio[..4], b"RIFF");
    // Exactly the stored double: 0.92, the sound's volume.
    assert_eq!(jump.volume.to_bits(), 0x3FED_70A3_D70A_3D71);
    assert_eq!((jump.pan, jump.field14), (0.0, 1));
}

#[test]
fn embedded_samples_are_their_declared_container_except_the_eleven_ambiguous_bgms() {
    // Samples are stored verbatim, so their first bytes identify the container.
    // Thirty-five do. Eleven BGM tracks do not: they share one identical
    // 16-byte prefix, a 14-byte repeating window, and a tail that is a 4-byte
    // period (00 20 00 20 ...), which no MP3 produces. The bytes are still the
    // bytes the loader hands to MCI, so the reader keeps them; what those tracks
    // actually are is an open question recorded in the data-formats note, not
    // something this reader may silently reinterpret.
    let list = sounds().expect("fixture present (G1: no vacuous skips)");
    let mut exceptions = Vec::new();
    for s in list.iter().filter(|s| s.embedded) {
        let audio = s.audio.as_ref().unwrap();
        assert!(!audio.is_empty(), "{} has no bytes", s.name);
        let ok = match s.extension.as_str() {
            ".wav" => audio.starts_with(b"RIFF"),
            ".mp3" => audio.starts_with(b"ID3") || (audio[0] == 0xFF && audio[1] & 0xE0 == 0xE0),
            _ => false,
        };
        if !ok {
            exceptions.push(s);
        }
    }
    assert_eq!(
        exceptions.len(),
        11,
        "{:?}",
        exceptions.iter().map(|s| &s.name).collect::<Vec<_>>()
    );
    let prefix = b"\x02\x83\xeb\x36\xe4\x4f\x52\xce\x11\x9f\x53\x00\x20\xaf\x0b\xa7";
    for s in &exceptions {
        assert_eq!(s.extension, ".mp3");
        assert_eq!(
            &s.audio.as_ref().unwrap()[..16],
            prefix,
            "{} has its own prefix",
            s.name
        );
    }
    // HenesysBGM is among the well-formed ones.
    let bgm = list.iter().find(|s| s.name == "HenesysBGM").unwrap();
    assert!(bgm.audio.as_ref().unwrap().starts_with(b"ID3"));
}
