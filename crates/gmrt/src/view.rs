//! The room's eight views, and the camera they define.
//!
//! The record layout and field meanings come from two places: the loader
//! `FUN_004adf44` reads them in this order, and `room_set_view` at `0x0057045c`
//! writes the same order, which is what names each field. What follows from the
//! data: a room with `views_enabled` and a visible view draws only that view's
//! rectangle, scaled into its port, and the view follows `object` keeping it
//! inside `hborder`/`vborder`. `hspeed`/`vspeed` of -1 means the view jumps to
//! the target; a positive speed moves at most that many pixels a step.
//!
//! The follow rule itself is GameMaker 8's documented behaviour; the data that
//! drives it (borders 200, speeds -1, object 0) is the game's own. It is marked
//! `[INFERENCE]` in `decompile/notes/subsystem-render.md` until a frame-diff
//! against the running original confirms it.

use crate::instance::Instance;

/// One view, the runner's `CView`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View {
    pub visible: bool,
    pub xview: i32,
    pub yview: i32,
    pub wview: i32,
    pub hview: i32,
    pub xport: i32,
    pub yport: i32,
    pub wport: i32,
    pub hport: i32,
    pub hborder: i32,
    pub vborder: i32,
    pub hspeed: i32,
    pub vspeed: i32,
    pub object: i32,
}

impl From<&gmdata::room::View> for View {
    fn from(v: &gmdata::room::View) -> Self {
        View {
            visible: v.visible,
            xview: v.xview,
            yview: v.yview,
            wview: v.wview,
            hview: v.hview,
            xport: v.xport,
            yport: v.yport,
            wport: v.wport,
            hport: v.hport,
            hborder: v.hborder,
            vborder: v.vborder,
            hspeed: v.hspeed,
            vspeed: v.vspeed,
            object: v.object,
        }
    }
}

/// The view state the runtime carries for the current room.
#[derive(Debug, Clone, Default)]
pub struct Views {
    pub enabled: bool,
    pub list: Vec<View>,
    /// Which view the draw phase is using (`view_current`).
    pub current: usize,
}

impl Views {
    pub fn from_room(room: &gmdata::room::Room) -> Self {
        Views {
            enabled: room.views_enabled,
            list: room.views.iter().map(View::from).collect(),
            current: 0,
        }
    }

    /// The rectangle the frame is drawn through, or `None` when the room shows
    /// itself whole: `(x, y, width, height, port x, port y, port w, port h)`.
    pub fn draw_rect(&self) -> Option<(i32, i32, i32, i32, i32, i32, i32, i32)> {
        let v = self.list.first()?;
        if !self.enabled || !v.visible || v.wview <= 0 || v.hview <= 0 {
            return None;
        }
        Some((v.xview, v.yview, v.wview, v.hview, v.xport, v.yport, v.wport, v.hport))
    }

    /// The window the frame is presented in: the first visible view's port, or
    /// the whole room when no view is shown.
    pub fn surface(&self, room_width: u32, room_height: u32) -> (u32, u32) {
        match self.draw_rect() {
            Some((_, _, _, _, _, _, w, h)) if w > 0 && h > 0 => (w as u32, h as u32),
            _ => (room_width, room_height),
        }
    }
}

/// Advance every visible view by one step. `room` is the room's size; `follow`
/// finds the instance a view names, and is the caller's because the object table
/// lives in the world. The frame loop calls this after the draw pass, matching
/// `FUN_004af130`, so the draw sees the previous step's camera.
pub fn update(
    views: &mut Views,
    room_width: i32,
    room_height: i32,
    follow: &dyn Fn(i32) -> Option<(f64, f64)>,
) {
    if !views.enabled {
        return;
    }
    let list = std::mem::take(&mut views.list);
    views.list = list
        .into_iter()
        .map(|v| {
            if !v.visible {
                return v;
            }
            let Some((tx, ty)) = follow(v.object) else {
                return v;
            };
            let mut next = v;
            next.xview = step_axis(
                v.xview, tx, v.wview, v.hborder, v.hspeed, room_width,
            );
            next.yview = step_axis(
                v.yview, ty, v.hview, v.vborder, v.vspeed, room_height,
            );
            next
        })
        .collect();
}

