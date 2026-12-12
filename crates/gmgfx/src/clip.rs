//! Clipping, because GameMaker's own arithmetic produces coordinates a CPU
//! renderer cannot walk.
//!
//! The game draws its minimap with `room_width / map_size` and never sets
//! `map_size`, so that expression is a division by zero: GameMaker's doubles
//! answer an infinity and Direct3D clips the rectangle away. A loop that walked
//! from zero to that infinity would never finish, so every drawing entry point
//! clips first — and a huge but finite rectangle is clipped the same way, which
//! is what keeps a frame's cost bounded by the canvas rather than by the
//! coordinates.

/// The part of a destination rectangle of `w` by `h` pixels at `(x0, y0)` that
/// lands on the canvas, as `(dx0, dx1, dy0, dy1)` in destination pixels with
/// `dx1` and `dy1` exclusive. `None` when nothing lands, or when the geometry is
/// not finite.
pub fn visible(
    canvas_width: u32,
    canvas_height: u32,
    x0: i64,
    y0: i64,
    w: i64,
    h: i64,
) -> Option<(i64, i64, i64, i64)> {
    if w <= 0 || h <= 0 {
        return None;
    }
    let (cx0, cx1) = (0i64, canvas_width as i64);
    let (cy0, cy1) = (0i64, canvas_height as i64);
    // Intersect [x0, x0+w) with [0, width) and the same for y.
    // A coordinate that saturates to i64::MAX (a finite double rounded to the
    // integer range) must clip away, not overflow the addition.
    let dx0 = x0.max(cx0);
    let dx1 = x0.saturating_add(w).min(cx1);
    let dy0 = y0.max(cy0);
    let dy1 = y0.saturating_add(h).min(cy1);
    if dx0 >= dx1 || dy0 >= dy1 {
        return None;
    }
    Some((dx0, dx1, dy0, dy1))
}

/// A rect in destination pixels, clipped to the canvas: the inclusive ranges
/// `(x0..=x1, y0..=y1)` to draw. `None` when the rectangle is off the canvas or
/// its corners are not finite.
pub fn clip_rect(
    canvas_width: u32,
    canvas_height: u32,
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
) -> Option<(i64, i64, i64, i64)> {
    // An infinity is kept: the edges that are on the canvas still have to be
    // drawn, which is what the hardware does with the same geometry. Only a NaN
    // means "no geometry at all".
    if left.is_nan() || top.is_nan() || right.is_nan() || bottom.is_nan() {
        return None;
    }
    let (lx, rx) = (
        left.min(right).round() as i64,
        left.max(right).round() as i64,
    );
    let (ty, by) = (
        top.min(bottom).round() as i64,
        top.max(bottom).round() as i64,
    );
    let lx = lx.max(0);
    let rx = rx.min(canvas_width as i64 - 1);
    let ty = ty.max(0);
    let by = by.min(canvas_height as i64 - 1);
    if lx > rx || ty > by {
        return None;
    }
    Some((lx, rx, ty, by))
}

/// Clip a line segment to the canvas, by Liang-Barsky, and return the two ends
/// in canvas coordinates. `None` when the segment misses the canvas or a
/// coordinate is not finite.
pub fn clip_line(
    canvas_width: u32,
    canvas_height: u32,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
) -> Option<((i64, i64), (i64, i64))> {
    if !(x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite()) {
        return None;
    }
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    let dx = x1 - x0;
    let dy = y1 - y0;
    let (w, h) = (canvas_width as f64, canvas_height as f64);
    for (p, q) in [
        (-dx, x0 - 0.0),
        (dx, w - 1.0 - x0),
        (-dy, y0 - 0.0),
        (dy, h - 1.0 - y0),
    ] {
        if p == 0.0 {
            if q < 0.0 {
                return None;
            }
            continue;
        }
        let r = q / p;
        if p < 0.0 {
            if r > t1 {
                return None;
            }
            if r > t0 {
                t0 = r;
            }
        } else {
            if r < t0 {
                return None;
            }
            if r < t1 {
                t1 = r;
            }
        }
    }
    let at = |t: f64| ((x0 + t * dx).round() as i64, (y0 + t * dy).round() as i64);
    Some((at(t0), at(t1)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_huge_rectangle_clips_to_the_canvas() {
        // The minimap's `room_width / map_size`, with `map_size` unset: its edges
        // are infinite but the visible corners are still on the canvas.
        assert_eq!(
            clip_rect(640, 480, 10.0, 20.0, f64::INFINITY, f64::INFINITY),
            Some((10, 639, 20, 479))
        );
        assert_eq!(
            clip_rect(640, 480, 0.0, 0.0, f64::NAN, 5.0),
            None,
            "a NaN corner draws nothing"
        );
        assert_eq!(
            clip_rect(640, 480, -100.0, -100.0, -10.0, -10.0),
            None,
            "entirely off canvas"
        );
    }

    #[test]
    fn a_line_is_clipped_to_the_canvas() {
        // The diagonal enters through the top edge and leaves through the bottom
        // one, so both ends sit on those edges.
        let ((sx, sy), (ex, ey)) =
            clip_line(640, 480, -100.0, -100.0, 740.0, 580.0).expect("crosses");
        assert_eq!(
            (sy, ey),
            (0, 479),
            "enters at the top row and leaves at the bottom row"
        );
        assert!(
            sx > 0 && ex < 639,
            "and stays inside horizontally: {sx}..{ex}"
        );
        assert_eq!(
            clip_line(640, 480, 0.0, 0.0, f64::INFINITY, 0.0),
            None,
            "not finite"
        );
        assert_eq!(
            clip_line(640, 480, 700.0, 0.0, 800.0, 10.0),
            None,
            "off to the right"
        );
    }

    #[test]
    fn a_scaled_sprite_keeps_only_the_part_on_screen() {
        // A sprite 32 wide scaled by 1e6: only the first few columns are visible.
        let (dx0, dx1, dy0, dy1) =
            visible(640, 480, -10, -10, 32_000_000, 32_000_000).expect("some of it shows");
        assert_eq!((dx0, dy0), (0, 0));
        assert!(
            dx1 <= 640 && dy1 <= 480,
            "bounded by the canvas: {dx1}x{dy1}"
        );
    }
}
