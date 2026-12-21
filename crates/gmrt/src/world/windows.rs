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

    /// Inject the Settings entry into the in-game menu (0.3.1).
    ///
    /// The menu is game instances: `Menuchoices`' Create spawns
    /// `quit` and `Keyconfiggg`, its Room End destroys them. This
    /// adds a `settingsgg` sibling cloned from `Keyconfiggg`'s
    /// event tree — same Step pin (`view_xview[0]+559`), same
    /// state machine (enter/leave/pressed sprites and alarm) —
    /// differing only in:
    ///
    /// - Y offset: one entry slot (26px) above Keyconfiggg's 457.
    /// - Alarm 0 body: instead of toggling a window object, it
    ///   runs [`crate::settings::MENU_ENTRY_CODE`], which writes
    ///   the `ms_settings_open` global; shells poll it and open
    ///   the Settings panel (`world.settings_requested` mirrors
    ///   the same edge for Rust-side checks).
    ///
    /// Call once per world right after build (the interactive
    /// shells do, next to `world.messages = ...`), before Create
    /// events run. Idempotent; a no-op without the template/menu
    /// objects (test fixtures). Headless/parity runs never call
    /// it, so their pixels stay byte-identical.
    pub fn enable_settings_menu(&mut self) {
        use crate::settings as st;
        if self.objects.iter().any(|o| o.name == st::MENU_ENTRY_NAME) {
            return;
        }
        let Some(template) = self.objects.get(st::MENU_ENTRY_TEMPLATE).cloned() else {
            return;
        };
        if self.objects.get(st::MENU_PANEL_OBJECT).is_none() {
            return;
        }
        let shift = st::MENU_ENTRY_TEMPLATE_Y - st::MENU_ENTRY_Y; // 26.0
        let mut events: Vec<gmdata::object::Event> = template.events.as_slice().to_vec();
        for ev in &mut events {
            // Alarm 0 (group 2, kind 0 in the file encoding): replace
            // the toggle body with the shell signal. Keyconfiggg's
            // body kills/creates object 788 (Configobject); ours
            // kills the menu panel (639) like `quit` does, then
            // signals. The signal is a plain code action — the same
            // shape the game's own `quit` alarm uses for game_save.
            if ev.group == 2 && ev.kind == 0 {
                ev.actions.clear();
                ev.actions.push(kill_action(st::MENU_PANEL_OBJECT as u32));
                ev.actions.push(code_action(st::MENU_ENTRY_CODE));
            }
            for a in &mut ev.actions {
                for s in &mut a.str_params {
                    if let Some(rest) = s.strip_prefix("view_yview[0]+") {
                        if let Ok(n) = rest.parse::<f64>() {
                            *s = format!("view_yview[0]+{:.0}", n - shift);
                        }
                    }
                }
            }
        }
        // The cloned Draw event draws the native Key Config button frames
        // (743/745/744); repoint those sprite ids to the injected entry's own
        // relabeled art (9001/9002/9003) so Settings never shares the Key
        // Config pixels. A draw_sprite action's first parameter is a bare
        // frame id; object ids (create/kill) and coordinate expressions do
        // not parse as one of these three, so this cannot touch them.
        for ev in &mut events {
            for a in &mut ev.actions {
                let Some(first) = a.str_params.first_mut() else {
                    continue;
                };
                let Ok(id) = first.as_str().parse::<i32>() else {
                    continue;
                };
                for &(native, custom) in st::MENU_ENTRY_ART_MAP {
                    if id == native {
                        *first = custom.to_string();
                    }
                }
            }
        }
        let slot = self.objects.len();
        let mut def = ObjectDef::from_shared_events(
            st::MENU_ENTRY_NAME.to_string(),
            &gmdata::object::Object {
                name: st::MENU_ENTRY_NAME.to_string(),
                f04: template.sprite as u32,
                f08: template.solid,
                f09: template.visible,
                f0c: template.depth as i32,
                f10: template.persistent,
                f14: template.parent as u32,
                f18: template.mask as u32,
                events: Vec::new(),
            },
            std::sync::Arc::new(events),
        );
        def.sprite = st::MENU_ENTRY_ART_NORMAL;
        // Give the custom art ids the same size/origin/masks as the native
        // frames, so bbox, hit-testing and sub-image wrap match the
        // Keyconfiggg entry the player clicks.
        for &(native, custom) in st::MENU_ENTRY_ART_MAP {
            if let Some(info) = self.sprites.get(&native).cloned() {
                self.sprites.insert(custom, info);
            }
        }
        self.objects.push(def);
        self.object_by_name
            .insert(st::MENU_ENTRY_NAME.to_string(), slot);
        // Menuchoices: spawn the entry with the menu, destroy it
        // with the menu (Create (0,0) / Room End (1,0)).
        if let Some(menu) = self.objects.get_mut(st::MENU_PANEL_OBJECT) {
            for ev in menu.events.as_mut_slice() {
                if ev.group == 0 && ev.kind == 0 {
                    ev.actions.push(create_action(slot as u32));
                }
                if ev.group == 1 && ev.kind == 0 {
                    ev.actions.push(kill_action(slot as u32));
                }
            }
        }
        // The alarm index is built at world creation; register the
        // new object's alarm bucket so its Alarm 0 fires.
        if let Some(bucket) = self.alarm_objects.get_mut(0) {
            if !bucket.contains(&slot) {
                bucket.push(slot);
                bucket.sort_unstable();
            }
        }
        // Also route the Title Screen `Load` button (slot 94) to the 3-slot
        // chooser when interactive settings/slots are enabled: replace only
        // its Alarm 0 code action (`get_string('Username:', ...)`) with the
        // shell signal, keeping `action_kill_object` (target 22) and
        // `action_sprite_set` (sprite 67) intact so the button and cursor
        // reset identically.
        if let Some(loader) = self.objects.iter_mut().find(|o| o.name == "Load") {
            for ev in loader.events.as_mut_slice() {
                if ev.group == 2 && ev.kind == 0 {
                    if let Some(act) = ev.actions.iter_mut().find(|a| a.f0c == 7) {
                        *act = code_action("global.ms_load_slots_open = 1;");
                    }
                }
            }
        }
        // The resolved action lists are cached per (object, group,
        // kind); the menu's Create may already be cached from the
        // boot frames. Drop the cache so the injected create/kill
        // and the new object's alarms resolve fresh.
        self.action_lists_cache.borrow_mut().clear();
        self.has_actions_cache.borrow_mut().clear();
    }
}

