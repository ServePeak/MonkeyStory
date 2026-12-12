//! Task 6: scripts. Values from `decompile/notes/subsystem-data-formats.md`
//! and a dump of the record itself.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::script::{read, Script};
use gmdata::stream::{parse, Stream};

fn sections() -> Option<Stream> {
    let bytes = std::fs::read(executable()?).ok()?;
    let header = find_header(&bytes).expect("a header");
    let preamble = find_preamble(&bytes, header).expect("a preamble");
    let data =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let decoded = unshuffle(&preamble, data).expect("a permutation key");
    Some(parse(&decoded).expect("a stream"))
}

fn scripts() -> Option<Vec<Script>> {
    let s = sections()?;
    let out: Vec<Script> = s.sections[4]
        .records
        .iter()
        .filter_map(|r| read(&r.decode().ok()?).ok())
        .collect();
    Some(out)
}

#[test]
fn there_are_fourteen_scripts() {
    let list = scripts().expect("fixture present (G1: no vacuous skips)");
    let names: Vec<&str> = list.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names.len(), 14, "{names:?}");
    for expected in [
        "healthbar",
        "mpbar",
        "expbar",
        "Debug",
        "get_nth",
        "slotre",
        "FangBladedraw",
    ] {
        assert!(
            names.contains(&expected),
            "{expected} missing from {names:?}"
        );
    }
}

#[test]
fn the_debug_script_is_the_recorded_source() {
    let list = scripts().expect("fixture present (G1: no vacuous skips)");
    let debug = list.iter().find(|s| s.name == "Debug").expect("Debug");
    assert_eq!(debug.source.len(), 6_422);
    assert!(debug.source.starts_with("//MonkeyStory Stat debugger\r\n"));
    assert!(debug.source.contains("buy=get_integer(No,0)"));
    assert!(debug.source.trim_end().ends_with('}'));
}

#[test]
fn line_endings_are_crlf_and_not_normalised() {
    let list = scripts().expect("fixture present (G1: no vacuous skips)");
    let debug = list.iter().find(|s| s.name == "Debug").expect("Debug");
    assert_eq!(debug.source.matches("\r\n").count(), 204);
    assert_eq!(
        debug.source.matches('\n').count(),
        204,
        "no lone LF may appear"
    );
}
