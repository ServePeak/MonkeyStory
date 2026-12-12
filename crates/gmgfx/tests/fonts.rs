//! Fonts: the atlas, rendered so its glyph positions can be read off the pixels.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::font::{read as read_font, Font};
use gmdata::stream::parse as parse_stream;

fn fonts() -> Option<Vec<Font>> {
    let bytes = std::fs::read(executable()?).ok()?;
    let header = find_header(&bytes).expect("header");
    let preamble = find_preamble(&bytes, header).expect("preamble");
    let data =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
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
    out.extend_from_slice(&font.atlas.pixels());
    out
}

#[test]
fn the_atlas_is_a_glyph_sheet_and_its_bytes_are_a_plausible_alpha_map() {
    let list = fonts().expect("fixture present (G1: no vacuous skips)");
    let f0 = list.iter().find(|f| f.name == "font0").expect("font0");
    assert_eq!((f0.atlas.width, f0.atlas.height), (256, 76));
    assert_eq!(f0.atlas.pixels().len(), 256 * 76);
    // A glyph sheet is mostly background (0) with some inked pixels.
    let zero = f0.atlas.pixels().iter().filter(|b| **b == 0).count();
    let inked = f0.atlas.pixels().iter().filter(|b| **b > 0).count();
    assert!(
        zero > inked,
        "most of the sheet is empty: {zero} zeros vs {inked} inked"
    );
    assert!(inked > 100, "but something is drawn: {inked}");
    for f in &list {
        let path = std::env::temp_dir().join(format!("atlas_{}.pgm", f.name));
        std::fs::write(&path, atlas_pgm(f)).expect("pgm");
        eprintln!(
            "{}: {}x{} written to {}",
            f.name,
            f.atlas.width,
            f.atlas.height,
            path.display()
        );
    }
}

/// The ink bounds of one character's cell in the atlas, by column and row
/// scanning: the leftmost/rightmost inked column and top/bottom inked row.
fn ink_bounds(f: &Font, ch: u8) -> Option<(u32, u32, u32, u32)> {
    let w = f.atlas.width as usize;
    let h = f.atlas.height as usize;
    let rows = 4usize;
    let row_h = h / rows;
    let index = (ch as usize).saturating_sub(f.first_char as usize);
    // Characters fill the rows in code order; find this one's cell by walking.
    let per_row: Vec<usize> = vec![33, 23, 32, 8];
    let mut start = 0usize;
    let mut row = 0usize;
    for (r, n) in per_row.iter().enumerate() {
        if index < start + n {
            row = r;
            break;
        }
        start += n;
    }
    let col = index - start;
    let cell_w = w / per_row[row].max(1);
    let x0 = col * cell_w;
    let y0 = row * row_h;
    let (mut l, mut r_, mut t, mut b) = (usize::MAX, 0usize, usize::MAX, 0usize);
    for y in y0..(y0 + row_h).min(h) {
        for x in x0..(x0 + cell_w).min(w) {
            if f.atlas.pixels()[y * w + x] > 0 {
                l = l.min(x);
                r_ = r_.max(x);
                t = t.min(y);
                b = b.max(y);
            }
        }
    }
    if l == usize::MAX {
        return None;
    }
    Some((l as u32, t as u32, (r_ - l + 1) as u32, (b - t + 1) as u32))
}

#[test]
fn report_glyph_geometry_against_the_tables() {
    let list = fonts().expect("fixture present (G1: no vacuous skips)");
    for f in &list {
        eprintln!("== {} {}x{}", f.name, f.atlas.width, f.atlas.height);
        for ch in ['A', 'g', '0', 'W', ' '] {
            let i = ch as usize;
            let tables: Vec<u32> = f.tables.iter().map(|t| t[i]).collect();
            let ink = ink_bounds(f, ch as u8);
            eprintln!("  {ch:?} tables {tables:?} ink {ink:?}");
        }
    }
}
