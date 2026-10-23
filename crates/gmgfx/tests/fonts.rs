//! Fonts: the atlas, rendered so its glyph positions can be read off the pixels.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::font::{read as read_font, Font};
use gmdata::stream::parse as parse_stream;

fn fonts() -> Option<Vec<Font>> {
    let bytes = std::fs::read(executable()?).ok()?;
    let header = find_header(&bytes).expect("header");
    let preamble = find_preamble(&bytes, header).expect("preamble");
    let data = bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let stream = parse_stream(&unshuffle(&preamble, data).expect("key")).expect("stream");
    Some(
        stream.sections[5]
            .records
            .iter()
            .filter_map(|r| read_font(&r.decode().ok()?).ok())
            .collect(),
    )
}

/// The atlas is one byte per pixel; each value is a coverage/palette byte.
fn atlas_pgm(font: &Font) -> Vec<u8> {
    let mut out = format!("P5\n{} {}\n255\n", font.atlas.width, font.atlas.height).into_bytes();
    out.extend_from_slice(&font.atlas.pixels);
    out
}

#[test]
fn the_atlas_is_a_glyph_sheet_and_its_bytes_are_a_plausible_alpha_map() {
    let Some(list) = fonts() else { return };
    let f0 = list.iter().find(|f| f.name == "font0").expect("font0");
    assert_eq!((f0.atlas.width, f0.atlas.height), (256, 76));
    assert_eq!(f0.atlas.pixels.len(), 256 * 76);
    // A glyph sheet is mostly background (0) with some inked pixels.
    let zero = f0.atlas.pixels.iter().filter(|b| **b == 0).count();
    let inked = f0.atlas.pixels.iter().filter(|b| **b > 0).count();
    assert!(zero > inked, "most of the sheet is empty: {zero} zeros vs {inked} inked");
    assert!(inked > 100, "but something is drawn: {inked}");
    for f in &list {
        let path = std::env::temp_dir().join(format!("atlas_{}.pgm", f.name));
        std::fs::write(&path, atlas_pgm(f)).expect("pgm");
        eprintln!("{}: {}x{} written to {}", f.name, f.atlas.width, f.atlas.height, path.display());
    }
}