/// `action_create_object` as `Menuchoices` (0,0) carries it:
/// object slot in `str_params[0]`, same flags.
fn create_action(object: u32) -> gmdata::object::Action {
    gmdata::object::Action {
        f04: 10,
        f08: 0,
        f0c: 0,
        bool16: true,
        bool20: false,
        bool24: true,
        invert: true,
        field28: 0,
        name: "action_create_object".into(),
        code: String::new(),
        field36: 0,
        int_params: vec![10, 0, 0, 0, 0, 0, 0, 0],
        field72: u32::MAX,
        relative: false,
        negate: false,
        str_params: vec![
            object.to_string(),
            "0".into(),
            "0".into(),
            "0".into(),
            "0".into(),
            "0".into(),
            "0".into(),
            "0".into(),
        ],
    }
}

/// `action_kill_object` as the menu events carry it: the object
/// slot in `field72`.
fn kill_action(object: u32) -> gmdata::object::Action {
    gmdata::object::Action {
        f04: 0,
        f08: 0,
        f0c: 0,
        bool16: false,
        bool20: false,
        bool24: true,
        invert: true,
        field28: 0,
        name: "action_kill_object".into(),
        code: String::new(),
        field36: 0,
        int_params: vec![0; 8],
        field72: object,
        relative: false,
        negate: false,
        str_params: vec!["0".into(); 8],
    }
}

/// A plain GML code action (the `quit` alarm's `game_save` shape:
/// unnamed action carrying its program in `code`).
fn code_action(source: &str) -> gmdata::object::Action {
    gmdata::object::Action {
        f04: 1,
        f08: 0,
        f0c: 7,
        bool16: false,
        bool20: false,
        bool24: true,
        invert: true,
        field28: 0,
        name: String::new(),
        code: source.to_string(),
        field36: 0,
        int_params: vec![1, 0, 0, 0, 0, 0, 0, 0],
        field72: u32::MAX,
        relative: false,
        negate: false,
        str_params: vec![
            source.to_string(),
            "0".into(),
            "0".into(),
            "0".into(),
            "0".into(),
            "0".into(),
            "0".into(),
            "0".into(),
        ],
    }
}
