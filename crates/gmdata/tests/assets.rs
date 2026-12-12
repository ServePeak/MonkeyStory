//! Task 9: backgrounds and fonts.

use gmdata::background::read as read_background;
use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::font::read as read_font;
use gmdata::stream::parse;

fn sections() -> Option<gmdata::stream::Stream> {
    let bytes = std::fs::read(executable()?).ok()?;
    let header = find_header(&bytes).expect("a header");
    let preamble = find_preamble(&bytes, header).expect("a preamble");
    let data =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let decoded = unshuffle(&preamble, data).expect("a permutation key");
    Some(parse(&decoded).expect("a stream"))
}

#[test]
fn there_are_154_backgrounds_each_consumed_exactly() {
    let s = sections().expect("fixture present (G1: no vacuous skips)");
    let list: Vec<_> = s.sections[2]
        .records
        .iter()
        .filter_map(|r| read_background(&r.decode().ok()?).ok())
        .collect();
    assert_eq!(list.len(), 154);
    let nonempty = list.iter().filter(|b| b.bitmap.width > 0).count();
    assert!(
        nonempty > 100,
        "most backgrounds have pixels, got {nonempty}"
    );
    // The note's example: background5 is 640x480.
    let b5 = list
        .iter()
        .find(|b| b.name == "background5")
        .expect("background5");
    assert_eq!((b5.bitmap.width, b5.bitmap.height), (640, 480));
}

#[test]
fn there_are_three_fonts_with_the_recorded_atlas_shapes() {
    let s = sections().expect("fixture present (G1: no vacuous skips)");
    let list: Vec<_> = s.sections[5]
        .records
        .iter()
        .filter_map(|r| read_font(&r.decode().ok()?).ok())
        .collect();
    assert_eq!(list.len(), 3);
    let by_name = |n: &str| list.iter().find(|f| f.name == n).unwrap();
    let f0 = by_name("font0");
    assert_eq!(
        (f0.face.as_str(), f0.size, f0.first_char, f0.last_char),
        ("Arial", 12, 32, 127)
    );
    assert_eq!((f0.atlas.width, f0.atlas.height), (256, 76));
    assert_eq!(
        f0.atlas.pixels().len(),
        256 * 76,
        "one byte per atlas pixel"
    );
    let lvl = by_name("leveldrawer");
    assert_eq!(
        (lvl.size, lvl.atlas.width, lvl.atlas.height),
        (14, 256, 115)
    );
    let desc = by_name("Discriptionfont");
    assert_eq!(
        (desc.size, desc.atlas.width, desc.atlas.height),
        (10, 128, 102)
    );
}

#[test]
fn every_font_has_six_full_tables() {
    let s = sections().expect("fixture present (G1: no vacuous skips)");
    let list: Vec<_> = s.sections[5]
        .records
        .iter()
        .filter_map(|r| read_font(&r.decode().ok()?).ok())
        .collect();
    for f in &list {
        assert_eq!(f.tables.len(), 6, "{}", f.name);
        for t in &f.tables {
            assert_eq!(t.len(), 256, "{}", f.name);
        }
    }
    // A used glyph has a non-zero advance somewhere in the six tables.
    let f0 = list.iter().find(|f| f.name == "font0").unwrap();
    let nonzero = f0.tables.iter().flatten().any(|&v| v != 0);
    assert!(nonzero, "font0's tables are entirely zero");
}

#[test]
fn gaps_probe() {
    let path = std::env::var("MONKEYSTORY_EXE").expect("fixture present (G1: no vacuous skips)");
    let bytes = std::fs::read(path).unwrap();
    let header = gmdata::container::find_header(&bytes).unwrap();
    let pre = gmdata::container::find_preamble(&bytes, header).unwrap();
    let payload = &bytes[pre.payload_offset..pre.payload_offset + pre.payload_len];
    let stream =
        gmdata::stream::parse(&gmdata::container::unshuffle(&pre, payload.to_vec()).unwrap())
            .unwrap();
    for (i, s) in stream.sections.iter().enumerate() {
        let gaps: Vec<usize> = s
            .records
            .iter()
            .enumerate()
            .filter(|(_, r)| r.decode().map(|d| d.name.is_none()).unwrap_or(true))
            .map(|(k, _)| k)
            .collect();
        if !gaps.is_empty() {
            eprintln!(
                "section {i}: {} slots, {} gaps, first {:?}, last {:?}",
                s.records.len(),
                gaps.len(),
                &gaps[..gaps.len().min(6)],
                &gaps[gaps.len().saturating_sub(3)..]
            );
        }
    }
}
