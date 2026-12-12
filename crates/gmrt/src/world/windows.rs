//! In-game windows: camera-carry of open windows, mouse hit-testing, top-window close.

use super::*;

impl World {
    /// Carry every open window with the camera after a follow. Window
    /// coordinates are room coordinates with `view_xview`/`view_yview` added;
    /// adding the same delta the camera moved keeps their screen position. The
    /// skill table and inventory do not have a Step that re-adds the view, so
    /// without this common pass they slid away as soon as the player walked.
    pub fn carry_windows_across_camera(&mut self, old: (f64, f64), new: (f64, f64)) {
        let (dx, dy) = (new.0 - old.0, new.1 - old.1);
        if dx == 0.0 && dy == 0.0 {
            return;
        }
        self.invalidate_box_cache();
        for inst in self
            .instances
            .iter_mut()
            .filter(|i| i.alive && i.ui_group != 0)
        {
            inst.x += dx;
            inst.y += dy;
            inst.xprevious += dx;
            inst.yprevious += dy;
            inst.xstart += dx;
            inst.ystart += dy;
        }
    }

    /// The root of every open UI window: its group's lowest instance id (the
    /// window object is created before its components). Used to carry the whole
    /// window along when the root moves in End Step.
    pub fn window_roots(&self) -> Vec<(u32, i32, f64, f64)> {
        let mut roots = Vec::new();
        self.window_roots_into(&mut roots);
        roots
    }

    /// `window_roots` into a caller-owned buffer: called twice per frame, and
    /// a frame's handful of windows does not need a fresh tree and vector.
    pub fn window_roots_into(&self, out: &mut Vec<(u32, i32, f64, f64)>) {
        out.clear();
        for i in self.instances.iter().filter(|i| i.alive && i.ui_group != 0) {
            match out.iter_mut().find(|r| r.0 == i.ui_group) {
                Some(r) => {
                    if i.id < r.1 {
                        r.1 = i.id;
                        r.2 = i.x;
                        r.3 = i.y;
                    }
                }
                None => out.push((i.ui_group, i.id, i.x, i.y)),
            }
        }
        // The tree walked groups ascending; the dispatch order must not change.
        out.sort_by_key(|r| r.0);
    }

    /// Carry a window's components with its root when the root moves during
    /// End Step. `Stats` (object 53) positions itself from `statsbarthi` in
    /// 3/2, after every child's 3/0 has already copied the previous root
    /// position. Without this pass the stat drawer and buttons are drawn at
    /// the mouse-spawn position for one frame and snap to the window on the
    /// next — the reported "stat numbers flash in from another spot". The
    /// instance already at the new root (the drag handle that moved it) is not
    /// shifted again; its own Step puts it back at the root next frame anyway.
    pub fn settle_window_children(&mut self, before: &[(u32, i32, f64, f64)]) {
        let mut current = self.window_current_scratch.borrow_mut();
        current.clear();
        self.window_roots_into(&mut current);
        let mut shifts = std::mem::take(&mut *self.window_shifts_scratch.borrow_mut());
        shifts.clear();
        for &(group, root, old_x, old_y) in before {
            let Some(&(_, id, new_x, new_y)) = current.iter().find(|r| r.0 == group) else {
                continue;
            };
            if id != root {
                continue;
            }
            let (dx, dy) = (new_x - old_x, new_y - old_y);
            if dx != 0.0 || dy != 0.0 {
                shifts.push((group, root, new_x, new_y, dx, dy));
            }
        }
        drop(current);
        if shifts.is_empty() {
            *self.window_shifts_scratch.borrow_mut() = shifts;
            return;
        }
        self.invalidate_box_cache();
        for inst in self
            .instances
            .iter_mut()
            .filter(|i| i.alive && i.ui_group != 0)
        {
            for &(group, root, new_x, new_y, dx, dy) in &shifts {
                if inst.ui_group != group || inst.id == root {
                    continue;
                }
                // The driver that the root follows is already at the new root.
                if inst.x == new_x && inst.y == new_y {
                    continue;
                }
                inst.x += dx;
                inst.y += dy;
            }
        }
        *self.window_shifts_scratch.borrow_mut() = shifts;
    }

