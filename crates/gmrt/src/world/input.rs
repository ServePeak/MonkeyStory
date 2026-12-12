//! Input state: edge derivation from held tables, keyboard/mouse queries, the runner RNG.

use super::*;

impl World {
    /// The runner empties its keyboard and mouse tables when a room is entered
    /// (`FUN_0053dcf8` calls `FUN_00513eb8`: the last key, the 256-entry
    /// held/pressed/released key tables, `keyboard_string`, and the 3-button
    /// mouse tables). Called by every room entry: `mkboot::start_with` for a
    /// warp and `apply_pending_load` for the reload path.
    pub fn reset_input(&mut self) {
        self.input = crate::frame::Input::empty();
        self.released.clear();
        self.keyboard_string.clear();
        self.keyboard_key = 0;
        self.keyboard_lastchar.clear();
        self.keyboard_lastkey = 0;
        self.stale_keys.clear();
        self.stale_mouse.clear();
    }

    /// The runner clears the same key and mouse tables when a modal message or
    /// question closes: every `FUN_004e32ec` caller (`table_0056392c`,
    /// `table_00563a10`, `table_00564040`, `table_0054c918`) calls
    /// `FUN_00513eb8`, the clear a room entry performs. Keys the player is
    /// still holding are therefore not held on the next frame, and a still-down
    /// key is not a fresh press until released and pressed again.
    pub fn dialog_closed(&mut self) {
        let held = std::mem::replace(&mut self.input, crate::frame::Input::empty());
        self.reset_input();
        self.stale_keys = held.keys.into_iter().collect();
        self.stale_mouse = held.mouse.into_iter().collect();
    }

    /// Remember the keys and buttons the outgoing room reported as down when
    /// the new room was entered. The runner's reset (`FUN_00513eb8`) empties
    /// the event-driven tables, so these are not held in the new room until
    /// they come up and are pressed again. Call right after entering
    /// (`start_with`/`apply_pending_load` have already cleared the tables).
    pub fn stale_held_input(&mut self, outgoing: &crate::frame::Input) {
        self.stale_keys = outgoing.keys.iter().copied().collect();
        self.stale_mouse = outgoing.mouse.iter().copied().collect();
    }

    /// Load this frame's input. `pressed` is computed against the previous
    /// frame's held keys, which is how keyboard_check_pressed differs from
    /// keyboard_check.
    pub fn set_input(&mut self, mut new: crate::frame::Input) {
        // A room entry clears the runner's key and mouse tables, and its key
        // state is event-driven (`WM_KEYDOWN`/`WM_KEYUP`); keys the outgoing
        // room still reported down are not held again until a new key-down.
        // `stale_held_input` recorded them, so filtering here prevents
        // `set_input` from deriving a press edge out of the empty table
        // (which fired the return portal). A release drops the suppression.
        self.stale_keys.retain(|key| new.keys.contains(key));
        self.stale_mouse.retain(|button| new.mouse.contains(button));
        new.keys.retain(|key| !self.stale_keys.contains(key));
        new.mouse
            .retain(|button| !self.stale_mouse.contains(button));
        // Sorted, deduplicated held tables. The old code built four
        // `BTreeSet`s to take differences, allocating a tree node per key;
        // a two-pointer merge over sorted slices is the same set algebra
        // without the trees, and the output vectors keep their capacity.
        let mut scratch = std::mem::take(&mut self.input_scratch);
        let mut previous = std::mem::take(&mut scratch[0]);
        previous.clear();
        previous.extend_from_slice(&self.input.keys);
        previous.sort_unstable();
        previous.dedup();
        let mut now = std::mem::take(&mut scratch[1]);
        now.clear();
        now.extend_from_slice(&new.keys);
        now.sort_unstable();
        now.dedup();
        // A window loop reports the edges it saw, so the caller's lists are
        // honoured; a caller that only reports held keys gets the edges derived
        // from the change since the previous frame.
        let mut released = std::mem::take(&mut self.released);
        released.clear();
        merge_difference(&previous, &now, &mut released);
        merge_edges(&mut released, &mut new.released);
        self.released = released.clone();
        let mut pressed = std::mem::take(&mut self.input.pressed);
        pressed.clear();
        merge_difference(&now, &previous, &mut pressed);
        merge_edges(&mut pressed, &mut new.pressed);
        let mut previous_mouse = std::mem::take(&mut scratch[2]);
        previous_mouse.clear();
        previous_mouse.extend_from_slice(&self.input.mouse);
        previous_mouse.sort_unstable();
        previous_mouse.dedup();
        let mut now_mouse = std::mem::take(&mut scratch[3]);
        now_mouse.clear();
        now_mouse.extend_from_slice(&new.mouse);
        now_mouse.sort_unstable();
        now_mouse.dedup();
        // The window reports mouse edges too, and a scripted trace may report
        // an edge without the held list; keep both sources, deduplicated.
        let mut mouse_pressed = std::mem::take(&mut self.input.mouse_pressed);
        mouse_pressed.clear();
        merge_difference(&now_mouse, &previous_mouse, &mut mouse_pressed);
        merge_edges(&mut mouse_pressed, &mut new.mouse_pressed);
        let mut mouse_released = std::mem::take(&mut self.input.mouse_released);
        mouse_released.clear();
        merge_difference(&previous_mouse, &now_mouse, &mut mouse_released);
        merge_edges(&mut mouse_released, &mut new.mouse_released);
        // This runs *before* `self.input` is replaced, so reading the old
        // vector made `mouse_lastbutton` one frame behind the click. The
        // runner's mouse table is ordered by button.
        self.mouse_lastbutton = now_mouse.first().copied().or(self.mouse_lastbutton);
        // Typed characters go through the key table: backspace deletes, and
        // every other key appends when it is a printable character.
        for ch in &new.chars {
            match ch {
                8 => {
                    self.keyboard_string.pop();
                }
                13 => {}
                c if (*c as u8 as char).is_ascii_graphic() || *c == b' ' as u32 => {
                    let c = *c as u8 as char;
                    self.keyboard_string.push(c);
                    self.keyboard_lastchar = c.to_string();
                }
                _ => {}
            }
            self.keyboard_lastkey = *ch;
        }
        // The runner edits `keyboard_string` from WM_CHAR, but a window
        // delivers Backspace as the VK_BACK key edge, not as a typed 0x08:
        // both front ends report only `pressed`/`keys` for it. Pop once on a
        // fresh press edge, and skip it when the caller already supplied the
        // character, so a shell doing both does not delete twice.
        if !new.chars.contains(&8) && new.pressed.contains(&8) {
            self.keyboard_string.pop();
        }
        for key in new.keys.iter() {
            if previous.binary_search(key).is_err() {
                self.keyboard_lastkey = *key;
            }
        }
        // `keyboard_key` follows the runner: the key-down sets it, releasing
        // that same key clears it, and other keys do not disturb it.
        if let Some(key) = pressed.last() {
            self.keyboard_key = *key;
        }
        if released.binary_search(&self.keyboard_key).is_ok() {
            self.keyboard_key = 0;
        }
        scratch[0] = previous;
        scratch[2] = previous_mouse;
        // Recycle last frame's held tables into the scratch slots `now` and
        // `now_mouse` vacated, so no input vector allocates per frame.
        scratch[1] = std::mem::take(&mut self.input.keys);
        scratch[3] = std::mem::take(&mut self.input.mouse);
        self.input_scratch = scratch;
        self.input = crate::frame::Input {
            // The runner dispatches keyboard and mouse events in key/button
            // order, not in whatever order the window reported them; a
            // scripted trace or minifb's key vector can carry either.
            keys: now,
            pressed,
            released,
            mouse: now_mouse,
            chars: new.chars,
            mouse_x: new.mouse_x,
            mouse_y: new.mouse_y,
            mouse_pressed,
            mouse_released,
            wheel_up: new.wheel_up,
            wheel_down: new.wheel_down,
        };
    }

