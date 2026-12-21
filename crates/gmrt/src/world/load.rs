//! `game_load` restore: rebuilds the saved room from its instance list.

use super::*;

impl World {
    /// Capture the current world state into a `Save` (single source of truth
    /// shared by `game_save` and interactive shell Save-to-slot buttons).
    pub fn capture_save(&self) -> crate::save::Save {
        let mut instances = Vec::new();
        let mut instance_state = Vec::new();
        let mut string_vars = Vec::new();
        for (instance_index, i) in self.live().enumerate() {
            for (var_index, (_, v)) in i.vars.iter().enumerate() {
                if matches!(v, Value::Str(s) if s.is_empty()) {
                    string_vars.push((instance_index, var_index));
                }
            }
            instances.push((
                i.object,
                i.x,
                i.y,
                i.vars
                    .iter()
                    .map(|(k, v)| {
                        let (value, text) = match v {
                            Value::Real(n) => (*n, String::new()),
                            Value::Str(s) => (0.0, s.to_string()),
                        };
                        (k.clone(), value, text)
                    })
                    .collect(),
            ));
            // FUN_004ab990 writes the built-in fields before the user
            // variables; keep them parallel to `instances` so a loaded
            // game resumes mid-jump with its alarms and sprite intact.
            instance_state.push(crate::save::InstanceState {
                sprite_index: i.sprite_index,
                image_index: i.image_index,
                image_speed: i.image_speed,
                image_xscale: i.image_xscale,
                image_yscale: i.image_yscale,
                angle: i.angle,
                depth: i.depth,
                xstart: i.xstart,
                ystart: i.ystart,
                xprevious: i.xprevious,
                yprevious: i.yprevious,
                hspeed: i.hspeed,
                vspeed: i.vspeed,
                last_direction: i.last_direction,
                gravity: i.gravity,
                gravity_direction: i.gravity_direction,
                friction: i.friction,
                visible: i.visible,
                solid: i.solid,
                persistent: i.persistent,
                alarms: i.alarms,
            });
        }
        crate::save::Save {
            game_id: self.game_id,
            room: self.current_room.unwrap_or(0),
            transition: self.room_change.unwrap_or(0),
            score: self.score,
            lives: self.lives,
            health: self.health,
            frame: self.clock,
            globals: self
                .globals
                .iter()
                .map(|(k, v)| {
                    let id = self.resources.get(k).copied().unwrap_or(0.0) as u32;
                    (
                        id,
                        match v {
                            Value::Real(r) => *r,
                            Value::Str(_) => 0.0,
                        },
                    )
                })
                .collect(),
            trailing: [777, 888],
            room_count: 1,
            instances,
            named_globals: self
                .globals
                .iter()
                .map(|(k, v)| {
                    let (value, text) = match v {
                        Value::Real(n) => (*n, String::new()),
                        Value::Str(s) => (0.0, s.to_string()),
                    };
                    (k.clone(), value, text)
                })
                .collect(),
            string_globals: self
                .globals
                .iter()
                .enumerate()
                .filter(|(_, (_, v))| matches!(v, Value::Str(s) if s.is_empty()))
                .map(|(i, _)| i)
                .collect(),
            string_vars,
            bool_flags: Vec::new(),
            instance_state,
            saved_at_ms: crate::save::wall_now_ms(),
        }
    }

    /// Validate and stage a decoded `Save` for handover (shared by shells
    /// loading directly from a slot picker without bouncing through a filename).
    pub fn request_load_save(&mut self, save: crate::save::Save) -> bool {
        if save.game_id != self.game_id {
            return false;
        }
        if save.room < 0 || !self.room_order.contains(&save.room) {
            return false;
        }
        self.score = save.score;
        self.lives = save.lives;
        self.health = save.health;
        self.clock = save.frame;
        self.room_change = Some(save.room);
        self.pending_load = Some(save);
        true
    }

