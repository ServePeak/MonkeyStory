//! Drawing with coordinates the game computes by dividing by a variable it
//! never set: an infinity, which must be clipped rather than walked.

use gmgfx::renderer::FrameRenderer;
use gmrt::draw::Op;
use gmrt::render::Renderer;

/// A tiny-but-nonzero divisor yields a finite coordinate that saturates to
/// i64::MAX when rounded. The clip must not overflow on `x0 + w`.
#[test]
fn a_finite_huge_rectangle_is_clipped_without_overflow() {
    let huge = 1e300f64.round() as i64;
    assert!(gmgfx::clip::visible(64, 48, huge, 0, 10, 10).is_none());
    assert!(gmgfx::clip::visible(64, 48, huge - 5, 0, 10, 10).is_none());
}

#[test]
fn an_infinite_rectangle_is_clipped_to_the_canvas() {
    // The minimap's outline: `draw_rectangle(view_xview[map_view] +
    // horizontal_indent, ..., + room_width / map_size, ...)` with `map_size`
    // never assigned is an outline whose right and bottom corners are infinite.
    let mut r = FrameRenderer::new(64, 48);
    r.ops(&[Op::Rectangle {
        x1: 10.0,
        y1: 10.0,
        x2: f64::INFINITY,
        y2: f64::INFINITY,
        filled: false,
        colour: 0x00FF_FFFF,
        alpha: 1.0,
    }]);
    let white = [255, 255, 255, 255];
    assert_eq!(
        r.canvas.get(10, 10),
        white,
        "the top-left corner is on the canvas"
    );
    assert_eq!(
        r.canvas.get(63, 10),
        white,
        "so the top edge reaches the right side"
    );
    assert_eq!(
        r.canvas.get(10, 47),
        white,
        "and the left edge reaches the bottom"
    );
    assert_eq!(
        r.canvas.get(30, 30),
        [0, 0, 0, 0],
        "an outline leaves its middle alone"
    );
}

#[test]
fn a_filled_infinite_rectangle_fills_only_the_canvas() {
    let mut r = FrameRenderer::new(64, 48);
    r.ops(&[Op::Rectangle {
        x1: f64::NEG_INFINITY,
        y1: f64::NEG_INFINITY,
        x2: f64::INFINITY,
        y2: f64::INFINITY,
        filled: true,
        colour: 0x0000_FF00,
        alpha: 1.0,
    }]);
    let green = [0, 255, 0, 255];
    assert_eq!(r.canvas.get(0, 0), green);
    assert_eq!(r.canvas.get(63, 47), green);
}

#[test]
fn an_infinite_line_draws_nothing() {
    let mut r = FrameRenderer::new(64, 48);
    r.ops(&[Op::Line {
        x1: 0.0,
        y1: 0.0,
        x2: f64::INFINITY,
        y2: 10.0,
        colour: 0x00FF_FFFF,
        alpha: 1.0,
    }]);
    assert!(
        r.canvas.pixels.chunks_exact(4).all(|px| px == [0, 0, 0, 0]),
        "a segment with no finite end is clipped away"
    );
}

/// An outline rectangle keeps its edges at the authored coordinates. Clipping
/// must shorten the edges, not move a partly off-canvas edge onto the border.
#[test]
fn a_partly_off_canvas_outline_does_not_gain_border_edges() {
    let mut r = FrameRenderer::new(16, 16);
    r.ops(&[gmrt::draw::Op::Rectangle {
        x1: -5.0,
        y1: -5.0,
        x2: 10.0,
        y2: 10.0,
        filled: false,
        colour: 0x00FF_FFFF,
        alpha: 1.0,
    }]);
    let c = &r.canvas;
    // The top/left edges are off-canvas; only the bottom edge (y=10, spanning
    // x=0..10) and the right edge (x=10, spanning y=0..10) are drawn.
    assert_eq!(c.get(0, 0)[3], 0, "no phantom top-left corner");
    assert_eq!(c.get(0, 5)[3], 0, "no phantom left edge");
    assert_eq!(c.get(5, 0)[3], 0, "no phantom top edge");
    assert_ne!(c.get(0, 10)[3], 0, "the true bottom edge reaches x=0");
    assert_ne!(c.get(10, 5)[3], 0, "the true right edge reaches y=5");
}
