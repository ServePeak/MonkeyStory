//! The viewport: a camera rectangle over the room, and where it lands on screen.
//!
//! GameMaker's view is `[visible, xview, yview, wview, hview, xport, yport,
//! wport, hport, object]`. The game's rooms declare real scrolling cameras, so
//! this is the projection rectangle the renderer uses; `gmrt::view` holds the
//! runtime's follow state and `FUN_004beca4` is the follow rule.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct View {
    pub x: i64,
    pub y: i64,
    pub width: u32,
    pub height: u32,
}

impl View {
    /// The whole room, which is what a room with no camera sees.
    pub fn whole(width: u32, height: u32) -> Self {
        View {
            x: 0,
            y: 0,
            width,
            height,
        }
    }

    /// Screen position of a room-space point, or None when it is off-view.
    pub fn project(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        let sx = x - self.x as f64;
        let sy = y - self.y as f64;
        if sx < 0.0 || sy < 0.0 || sx >= self.width as f64 || sy >= self.height as f64 {
            None
        } else {
            Some((sx, sy))
        }
    }

    /// Whether room point `(x, y)` is inside this view's rectangle.
    pub fn contains(&self, x: f64, y: f64) -> bool {
        self.project(x, y).is_some()
    }

    /// Keep the view inside a room of this size.
    pub fn clamp(&mut self, room_w: u32, room_h: u32) {
        let max_x = (room_w.saturating_sub(self.width)) as i64;
        let max_y = (room_h.saturating_sub(self.height)) as i64;
        self.x = self.x.clamp(0, max_x.max(0));
        self.y = self.y.clamp(0, max_y.max(0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_whole_room_view_projects_positions_directly() {
        let v = View::whole(1300, 550);
        assert_eq!(v.project(0.0, 0.0), Some((0.0, 0.0)));
        assert_eq!(v.project(1299.0, 549.0), Some((1299.0, 549.0)));
        assert_eq!(v.project(1300.0, 0.0), None);
        assert_eq!(v.project(-1.0, 0.0), None);
    }

    #[test]
    fn a_scrolled_view_shifts_and_clips() {
        let v = View {
            x: 100,
            y: 50,
            width: 640,
            height: 480,
        };
        assert_eq!(v.project(100.0, 50.0), Some((0.0, 0.0)));
        assert_eq!(v.project(110.0, 60.0), Some((10.0, 10.0)));
        assert_eq!(v.project(99.0, 50.0), None, "left of the view");
        assert_eq!(v.project(740.0, 50.0), None, "past its right edge");
    }

    #[test]
    fn clamping_keeps_the_view_inside_the_room() {
        let mut v = View {
            x: 5000,
            y: 5000,
            width: 640,
            height: 480,
        };
        v.clamp(1300, 550);
        assert_eq!((v.x, v.y), (660, 70));
        let mut v = View {
            x: -50,
            y: -50,
            width: 640,
            height: 480,
        };
        v.clamp(1300, 550);
        assert_eq!((v.x, v.y), (0, 0));
        let mut v = View {
            x: 0,
            y: 0,
            width: 2000,
            height: 2000,
        };
        v.clamp(1300, 550);
        assert_eq!(
            (v.x, v.y),
            (0, 0),
            "a view larger than the room pins to the origin"
        );
    }
}