    /// Close the newest open in-game window by running its own close button's
    /// Mouse Left Released event. Returns whether a window was open.
    ///
    /// The runner has no Escape-to-close rule: Escape is the runner's quit
    /// key, and the only Escape binding in the game data is `Menubutton`, which
    /// toggles the menu. The host must not let Escape end the process, so the
    /// frame loop maps it to this method instead: the topmost UI plane (the
    /// `ui_group` the windows already use for draw order) is closed through its
    /// `...close...` button, not by destroying instances behind the game's
    /// back. `closestats`, `Close Skill table`, `Inventorycloser`,
    /// `Shopcloser`, `Closepetskill`, `Closekeyconfig`, `Creditsclose` and
    /// `Equipclose` all carry that event.
    pub fn close_top_window(&mut self) -> Result<bool, Error> {
        let ids: Vec<i32> = self.live().map(|i| i.id).collect();
        let top_group = ids
            .iter()
            .filter_map(|id| self.get_ref(*id))
            .filter(|i| i.ui_group != 0)
            .map(|i| i.ui_group)
            .max();
        // The menu is a window too, even though its objects keep ui_group 0
        // (they are not created through the window-root path). Compare its
        // creation id with the newest window's root id to decide which one was
        // opened last: Escape closes that one only.
        let menu = ids.iter().copied().find(|id| {
            self.get_ref(*id)
                .and_then(|i| self.objects.get(i.object))
                .map(|o| o.name == "Menuchoices")
                .unwrap_or(false)
        });
        let close_menu = match (menu, top_group) {
            (Some(menu), Some(group)) => {
                let root = ids
                    .iter()
                    .copied()
                    .filter(|id| {
                        self.get_ref(*id)
                            .map(|i| i.ui_group == group)
                            .unwrap_or(false)
                    })
                    .min()
                    .unwrap_or(menu);
                menu > root
            }
            (Some(_), None) => true,
            (None, _) => false,
        };
        if close_menu {
            if let Some(button) = ids.iter().copied().find(|id| {
                self.get_ref(*id)
                    .and_then(|i| self.objects.get(i.object))
                    .map(|o| o.name == "Menubutton")
                    .unwrap_or(false)
            }) {
                // Run the game's own toggle: it destroys Menuchoices and sets
                // the button's state back to 0, exactly as a second Escape
                // would. The caller consumes the key so the same press cannot
                // also close the window underneath.
                self.dispatch_event(button, 9, 27)?;
                return Ok(true);
            }
        }
        let Some(group) = top_group else {
            return Ok(false);
        };
        let closer = ids.iter().copied().find(|id| {
            let Some(inst) = self.get_ref(*id).filter(|i| i.ui_group == group) else {
                return false;
            };
            let Some(def) = self.objects.get(inst.object) else {
                return false;
            };
            def.name.to_ascii_lowercase().contains("close")
                && self.has_actions_cached(inst.object, 6, 4)
        });
        let Some(id) = closer else {
            return Ok(false);
        };
        // Mouse Left Released is event (6, 4). Dispatching it directly is the
        // same handler a click on the close button would run; the button's own
        // actions restore the window's state and kill its contents.
        self.dispatch_event(id, 6, 4)?;
        Ok(true)
    }

    /// Instances whose bounding box contains `(x, y)`, topmost first (the draw
    /// order reversed). Mouse events are delivered to these; GM's own hit test.
    pub fn instances_at(&self, x: f64, y: f64) -> Vec<i32> {
        // `visible` is a drawing flag, not a hit-test flag: the Stats window's
        // drag handle (object 873, `statsbarthi`) is deliberately invisible and
        // receives the mouse events that move the window. Filtering it out
        // left the window locked at its initial view position.
        let boxes = self.boxes();
        let mut hits: Vec<i32> = Vec::new();
        for (id, b) in boxes.iter() {
            if x < b.left || x > b.right || y < b.top || y > b.bottom {
                continue;
            }
            if let Some(inst) = self.get_ref(*id) {
                if self.point_in_instance_box(inst, x, y, b) {
                    hits.push(*id);
                }
            }
        }
        // Topmost first: depth descending, then id ascending. Hits are few,
        // so resolving depth per comparison is cheaper than a second
        // `(depth, id)` vector plus its collecting `map` (two allocations
        // per hit test, every frame).
        hits.sort_by(|a, b| {
            let da = self.get_ref(*a).map(|i| i.depth).unwrap_or(0.0);
            let db = self.get_ref(*b).map(|i| i.depth).unwrap_or(0.0);
            // Same tie-break as before: equal depth, higher id first (the
            // draw order reversed draws the later-created instance last,
            // so the hit test delivers to it first).
            db.partial_cmp(&da)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(b.cmp(a))
        });
        hits
    }
}
