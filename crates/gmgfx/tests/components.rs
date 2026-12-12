//! Platform-agnostic component tests for the CPU rasterizer's pure pieces:
//! the canvas pixel store, view projection and rectangle clipping. No GPU,
//! window or game binary involved.
//!
//! Each test names the regression it kills in a `Kills:` comment.

use gmgfx::canvas::Canvas;
use gmgfx::clip;
use gmgfx::view::View;

/// Kills: `Canvas::new` leaving uninitialised or wrongly-sized storage. A new
/// canvas is zero-filled (transparent black) at exactly `w*h*4` bytes.
#[test]
fn a_new_canvas_is_zero_filled() {
    let canvas = Canvas::new(4, 3);
    assert_eq!(canvas.pixels.len(), 4 * 3 * 4);
    assert!(canvas.pixels.iter().all(|&b| b == 0));
    assert_eq!(canvas.get(0, 0), [0, 0, 0, 0]);
}

/// Kills: `set`/`get` disagreeing about the byte order or stride. Pixels are
/// RGBA quads in row-major order.
#[test]
fn canvas_set_get_round_trips_rgba() {
    let mut canvas = Canvas::new(3, 2);
    canvas.set(2, 1, [10, 20, 30, 40]);
    assert_eq!(canvas.get(2, 1), [10, 20, 30, 40]);
    assert_eq!(canvas.get(1, 1), [0, 0, 0, 0], "neighbours untouched");
    assert_eq!(canvas.get(2, 0), [0, 0, 0, 0]);
}

/// Kills: out-of-bounds access panicking or wrapping into the next row. Reads
/// outside are transparent; writes outside are dropped.
#[test]
fn canvas_out_of_bounds_is_inert() {
    let mut canvas = Canvas::new(2, 2);
    assert_eq!(canvas.get(-1, 0), [0, 0, 0, 0]);
    assert_eq!(canvas.get(2, 0), [0, 0, 0, 0]);
    assert_eq!(canvas.get(0, 99), [0, 0, 0, 0]);
    canvas.set(-5, -5, [9, 9, 9, 9]);
    canvas.set(100, 100, [9, 9, 9, 9]);
    assert!(canvas.pixels.iter().all(|&b| b == 0), "no write landed");
    assert!(canvas.in_bounds(0, 0) && canvas.in_bounds(1, 1));
    assert!(!canvas.in_bounds(2, 0) && !canvas.in_bounds(0, -1));
}

/// Kills: the view rectangle becoming inclusive at the far edge. Room points
/// on the right/bottom edge (`x == view.x + width`) are off-screen.
#[test]
fn view_edges_are_half_open() {
    let v = View {
        x: 100,
        y: 50,
        width: 800,
        height: 600,
    };
    assert!(v.contains(100.0, 50.0), "top-left corner is inside");
    assert!(v.contains(899.0, 649.0), "last pixel is inside");
    assert!(!v.contains(900.0, 50.0), "right edge is outside");
    assert!(!v.contains(100.0, 650.0), "bottom edge is outside");
    assert!(!v.contains(99.0, 50.0), "left of the view is outside");
    assert_eq!(v.project(150.0, 75.0), Some((50.0, 25.0)));
}

/// Kills: `clamp` letting a view smaller than the room slide outside it, or
/// moving an oversized view. The view stays within `[0, room - size]`.
#[test]
fn view_clamp_keeps_the_view_inside_the_room() {
    let mut v = View {
        x: -20,
        y: 9999,
        width: 800,
        height: 600,
    };
    v.clamp(1300, 550);
    assert_eq!(v.x, 0, "clamped to the left edge");
    assert_eq!(v.y, 0, "view taller than the room clamps to 0");
    let mut v = View {
        x: 9999,
        y: 9999,
        width: 800,
        height: 600,
    };
    v.clamp(3000, 2000);
    assert_eq!((v.x, v.y), (2200, 1400), "clamped to room minus view");
}

/// Kills: `visible` returning a rect for empty or off-canvas geometry. The
/// game's own arithmetic produces infinite rectangles; they must clip away.
#[test]
fn clip_visible_rejects_empty_and_off_canvas() {
    assert_eq!(clip::visible(100, 100, 0, 0, 0, 10), None, "zero width");
    assert_eq!(clip::visible(100, 100, 0, 0, 10, 0), None, "zero height");
    assert_eq!(
        clip::visible(100, 100, 200, 0, 10, 10),
        None,
        "right of canvas"
    );
    assert_eq!(
        clip::visible(100, 100, -20, -20, 10, 10),
        None,
        "above-left"
    );
    assert_eq!(
        clip::visible(100, 100, i64::MAX - 4, 0, 10, 10),
        None,
        "saturating coordinate clips away instead of overflowing"
    );
}

/// Kills: `visible` miscomputing the intersection. Partially-overlapping
/// rects return exactly the on-canvas part, far edges exclusive.
#[test]
fn clip_visible_intersects_partially_overlapping_rects() {
    assert_eq!(
        clip::visible(100, 100, -5, 90, 20, 20),
        Some((0, 15, 90, 100))
    );
    assert_eq!(
        clip::visible(100, 100, 95, 95, 20, 20),
        Some((95, 100, 95, 100))
    );
    assert_eq!(
        clip::visible(100, 100, 10, 10, 20, 20),
        Some((10, 30, 10, 30)),
        "fully inside passes through"
    );
}

/// Kills: `clip_rect` treating an infinite edge as no geometry. The runner's
/// hardware clips infinities to the canvas edge; only NaN empties the rect.
#[test]
fn clip_rect_keeps_infinite_edges_but_not_nan() {
    assert_eq!(
        clip::clip_rect(100, 100, f64::NEG_INFINITY, 10.0, 50.0, 60.0),
        Some((0, 50, 10, 60)),
        "infinite left edge clamps to the canvas"
    );
    assert_eq!(
        clip::clip_rect(100, 100, f64::NAN, 10.0, 50.0, 60.0),
        None,
        "NaN means no geometry"
    );
    // Reversed corners are normalised (the game's rects are not always ordered).
    assert_eq!(
        clip::clip_rect(100, 100, 50.0, 60.0, 10.0, 10.0),
        Some((10, 50, 10, 60))
    );
}