    /// Finish a `game_load` once the target room exists. `game_load` can only
    /// ask for the room; the binary rebuilds it and then calls this before the
    /// next frame. Restoring here, after Room Start, is what makes a save
    /// actually resume the game: the old loader restored the three counters and
    /// the room index but left every instance at its room-start default.
    ///
    /// Instances are matched by object slot and creation order, so the ids of
    /// the room's own instances survive and variables that point at them remain
    /// valid. Extra saved instances are created; extra live ones are destroyed.
    pub fn apply_pending_load(&mut self) -> bool {
        let Some(save) = self.pending_load.clone() else {
            return false;
        };
        if self.current_room != Some(save.room) {
            // The caller changed its mind about the room; keep the save for the
            // room it names.
            self.pending_load = Some(save);
            return false;
        }
        self.pending_load = None;
        // The reload dispatch clears the input tables before rebuilding
        // (`FUN_0053e51c` -> `FUN_00513eb8`). The save carries no input state,
        // so nothing the player held in the old room survives into the load.
        self.reset_input();
        self.score = save.score;
        self.lives = save.lives;
        self.health = save.health;
        self.clock = save.frame;

        // Named globals first: they are the port extension and carry the real
        // variable names. The numeric list is the original layout; map its
        // resource ids back to names where it can, without overwriting a named
        // value.
        for (index, (name, value, text)) in save.named_globals.iter().enumerate() {
            let v = if text.is_empty() && !save.string_globals.contains(&index) {
                Value::Real(*value)
            } else {
                Value::Str(text.as_str().into())
            };
            self.globals.insert(name.clone(), v);
        }
        let by_slot: std::collections::HashMap<u32, String> = self
            .resources
            .iter()
            .filter(|(_, slot)| **slot >= 0.0)
            .map(|(name, slot)| (*slot as u32, name.clone()))
            .collect();
        for (id, value) in &save.globals {
            if *id == 0 {
                continue;
            }
            if let Some(name) = by_slot.get(id) {
                self.globals
                    .entry(name.clone())
                    .or_insert(Value::Real(*value));
            }
        }

        let mut available: std::collections::BTreeMap<usize, std::collections::VecDeque<i32>> =
            std::collections::BTreeMap::new();
        for inst in self.instances.iter().filter(|i| i.alive) {
            available.entry(inst.object).or_default().push_back(inst.id);
        }
        for (index, (object, x, y, vars)) in save.instances.iter().enumerate() {
            if *object >= self.objects.len() {
                continue;
            }
            let reused = available.get_mut(object).and_then(|q| q.pop_front());
            let id = match reused {
                Some(id) => id,
                None => self.create(*object),
            };
            let default_sprite = self.objects.get(*object).map(|o| o.sprite).unwrap_or(-1);
            let Ok(mut inst) = self.get(id) else { continue };
            inst.x = *x;
            inst.y = *y;
            if let Some(s) = save.instance_state.get(index) {
                // The runner's FUN_004ab990 dump: motion, facing sprite,
                // animation phase and every alarm survive the load. Zeroing
                // them here made a timed buff or attack chain silently vanish.
                inst.xstart = s.xstart;
                inst.ystart = s.ystart;
                inst.xprevious = s.xprevious;
                inst.yprevious = s.yprevious;
                inst.hspeed = s.hspeed;
                inst.vspeed = s.vspeed;
                inst.last_direction = s.last_direction;
                inst.gravity = s.gravity;
                inst.gravity_direction = s.gravity_direction;
                inst.friction = s.friction;
                inst.sprite_index = s.sprite_index;
                inst.image_index = s.image_index;
                inst.image_speed = s.image_speed;
                inst.image_xscale = s.image_xscale;
                inst.image_yscale = s.image_yscale;
                inst.angle = s.angle;
                inst.depth = s.depth;
                inst.visible = s.visible;
                inst.solid = s.solid;
                inst.persistent = s.persistent;
                inst.alarms = s.alarms;
            } else {
                // A save made before the extension only carried x/y/vars.
                inst.xstart = *x;
                inst.ystart = *y;
                inst.xprevious = *x;
                inst.yprevious = *y;
                inst.hspeed = 0.0;
                inst.vspeed = 0.0;
                inst.last_direction = 0.0;
                inst.sprite_index = default_sprite;
                inst.image_index = 0.0;
                inst.image_speed = 1.0;
                inst.alarms = [-1; crate::instance::ALARM_COUNT];
            }
            inst.alive = true;
            inst.vars.clear();
            for (var_index, (name, value, text)) in vars.iter().enumerate() {
                // An empty string carries no text in the original layout; the
                // port's MSVT extension records which empty values were
                // strings so a loaded form's `amount`/`txt` stay strings.
                let v = if text.is_empty() && !save.string_vars.contains(&(index, var_index)) {
                    Value::Real(*value)
                } else {
                    Value::Str(text.as_str().into())
                };
                inst.vars.insert(name.clone(), v);
            }
        }
        let leftovers: Vec<i32> = available.into_values().flatten().collect();
        for id in leftovers {
            self.destroy(id);
        }
        self.purge_dead();
        self.invalidate_box_cache();
        true
    }
}
