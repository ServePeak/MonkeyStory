//! Text alignment: the runner's draw_text (FUN_00549908) shifts the pen by the
//! TOTAL line count for vertical alignment, then measures and shifts each line
//! for horizontal alignment. A single-line draw is the degenerate case of both.
//!
//! These use the real font so the measurement path is the game's own: the
//! synthetic toy font in text.rs has a zero height for most glyphs, which makes
//! any vertical placement assertion meaningless.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::font::{read as read_font, Font};
use gmdata::stream::parse as parse_stream;
use gmgfx::renderer::FrameRenderer;
use gmrt::draw::Op;
use gmrt::render::Renderer;

fn font0() -> Font {
    let path = executable().expect("fixture present (G1: no vacuous skips)");
    let bytes = std::fs::read(&path).unwrap();
    let header = find_header(&bytes).unwrap();
    let pre = find_preamble(&bytes, header).unwrap();
    let data = bytes[pre.payload_offset..pre.payload_offset + pre.payload_len].to_vec();
    let st = parse_stream(&unshuffle(&pre, data).unwrap()).unwrap();
    let fonts: Vec<Font> = st.sections[5]
        .records
        .iter()
        .filter_map(|r| read_font(&r.decode().ok()?).ok())
        .collect();
    fonts
        .into_iter()
        .find(|f| f.name == "font0")
        .expect("font0")
}

/// Render one Text op on a blank canvas and return the ink bounding box.
fn ink_box(text: &str, x: f64, y: f64, halign: i32, valign: i32) -> Option<(i64, i64, i64, i64)> {
    let mut r = FrameRenderer::new(400, 200);
    r.fonts.insert(0, std::sync::Arc::new(font0()));
    r.begin(400, 200);
    r.ops(&[Op::Text {
        font: 0,
        text: text.to_string(),
        x,
        y,
        colour: 0x00FF_FFFF,
        alpha: 1.0,
        halign,
        valign,
    }]);
    r.end();
    let c = &r.canvas;
    let mut bb: Option<(i64, i64, i64, i64)> = None;
    for py in 0..c.height as i64 {
        for px in 0..c.width as i64 {
            if c.get(px, py)[3] != 0 {
                bb = Some(match bb {
                    None => (px, py, px, py),
                    Some((x0, y0, x1, y1)) => (x0.min(px), y0.min(py), x1.max(px), y1.max(py)),
                });
            }
        }
    }
    bb
}

/// Kills: applying valign to a single line only (the shift is by line COUNT),
/// or ignoring the alignment entirely.
#[test]
fn valign_shifts_by_the_total_line_count_not_per_line() {
    // Two lines at y=100, top-aligned: the first line's ink starts at y=100.
    let top = ink_box("A\nB", 10.0, 100.0, 0, 0).expect("two lines draw");
    let lh = gmgfx::text::line_height(&font0());
    assert!(lh > 0.0, "the font has a line height");
    // Bottom-aligned: shifted up by 2*line_height, so line one's ink starts at
    // 100 - 2*lh (in the same pixel space).
    let bottom = ink_box("A\nB", 10.0, 100.0, 0, 2).expect("two lines draw");
    assert_eq!(
        top.1 - bottom.1,
        (2.0 * lh) as i64,
        "bottom alignment shifts the block up by the full two-line height: top {:?} bottom {:?}",
        top,
        bottom
    );
    // Middle: half the block height.
    let middle = ink_box("A\nB", 10.0, 100.0, 0, 1).expect("two lines draw");
    assert_eq!(
        top.1 - middle.1,
        lh as i64,
        "centre alignment shifts by half the block height"
    );
}

/// Kills: treating a multi-line string as one run (the newline must break the
/// line and reset the pen to x).
#[test]
fn a_newline_starts_a_new_line_at_the_original_x() {
    let one = ink_box("A", 10.0, 100.0, 0, 0).expect("one line draws");
    let two = ink_box("A\nB", 10.0, 100.0, 0, 0).expect("two lines draw");
    let lh = gmgfx::text::line_height(&font0()) as i64;
    assert_eq!(one.0, two.0, "both lines start at the same left edge");
    // The second line's ink sits exactly one line height below the first
    // line's ink, and both glyphs have the same ink height, so the block's
    // bottom edge moves down by precisely the line height.
    assert_eq!(
        two.3,
        one.3 + lh,
        "the second line starts a line height lower: one {one:?} two {two:?}"
    );
    assert_eq!(two.1, one.1, "the first line is unmoved: {two:?}");
}

