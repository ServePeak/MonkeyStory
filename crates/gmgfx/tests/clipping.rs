//! Drawing with coordinates the game computes by dividing by a variable it
//! never set: an infinity, which must be clipped rather than walked.

use gmgfx::renderer::FrameRenderer;
use gmrt::draw::Op;
use gmrt::render::Renderer;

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
    assert_eq!(r.canvas.get(10, 10), white, "the top-left corner is on the canvas");
    assert_eq!(r.canvas.get(63, 10), white, "so the top edge reaches the right side");
    assert_eq!(r.canvas.get(10, 47), white, "and the left edge reaches the bottom");
    assert_eq!(r.canvas.get(30, 30), [0, 0, 0, 0], "an outline leaves its middle alone");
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
    r.ops(&[Op::Line { x1: 0.0, y1: 0.0, x2: f64::INFINITY, y2: 10.0, colour: 0x00FF_FFFF, alpha: 1.0 }]);
    assert!(
        r.canvas.pixels.chunks_exact(4).all(|px| px == [0, 0, 0, 0]),
        "a segment with no finite end is clipped away"
    );
}