/// One axis of the follow: keep the target inside the border, clamp to the room,
/// and honour the speed (negative is instant).
fn step_axis(origin: i32, target: f64, size: i32, border: i32, speed: i32, room: i32) -> i32 {
    // Where the view wants to be: borders keep the target this far from the
    // edge; when the borders do not fit, the target is centred.
    let wanted = if border > 0 && size > 2 * border {
        let lo = origin as f64 + border as f64;
        let hi = origin as f64 + size as f64 - border as f64;
        if target < lo {
            target - border as f64
        } else if target > hi {
            target - (size - border) as f64
        } else {
            origin as f64
        }
    } else {
        target - size as f64 / 2.0
    };
    let max = (room - size).max(0) as f64;
    let clamped = wanted.clamp(0.0, max);
    if speed < 0 {
        return clamped.round() as i32;
    }
    // Positive speed: move at most that many pixels a step, never past the
    // clamped target.
    let delta = clamped - origin as f64;
    let step = delta.clamp(-(speed as f64), speed as f64);
    ((origin as f64 + step).round() as i32).clamp(0, max as i32)
}

/// The instance a view follows, if one is alive. Object -1 follows nothing.
pub fn follower<'a>(instances: impl Iterator<Item = &'a Instance>, object: i32) -> Option<(f64, f64)> {
    if object < 0 {
        return None;
    }
    instances
        .filter(|i| i.alive && i.object == object as usize)
        .map(|i| (i.x, i.y))
        .next()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> View {
        View {
            visible: true,
            xview: 0,
            yview: 0,
            wview: 640,
            hview: 550,
            xport: 0,
            yport: 0,
            wport: 640,
            hport: 550,
            hborder: 200,
            vborder: 200,
            hspeed: -1,
            vspeed: -1,
            object: 0,
        }
    }

    #[test]
    fn a_target_inside_the_border_does_not_move_the_view() {
        let v = step_axis(100, 400.0, 640, 200, -1, 1300);
        assert_eq!(v, 100, "x=400 is inside the dead zone [300, 540]");
    }

    #[test]
    fn a_target_past_the_left_border_pulls_the_view() {
        // Walking left: target at 250 when the view starts at 100 and the border
        // is 200, so the view follows to 50.
        assert_eq!(step_axis(100, 250.0, 640, 200, -1, 1300), 50);
    }

    #[test]
    fn a_target_past_the_right_border_pushes_the_view() {
        // Target at 650 with the view at 100: the right edge of the border is
        // 100 + 640 - 200 = 540, so the view moves to 650 - 440 = 210.
        assert_eq!(step_axis(100, 650.0, 640, 200, -1, 1300), 210);
    }

    #[test]
    fn the_view_stops_at_the_room_edges() {
        assert_eq!(step_axis(600, -50.0, 640, 200, -1, 1300), 0);
        assert_eq!(step_axis(600, 5000.0, 640, 200, -1, 1300), 660);
    }

    #[test]
    fn a_room_narrower_than_the_view_pins_the_view_to_zero() {
        assert_eq!(step_axis(0, 300.0, 640, 200, -1, 400), 0);
    }

    #[test]
    fn a_positive_speed_moves_at_most_that_far() {
        // Needs to go from 0 to 400, but the speed is 10.
        assert_eq!(step_axis(0, 900.0, 640, 200, 10, 1300), 10);
        // The target view is 460; from 395 the step lands on 405.
        assert_eq!(step_axis(395, 900.0, 640, 200, 10, 1300), 405);
    }

    #[test]
    fn the_draw_rect_is_the_first_visible_view() {
        let mut v = Views { enabled: true, list: vec![view()], current: 0 };
        assert_eq!(v.draw_rect(), Some((0, 0, 640, 550, 0, 0, 640, 550)));
        assert_eq!(v.surface(1300, 550), (640, 550));
        v.list[0].visible = false;
        assert_eq!(v.draw_rect(), None, "no visible view means the whole room");
        assert_eq!(v.surface(1300, 550), (1300, 550));
    }
}