    /// The key-state table lookup the runner performs: held, pressed, released.
    pub fn key_held(&self, code: u32) -> bool {
        self.input.keys.contains(&code)
    }

    /// True when any key in the 256-entry table is held (vk_anykey).
    pub fn any_key_held(&self) -> bool {
        !self.input.keys.is_empty()
    }

    /// True when any key in the pressed table is set (`keyboard_check_pressed`'s
    /// vk_anykey branch).
    pub fn any_key_pressed(&self) -> bool {
        !self.input.pressed.is_empty()
    }

    /// True when any key in the released table is set.
    pub fn any_key_released(&self) -> bool {
        !self.released.is_empty()
    }

    /// True when any of the three button slots is held
    /// (`mouse_check_button`'s mb_any branch). The runner scans buttons 1..3,
    /// which are the port's internal slots 0..2.
    pub fn any_mouse_held(&self) -> bool {
        self.input.mouse.iter().any(|button| *button < 3)
    }

    /// True when any of the three button slots went down this frame.
    pub fn any_mouse_pressed(&self) -> bool {
        self.input.mouse_pressed.iter().any(|button| *button < 3)
    }

    /// True when any of the three button slots went up this frame.
    pub fn any_mouse_released(&self) -> bool {
        self.input.mouse_released.iter().any(|button| *button < 3)
    }

    /// True only on the frame the key went down.
    pub fn key_pressed(&self, code: u32) -> bool {
        self.input.pressed.contains(&code)
    }

    /// True only on the frame the key came up.
    pub fn key_released(&self, code: u32) -> bool {
        self.released.contains(&code)
    }

    /// True while the mouse button is down.
    pub fn mouse_held(&self, button: u32) -> bool {
        self.input.mouse.contains(&button)
    }

    /// Advance the runner's LCG and scale to `[0, range)`, exactly as
    /// FUN_0040338c does. Deterministic from the seed, which is what a parity
    /// harness needs.

    /// Advance the runner's LCG one step (`state * 0x8088405 + 1`, wrapping).
    fn next_rng(&mut self) {
        self.rng = self.rng.wrapping_mul(0x8088405).wrapping_add(1);
    }

    pub fn random(&mut self, range: u32) -> u32 {
        self.next_rng();
        ((range as u64 * self.rng as u64) >> 32) as u32
    }

    /// `random(range)`: the runner's real-valued drawer (FUN_004033a8). It
    /// advances the same LCG, then returns `state / 2^32 * range`. Keeping
    /// this separate from the integer `FUN_0040338c` path is load-bearing:
    /// `random(1) < 0.2` must be a probability, not always 0.
    pub fn random_real(&mut self, range: f64) -> f64 {
        self.next_rng();
        ((self.rng as f64) * 2f64.powi(-32)) * range
    }
}
