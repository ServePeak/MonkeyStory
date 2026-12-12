//! Task 4: the decoded stream. Values from the reader and the notes.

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
fn the_stream_begins_with_the_recorded_filler_and_serial() {
    let s = stream().expect("fixture present (G1: no vacuous skips)");
    assert_eq!(s.filler, 2_820);
    assert_eq!(s.zero, 0);
    assert_eq!(s.word, 0x0006_4573);
    assert_eq!(s.serial_hex(), "7e56f65654b46b44ae5fff14e8a10068");
}

#[test]
fn the_constants_are_exactly_the_six_the_loader_holds() {
    let s = stream().expect("fixture present (G1: no vacuous skips)");
    let expected: Vec<(String, String)> = [
        ("vertical_indent", "48"),
        ("horizontal_indent", "10"),
        ("map_view", "0"),
        ("back_alpha", "0.5"),
        ("back_color", "c_dkgray"),
        ("map_size", "16"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect();
    assert_eq!(s.constants, expected);
}

#[test]
fn there_are_nine_sections_with_the_recorded_slot_counts() {
    let s = stream().expect("fixture present (G1: no vacuous skips)");
    let slots: Vec<usize> = s.sections.iter().map(|x| x.records.len()).collect();
    assert_eq!(slots, vec![50, 984, 173, 1, 16, 4, 2, 957, 86]);
    let total: usize = slots.iter().sum();
    assert_eq!(total, 2_273);
}
