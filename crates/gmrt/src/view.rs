//! The room's eight views, and the camera they define.
//!
//! The record layout and field meanings come from two places: the loader
//! `FUN_004adf44` reads them in this order, and `room_set_view` at `0x0057045c`
//! writes the same order, which is what names each field. The follow rule is
//! transcribed from `FUN_004beca4` (called by the view renderer `FUN_004bf830`
//! after the Draw events and before the draw list is presented):
//!
//! * a visible view follows the first live instance of `view_object`; an
//!   object index includes its children, while a value >= 100000 is an instance
//!   id;
//! * the target's x/y are rounded to integers first (`FUN_00403498`);
//! * when `2*border < size`, the border is a dead zone; otherwise the target is
//!   centred using integer halving;
//! * x/y are then clamped into the room, and a non-negative `hspeed`/`vspeed`
//!   limits the movement from the previous view position to that many pixels.
//!
//! No part of this is a GM-manual guess: the routine's own branches are above.

#[cfg(test)]
use crate::instance::Instance;

/// One view, the runner's `CView`.
#[derive(Debug, Clone, Copy, PartialEq)]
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
    /// `view_angle` (`CView+0x28`, a double). The room loader initialises it
    /// to zero; the game never reads or writes it, but the runner's variable
    /// table exposes it, so it belongs here rather than being a phantom.
    pub angle: f64,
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
            angle: 0.0,
            hborder: v.hborder,
            vborder: v.vborder,
            hspeed: v.hspeed,
            vspeed: v.vspeed,
            object: v.object,
        }
    }
}

/// The view state the runtime carries for the current room.
/// `(x, y, w, h, port x, port y, port w, port h)` of a view's draw rect.
pub type DrawRect = (i32, i32, i32, i32, i32, i32, i32, i32);

#[derive(Debug, Clone, Default)]
pub struct Views {
    pub enabled: bool,
    pub list: Vec<View>,
    /// Which view the draw phase is using (`view_current`).
    pub current: usize,
}

impl Views {
    /// The room's view list as the runner enables it (first view on).
    pub fn from_room(room: &gmdata::room::Room) -> Self {
        Views {
            enabled: room.views_enabled,
            list: room.views.iter().map(View::from).collect(),
            current: 0,
        }
    }

    /// The rectangle the frame is drawn through, or `None` when the room shows
    /// itself whole: `(x, y, width, height, port x, port y, port w, port h)`.
    pub fn draw_rect(&self) -> Option<DrawRect> {
        let v = self.list.first()?;
        if !self.enabled || !v.visible || v.wview <= 0 || v.hview <= 0 {
            return None;
        }
        Some((
            v.xview, v.yview, v.wview, v.hview, v.xport, v.yport, v.wport, v.hport,
        ))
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

/// Advance every visible view by one step. `follow` returns the rounded target
/// position for a view's `object`; keep it simple because the runner's object
/// list lookup and instance-id lookup happen in `World` before this call.
pub fn update(
    views: &mut Views,
    room_width: i32,
    room_height: i32,
    follow: &dyn Fn(i32) -> Option<(f64, f64)>,
) {
    if !views.enabled {
        return;
    }
    for v in &mut views.list {
        if !v.visible {
            continue;
        }
        let Some((tx, ty)) = follow(v.object) else {
            continue;
        };
        v.xview = step_axis(v.xview, tx, v.wview, v.hborder, v.hspeed, room_width);
        v.yview = step_axis(v.yview, ty, v.hview, v.vborder, v.vspeed, room_height);
    }
}

/// One axis of `FUN_004beca4`'s follow. The target is rounded before any border
/// arithmetic, and a positive speed limits how far the view may move from its
/// previous position.
fn step_axis(origin: i32, target: f64, size: i32, border: i32, speed: i32, room: i32) -> i32 {
    // `FUN_00403498` is the runner's x87 round, whose default mode is
    // round-to-nearest-even.
    let target = target.round_ties_even() as i32;
    let mut wanted = if border * 2 < size {
        if target - border < origin {
            target - border
        } else if origin + size < target + border {
            target + border - size
        } else {
            origin
        }
    } else {
        // The runner uses a signed integer halving, not round-to-nearest.
        target - size / 2
    };
    // The decompile clamps to the left/top before it clamps to the room; it
    // does not clamp a room smaller than the view back to zero.
    if wanted < 0 {
        wanted = 0;
    }
    if room < wanted + size {
        wanted = room - size;
    }
    if speed >= 0 {
        // The speed limiter is applied after the desired position is clamped.
        if wanted < origin && speed < origin - wanted {
            wanted = origin - speed;
        }
        if origin < wanted && speed < wanted - origin {
            wanted = origin + speed;
        }
    }
    wanted
}

/// The instance a view follows, if one is alive. Kept for callers that do not
/// have the object table; `World::view_target` is the parent/id-aware lookup.
/// Test-only since the views moved onto `World::view_target`.
#[cfg(test)]
fn follower<'a>(instances: impl Iterator<Item = &'a Instance>, object: i32) -> Option<(f64, f64)> {
    if object < 0 {
        return None;
    }
    instances
        .filter(|i| i.alive)
        .find(|i| {
            if object >= 100_000 {
                i.id == object
            } else {
                i.object == object as usize
            }
        })
        .map(|i| (i.x, i.y))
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
            angle: 0.0,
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
    fn a_room_narrower_than_the_view_takes_the_decompiled_negative_clamp() {
        // FUN_004beca4 clamps to zero first, then to `room - size`; it does not
        // clamp that second result back to zero. This is unreachable in the
        // shipped rooms, but the branch is part of the transcribed rule.
        assert_eq!(step_axis(0, 300.0, 640, 200, -1, 400), -240);
    }

    #[test]
    fn the_target_is_rounded_before_the_centre_is_computed() {
        // 700.7 rounds to 701; the centre offset is 641 / 2 = 320, so 381.
        // Rounding the final float instead would give 380.
        assert_eq!(step_axis(0, 700.7, 641, 400, -1, 1300), 381);
        // Ties go to even, like FUN_00403498's x87 mode: 700.5 -> 700, so 380.
        // Rust's ordinary round() would give 701 and 381.
        assert_eq!(step_axis(0, 700.5, 641, 400, -1, 1300), 380);
    }

    #[test]
    fn a_concrete_instance_id_is_a_follower() {
        let mut a = Instance::new(100001, 0);
        a.x = 7.0;
        a.y = 8.0;
        let mut b = Instance::new(100002, 0);
        b.x = 9.0;
        b.y = 10.0;
        let list = [a, b];
        assert_eq!(follower(list.iter(), 100002), Some((9.0, 10.0)));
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
        let mut v = Views {
            enabled: true,
            list: vec![view()],
            current: 0,
        };
        assert_eq!(v.draw_rect(), Some((0, 0, 640, 550, 0, 0, 640, 550)));
        assert_eq!(v.surface(1300, 550), (640, 550));
        v.list[0].visible = false;
        assert_eq!(v.draw_rect(), None, "no visible view means the whole room");
        assert_eq!(v.surface(1300, 550), (1300, 550));
    }
}
