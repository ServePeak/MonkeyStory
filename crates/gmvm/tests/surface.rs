//! Task 4: the game's own GML is the specification. If the parser cannot read
//! the fourteen shipped scripts, it is not finished.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::script::{read, Script};
use gmdata::stream::parse as parse_stream;
use gmvm::parser::parse;

fn scripts() -> Option<Vec<Script>> {
    let bytes = std::fs::read(executable()?).ok()?;
    let header = find_header(&bytes).expect("a header");
    let preamble = find_preamble(&bytes, header).expect("a preamble");
    let data =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let decoded = unshuffle(&preamble, data).expect("a permutation key");
    let stream = parse_stream(&decoded).expect("a stream");
    Some(
        stream.sections[4]
            .records
            .iter()
            .filter_map(|r| read(&r.decode().ok()?).ok())
            .collect(),
    )
}

#[test]
fn every_shipped_script_parses() {
    let list = scripts().expect("fixture present (G1: no vacuous skips)");
    assert_eq!(list.len(), 14);
    for s in &list {
        if let Err(e) = parse(&s.source) {
            panic!(
                "script {} does not parse: {e}\n--- first 400 bytes ---\n{}",
                s.name,
                &s.source[..s.source.len().min(400)]
            );
        }
    }
}

#[test]
fn the_trees_are_stable() {
    let list = scripts().expect("fixture present (G1: no vacuous skips)");
    let once: Vec<usize> = list
        .iter()
        .map(|s| parse(&s.source).unwrap().len())
        .collect();
    let twice: Vec<usize> = list
        .iter()
        .map(|s| parse(&s.source).unwrap().len())
        .collect();
    assert_eq!(once, twice);
    assert!(once.iter().sum::<usize>() > 0);
}