/// FUN_005493e4 does not emit a trailing empty line: "A\n" is one line, so
/// bottom alignment shifts by one line height, not two.
#[test]
fn a_trailing_newline_does_not_add_a_phantom_line() {
    let lh = gmgfx::text::line_height(&font0()) as i64;
    let top = ink_box("A\n", 10.0, 100.0, 0, 0).expect("draws");
    let bottom = ink_box("A\n", 10.0, 100.0, 0, 2).expect("draws");
    assert_eq!(
        top.1 - bottom.1,
        lh,
        "one line, not two: {top:?} {bottom:?}"
    );
}

/// Kills: centring/right-aligning against the whole string instead of each
/// line, and off-by-one width measurement.
#[test]
fn halign_centres_and_right_aligns_each_line_on_x() {
    let left = ink_box("MM", 200.0, 50.0, 0, 0).expect("draws");
    let centre = ink_box("MM", 200.0, 50.0, 1, 0).expect("draws");
    let right = ink_box("MM", 200.0, 50.0, 2, 0).expect("draws");
    let w = left.2 - left.0 + 1;
    // FUN_005193a8 places a glyph at pen + its left bearing, not at the
    // bare pen. font0's M has a bearing of one pixel.
    let bearing = gmgfx::text::Table::of(&font0(), gmgfx::text::Table::Bearing, b'M') as i64;
    assert_eq!(
        left.0,
        200 + bearing,
        "left-aligned ink starts at pen + bearing"
    );
    assert!(
        (centre.0 - (200 - w / 2)).abs() <= 2,
        "centred ink starts near x - width/2: centre {:?} width {}",
        centre,
        w
    );
    // The alignment shifts by the measured pen width (the sum of advances),
    // so the last glyph's ink stops one advance-to-width gap short of x.
    let gap = gmgfx::text::Table::of(&font0(), gmgfx::text::Table::Advance, b'M')
        - gmgfx::text::Table::of(&font0(), gmgfx::text::Table::Width, b'M');
    assert_eq!(
        right.2,
        200 + bearing - gap as i64 - 1,
        "right-aligned ink ends at pen + bearing - gap - 1: {right:?}"
    );
    // Each line aligns independently: the shorter line must not drag the
    // longer one's right edge.
    let mixed = ink_box("MM\nI", 200.0, 50.0, 2, 0).expect("draws");
    assert_eq!(
        mixed.2, right.2,
        "the widest line still ends at the same edge: {mixed:?}"
    );
}

/// `Op::Sprite` carries `rot` and the renderer pivots about the sprite's
/// ORIGIN: a 90° rotation of a wide bar must produce a tall bar.
#[test]
fn a_rotated_sprite_pivots_about_its_origin() {
    use gmgfx::renderer::FrameRenderer;
    use gmrt::draw::Op;
    use gmrt::render::Renderer;
    // An 8x2 opaque bar, origin at (0,0).
    let draw = |rot: f64| {
        let mut r = FrameRenderer::new(40, 40);
        std::sync::Arc::make_mut(&mut r.textures).insert(
            0,
            vec![gmgfx::texture::Texture::raw(
                8,
                2,
                vec![255; 8 * 2 * 4].into(),
            )],
        );
        r.origins.insert(0, (0.0, 0.0));
        r.begin(40, 40);
        r.ops(&[Op::Sprite {
            sprite: 0,
            subimg: 0.0,
            x: 20.0,
            y: 20.0,
            xscale: 1.0,
            yscale: 1.0,
            rot,
            colour: 0x00FF_FFFF,
            alpha: 1.0,
        }]);
        r.end();
        let mut min = (i64::MAX, i64::MAX);
        let mut max = (i64::MIN, i64::MIN);
        for y in 0..40 {
            for x in 0..40 {
                if r.canvas.get(x, y)[3] != 0 {
                    min = (min.0.min(x), min.1.min(y));
                    max = (max.0.max(x), max.1.max(y));
                }
            }
        }
        (max.0 - min.0 + 1, max.1 - min.1 + 1)
    };
    assert_eq!(draw(0.0), (8, 2), "unrotated: 8 wide, 2 tall");
    let (w, h) = draw(90.0);
    assert!(
        (w - 2).abs() <= 1 && (h - 8).abs() <= 1,
        "rotated 90 degrees the bar is 2 wide and 8 tall, got {w}x{h}"
    );
}
