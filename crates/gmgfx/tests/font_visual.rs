#[test]
fn draw_with_the_real_font() {
    use gmdata::container::{find_header, find_preamble, unshuffle};
    use gmdata::fixtures::executable;
    use gmdata::font::read as read_font;
    use gmdata::stream::parse as parse_stream;
    use gmgfx::canvas::Canvas;
    use gmgfx::text::draw_text;
    let path = executable().expect("fixture present (G1: no vacuous skips)");
    let bytes = std::fs::read(&path).unwrap();
    let header = find_header(&bytes).unwrap();
    let pre = find_preamble(&bytes, header).unwrap();
    let data = bytes[pre.payload_offset..pre.payload_offset + pre.payload_len].to_vec();
    let st = parse_stream(&unshuffle(&pre, data).unwrap()).unwrap();
    let fonts: Vec<_> = st.sections[5]
        .records
        .iter()
        .filter_map(|r| read_font(&r.decode().ok()?).ok())
        .collect();
    let f = fonts.iter().find(|f| f.name == "font0").unwrap();
    let mut c = Canvas::new(400, 60);
    c.fill_gm_colour(0x00102030);
    draw_text(&mut c, f, "MonkeyStory 1:1", 4.0, 4.0, [255, 255, 255, 255]);
    draw_text(
        &mut c,
        f,
        "abcdefg 0123456789",
        4.0,
        24.0,
        [255, 200, 0, 255],
    );
    // Hypothesis: the stream stores the tables transposed, character-major -
    // six u32 per character - so tables[t][ch] is reading stride 256 when the
    // real stride is 6.
    let flat: Vec<u32> = f.tables.iter().flat_map(|t| t.iter().copied()).collect();
    for ch in *b"ABCDEg0" {
        let row: Vec<u32> = (0..6)
            .map(|t| flat.get(t * 256 + ch as usize).copied().unwrap_or(0))
            .collect();
        let transposed: Vec<u32> = (0..6)
            .map(|t| flat.get(ch as usize * 6 + t).copied().unwrap_or(0))
            .collect();
        eprintln!(
            "  {:?} as-stored {:?} transposed {:?}",
            ch as char, row, transposed
        );
    }
    let out = std::env::temp_dir().join("font_test.ppm");
    c.save_ppm(out.to_str().unwrap()).unwrap();
    let inked = c
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|p| p[0] > 200)
        .count();
    eprintln!("written to {}; {} lit pixels", out.display(), inked);
    // The six tables are settled as class offsets, but the stream-to-class
    // mapping is not: font0's tables give a zero height for every glyph, so the
    // drawer has no box to draw in. Asserting that keeps this test honest.
    // With the tables read character-major, the boxes are the ones the builder
    // computed, so the string draws.
    assert!(inked > 500, "the string should draw: {inked} lit pixels");
    eprintln!("{} lit pixels drawn", inked);
}
