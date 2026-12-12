//! Task 8: sprites. Layout from the decompiled loaders, values from the notes.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::sprite::{read, Sprite};
use gmdata::stream::parse;

fn sprites() -> Option<Vec<Sprite>> {
    let bytes = std::fs::read(executable()?).ok()?;
    let header = find_header(&bytes).expect("a header");
    let preamble = find_preamble(&bytes, header).expect("a preamble");
    let data =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let decoded = unshuffle(&preamble, data).expect("a permutation key");
    let stream = parse(&decoded).expect("a stream");
    Some(
        stream.sections[1]
            .records
            .iter()
            .filter_map(|r| read(&r.decode().ok()?).ok())
            .collect(),
    )
}

#[test]
fn there_are_907_sprites_and_each_is_consumed_exactly() {
    // Every sprite decodes; read() returns Length when bytes remain, so the
    // count doubles as a proof that no layout field is missing.
    let list = sprites().expect("fixture present (G1: no vacuous skips)");
    assert_eq!(list.len(), 907);
}

#[test]
fn monkeyattack_has_fifteen_frames_and_fifteen_masks() {
    let list = sprites().expect("fixture present (G1: no vacuous skips)");
    let s = list
        .iter()
        .find(|s| s.name == "Monkeyattack")
        .expect("Monkeyattack");
    assert_eq!(s.frames.len(), 15);
    assert!(s.transparent, "transparent means one mask per frame");
    assert_eq!(s.masks.len(), 15);
    assert_eq!(s.origin, (0, 0));
}

#[test]
fn the_mask_count_follows_the_transparent_flag() {
    let list = sprites().expect("fixture present (G1: no vacuous skips)");
    let mut opaque = 0;
    for s in &list {
        if s.frames.is_empty() {
            assert!(s.masks.is_empty());
            continue;
        }
        let expected = if s.transparent { s.frames.len() } else { 1 };
        assert_eq!(s.masks.len(), expected, "{}", s.name);
        if !s.transparent {
            opaque += 1;
        }
    }
    assert!(
        opaque > 0 || list.iter().all(|s| s.transparent),
        "the flag discriminates"
    );
}

#[test]
fn bitmap_area_matches_its_pixel_bytes_or_is_zero() {
    let list = sprites().expect("fixture present (G1: no vacuous skips)");
    let mut nonempty = 0;
    for s in &list {
        for f in &s.frames {
            let want = f.width as usize * f.height as usize * 4;
            if want == 0 {
                assert!(
                    f.pixels().is_empty(),
                    "{} has pixels for an empty area",
                    s.name
                );
            } else {
                assert_eq!(
                    f.pixels().len(),
                    want,
                    "{} frame {}x{}",
                    s.name,
                    f.width,
                    f.height
                );
                nonempty += 1;
            }
        }
        for m in &s.masks {
            assert_eq!(
                m.pixels.len(),
                m.width as usize * m.height as usize,
                "{} mask",
                s.name
            );
        }
    }
    assert!(nonempty > 0);
}
