//! Room navigation and world-level variables: order queries, resource and global names.

use super::*;

impl World {
    /// Where a room sits in the room order, if it is in it.
    pub fn room_position(&self, room: i32) -> Option<usize> {
        self.room_order.iter().position(|r| *r == room)
    }

    /// `room_first`: the first room in the order.
    pub fn room_first(&self) -> Option<i32> {
        self.room_order.first().copied()
    }

    /// `room_last`: the last room in the order.
    pub fn room_last(&self) -> Option<i32> {
        self.room_order.last().copied()
    }

    /// The room `room_goto_next` goes to, or `None` at the end of the order.
    pub fn room_next(&self, room: i32) -> Option<i32> {
        let at = self.room_position(room)?;
        self.room_order.get(at + 1).copied()
    }

    /// The room `room_goto_previous` goes to, or `None` at the start.
    pub fn room_previous(&self, room: i32) -> Option<i32> {
        let at = self.room_position(room)?;
        at.checked_sub(1)
            .and_then(|i| self.room_order.get(i).copied())
    }

    /// A parameter written as a resource reference: the name of an object and
    /// one of its variables, like `mp recov.x`. The game has objects whose names
    /// contain a space (`mp recov`, `mprecovinc`), so this text is *not* an
    /// expression GameMaker could compile either; the runner takes it as a
    /// reference to the first instance of that object rather than as code.
    pub fn resource_reference(&mut self, text: &str) -> Option<Value> {
        let (object, field) = text.rsplit_once('.')?;
        let (object, field) = (object.trim(), field.trim());
        if object.is_empty() || field.is_empty() || object.contains(|c: char| c.is_ascii_digit()) {
            return None;
        }
        // The name index mkboot builds at boot answers in one hash probe;
        // a linear scan over all 957 object names per call made every
        // qualified action parameter (`Monkey.x`, `Monkeydirection.direction`)
        // pay O(objects) — NUB"""""s Step alone made several per instance.
        // The scan stays as the fallback for worlds built without the index
        // (tests), where the result is identical.
        if self.object_by_name.get(object).is_none()
            && !self.objects.iter().any(|d| d.name == object)
        {
            return None;
        }
        // An object with no live instance reads 0, which is what GameMaker does
        // with `obj.var` when there is nothing of that object in the room.
        self.object_get(object, field, None).ok()
    }

    /// The three variables the runner keeps in globals rather than in the
    /// instance table: `score`, `lives` and `health`. They matter because the
    /// game writes them from *other* instances — a monster's damage runs
    /// `action_set_health("-Monkey.damagetaken", relative)` — so they belong to
    /// the world, not to whoever happened to be the caller.
    pub fn world_variable(&self, name: &str) -> Option<Value> {
        Some(Value::Real(match name {
            "score" => self.score,
            "lives" => self.lives,
            "health" => self.health,
            // `room` is GameMaker's current-room global; assigning it is a
            // warp (`set_world_variable`), and reading it must return the same
            // room index rather than an unset user variable.
            "room" => self.current_room.unwrap_or(0) as f64,
            _ => return None,
        }))
    }

    /// Write one of those, answering whether the name was one of them. A bare
    /// write to `room` is the other global the game makes: GM8's manual, on
    /// `room` — *"You can change the room by assigning a value to it"* — so the
    /// assignment sets the pending room change, exactly as `room_goto` does.
    pub fn set_world_variable(&mut self, name: &str, value: &Value) -> Result<bool, Error> {
        let Value::Real(n) = value else {
            return Ok(false);
        };
        match name {
            "score" => self.score = *n,
            "lives" => {
                // FUN_00520a3c rounds the assigned count through the runner's
                // x87 round and, only when a positive count crosses to under
                // one, dispatches No More Lives (7,6) to every live instance.
                let old = self.lives;
                self.lives = n.round_ties_even();
                if old > 0.0 && self.lives < 1.0 {
                    let ids: Vec<i32> = self.live().map(|i| i.id).collect();
                    for id in ids {
                        crate::events::dispatch(self, id, 7, 6)?;
                    }
                }
            }
            "health" => {
                // orphan_00520ad0: no rounding (health is a double), and No
                // More Health (7,9) only on the positive-to-`<= 0` crossing.
                let old = self.health;
                self.health = *n;
                if old > 0.0 && self.health <= 0.0 {
                    let ids: Vec<i32> = self.live().map(|i| i.id).collect();
                    for id in ids {
                        crate::events::dispatch(self, id, 7, 9)?;
                    }
                }
            }
            "room" => self.room_change = Some(*n as i32),
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// A built-in variable whose value is computed rather than stored. The
    /// bounding box is the one the game's own code reads (`Monkey.bbox_bottom`
    /// decides whether a ledge opens), and GameMaker's edges are inclusive,
    /// which is what `collision::bbox` already returns.
    pub fn computed_var(&self, id: i32, name: &str) -> Option<Value> {
        if name == "xstart" || name == "ystart" {
            let inst = self.get_ref(id)?;
            return Some(Value::Real(if name == "xstart" {
                inst.xstart
            } else {
                inst.ystart
            }));
        }
        // The sprite's own size, which is what `sprite_width`/`sprite_height`
        // report — not the scaled box the collision code uses.
        if matches!(name, "sprite_width" | "sprite_height") {
            let inst = self.get_ref(id)?;
            let info = self.sprites.get(&self.sprite_of(inst))?;
            return Some(Value::Real(match name {
                "sprite_width" => info.width,
                _ => info.height,
            }));
        }
        let b = self.bbox_of(id)?;
        Some(Value::Real(match name {
            "bbox_left" => b.left,
            "bbox_right" => b.right,
            "bbox_top" => b.top,
            "bbox_bottom" => b.bottom,
            _ => return None,
        }))
    }

    /// The sound resource at a slot, which `action_if_sound` and the sound
    /// actions address by index.
    pub fn sound_name(&self, slot: i32) -> Option<String> {
        self.sound_names.get(&slot).cloned()
    }
}
