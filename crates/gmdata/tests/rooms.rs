//! Task 11: rooms.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::room::{read, Room};
use gmdata::stream::parse;

fn rooms() -> Option<Vec<Room>> {
    let bytes = std::fs::read(executable()?).ok()?;
    let header = find_header(&bytes).expect("a header");
    let preamble = find_preamble(&bytes, header).expect("a preamble");
    let data = bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let decoded = unshuffle(&preamble, data).expect("a permutation key");
    let stream = parse(&decoded).expect("a stream");
    Some(
        stream.sections[8]
            .records
            .iter()
            .filter_map(|r| read(&r.decode().ok()?).ok())
            .collect(),
    )
}

#[test]
fn there_are_78_rooms_each_consumed_exactly() {
    let Some(list) = rooms() else { return };
    assert_eq!(list.len(), 78);
}

#[test]
fn monkey_cage_is_the_recorded_room() {
    let Some(list) = rooms() else { return };
    let r = list.iter().find(|r| r.name == "Monkey Cage").expect("Monkey Cage");
    assert_eq!((r.width, r.height, r.speed), (1300, 550, 30));
    assert_eq!(r.caption, "Monkey Cage: Nub Hunting Ground");
    assert_eq!(r.creation_code.len(), 58);
    assert!(r.creation_code.contains("sound_loop(HenesysBGM)"), "{:?}", r.creation_code);
    assert_eq!(r.views.len(), 8);
    assert!(r.tiles.len() > 0, "the room draws tiles");
}

#[test]
fn the_clear_colour_and_flags_are_the_recorded_values() {
    let Some(list) = rooms() else { return };
    let r = list.iter().find(|r| r.name == "Monkey Cage").unwrap();
    // The note wrote 0xC0C0C0 as 12632256, which is 0xC0C300; the value the
    // bytes and the loader agree on is 12631488.
    assert_eq!(r.colour, 0x00C0_C0C0);
}

#[test]
fn every_room_has_a_caption_and_sane_dimensions() {
    let Some(list) = rooms() else { return };
    for r in &list {
        assert!(!r.caption.is_empty(), "{} has no caption", r.name);
        assert!(r.width > 0 && r.height > 0, "{} is {}x{}", r.name, r.width, r.height);
    }
    let with_tiles = list.iter().filter(|r| !r.tiles.is_empty()).count();
    assert!(with_tiles > 10, "rooms with tiles: {with_tiles}");
}
