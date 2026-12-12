//! Task 5: record framing. Counts from the reader and the notes.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::stream::{parse, Stream};

fn stream() -> Option<Stream> {
    let bytes = std::fs::read(executable()?).ok()?;
    let header = find_header(&bytes).expect("a header");
    let preamble = find_preamble(&bytes, header).expect("a preamble");
    let data =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let decoded = unshuffle(&preamble, data).expect("a permutation key");
    Some(parse(&decoded).expect("a stream"))
}

#[test]
fn there_are_2273_records_of_which_2080_are_named() {
    let s = stream().expect("fixture present (G1: no vacuous skips)");
    let all: usize = s.sections.iter().map(|x| x.records.len()).sum();
    let named: usize = s
        .sections
        .iter()
        .flat_map(|x| x.records.iter())
        .filter(|r| r.decode().map(|d| d.name.is_some()).unwrap_or(false))
        .count();
    assert_eq!(all, 2_273);
    assert_eq!(named, 2_080);
    // The 193 empty slots are the difference between slots and resources per
    // section: 4+77+19+1+2+1+2+79+8.
    assert_eq!(all - named, 193);
}

#[test]
fn every_empty_slot_decodes_to_four_zero_bytes() {
    let s = stream().expect("fixture present (G1: no vacuous skips)");
    for record in s.sections.iter().flat_map(|x| x.records.iter()) {
        let d = record.decode().expect("decodes");
        if d.name.is_none() {
            assert_eq!(
                d.payload,
                vec![0, 0, 0, 0],
                "stored in {} bytes",
                record.stored.len()
            );
        }
    }
}

#[test]
fn the_rooms_section_opens_with_the_cage() {
    let s = stream().expect("fixture present (G1: no vacuous skips)");
    let rooms = &s.sections[8];
    let names: Vec<String> = rooms
        .records
        .iter()
        .filter_map(|r| r.decode().ok()?.name)
        .map(|n| String::from_utf8_lossy(&n).into_owned())
        .collect();
    assert_eq!(names.first().map(String::as_str), Some("Monkey Cage"));
    assert!(names.iter().any(|n| n == "Monkey Story"), "{names:?}");
}

#[test]
fn every_record_decodes() {
    let s = stream().expect("fixture present (G1: no vacuous skips)");
    let mut decoded_from_zlib = 0;
    for record in s.sections.iter().flat_map(|x| x.records.iter()) {
        let payload = record.payload().expect("payload decodes");
        if payload != record.stored {
            decoded_from_zlib += 1;
        }
        assert!(!payload.is_empty(), "a record decodes to nothing");
    }
    assert!(
        decoded_from_zlib > 0,
        "at least one record is stored compressed"
    );
}
