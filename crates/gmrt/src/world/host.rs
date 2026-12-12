//! The `gmvm::host::Host` implementation: name resolution between GML and the world.

use super::*;

impl Host for World {
    fn instance_get(
        &mut self,
        who: Who,
        name: &str,
        index: Option<u32>,
    ) -> Result<Option<Value>, Error> {
        // An explicit `global.name` never resolves against an instance. The
        // game keeps hprand/mprand/atkrand/magicrand across events this way.
        if who == Who::Global {
            if index.is_none() {
                if let Some(v) = self.world_variable(name) {
                    return Ok(Some(v));
                }
            }
            // A bare name is looked up as borrowed: building `name[index]`
            // allocated a `String` on every global read (D23).
            let stored = match index {
                None => self.globals.get(name),
                Some(i) => self.globals.get(&key(name, Some(i))),
            };
            return Ok(Some(stored.cloned().unwrap_or(Value::Real(0.0))));
        }
        // Room globals and the view array are not instance variables: the
        // runner resolves them before it looks at an instance.
        match name {
            "room_width" => return Ok(Some(Value::Real(self.room_width as f64))),
            "room_height" => return Ok(Some(Value::Real(self.room_height as f64))),
            _ => {}
        }
        if let Some(v) = self.view_var(name, index) {
            return Ok(Some(v));
        }
        // The score/lives/health globals and the input variables are not
        // instance variables: GameMaker reads them anywhere, including room
        // creation code and through another object, so they resolve first.
        if index.is_none() {
            if let Some(v) = self.world_variable(name) {
                return Ok(Some(v));
            }
        }
        if index.is_none() {
            match name {
                "mouse_x" => return Ok(Some(Value::Real(self.input.mouse_x))),
                "mouse_y" => return Ok(Some(Value::Real(self.input.mouse_y))),
                "mouse_button" => {
                    return Ok(Some(Value::Real(
                        self.input.mouse.first().map(|b| *b as f64).unwrap_or(0.0),
                    )))
                }
                "keyboard_key" => return Ok(Some(Value::Real(self.keyboard_key as f64))),
                "keyboard_lastchar" => {
                    return Ok(Some(Value::Str(self.keyboard_lastchar.as_str().into())))
                }
                "keyboard_string" => {
                    return Ok(Some(Value::Str(self.keyboard_string.as_str().into())))
                }
                "keyboard_lastkey" => return Ok(Some(Value::Real(self.keyboard_lastkey as f64))),
                "mouse_lastbutton" => {
                    return Ok(Some(Value::Real(
                        self.mouse_lastbutton.map(|b| b as f64).unwrap_or(0.0),
                    )))
                }
                _ => {}
            }
        }
        let id = self.who(who);
        let Some(inst) = self.id_index.get(&id).and_then(|s| self.instances.get(*s)) else {
            // Room creation code runs with no instance bound: only resources and
            // room globals resolve, everything else is unset.
            if id == 0 {
                let stored = match index {
                    None => self.globals.get(name),
                    Some(i) => self.globals.get(&key(name, Some(i))),
                };
                if let Some(v) = stored {
                    return Ok(Some(v.clone()));
                }
                return Ok(Some(
                    self.resources
                        .get(name)
                        .or_else(|| self.constants.get(name))
                        .map(|v| Value::Real(*v))
                        .unwrap_or(Value::Real(0.0)),
                ));
            }
            return Err(Error::Message("no self instance"));
        };
        // alarm[i] is the only subscripted builtin variable with a fixed array.
        if name == "alarm" {
            return Ok(match index {
                Some(i) => inst.alarm(i as usize).map(|v| Value::Real(v as f64)),
                None => None,
            });
        }
        if index.is_none() {
            if let Some(v) = inst.get(name) {
                return Ok(Some(v));
            }
            if let Some(v) = self.computed_var(id, name) {
                return Ok(Some(v));
            }
        }
        if index.is_none() {
            if let Some(slot) = self.resources.get(name) {
                return Ok(Some(Value::Real(*slot)));
            }
            if let Some(v) = self.constants.get(name) {
                return Ok(Some(Value::Real(*v)));
            }
        }
        let stored = match index {
            None => inst.vars.get(name),
            Some(i) => inst.vars.get(&key(name, Some(i))),
        };
        Ok(Some(stored.cloned().unwrap_or(Value::Real(0.0))))
    }

    fn instance_set(
        &mut self,
        who: Who,
        name: &str,
        index: Option<u32>,
        value: Value,
    ) -> Result<bool, Error> {
        // No box-cache drop here: it happens below, only for a write that
        // can actually change a box (see `box_affecting`).
        if who == Who::Global {
            if index.is_none() && self.set_world_variable(name, &value)? {
                return Ok(true);
            }
            self.globals.insert(key(name, index), value);
            return Ok(true);
        }
        if index.is_none() && self.set_world_variable(name, &value)? {
            return Ok(true);
        }
        if name == "keyboard_string" {
            if let Value::Str(s) = &value {
                self.keyboard_string = s.to_string();
                return Ok(true);
            }
        }
        if let Value::Real(n) = value {
            if self.set_view_var(name, index, n) {
                return Ok(true);
            }
        }
        // A GML assignment can move an instance or change its sprite/scale.
        // This path writes the record directly (it does not go through
        // `get`), so a box-affecting write must drop the cached boxes
        // itself; user variables and other builtins leave the cache intact.
        let id = self.who(who);
        if index.is_none() && Self::box_affecting(name) {
            self.invalidate_box(id);
        }
        let slot = self.id_index.get(&id).copied();
        let Some(inst) = slot.and_then(|s| self.instances.get_mut(s)) else {
            if id == 0 {
                // A global assignment from room creation code: kept so later
                // scripts see it.
                self.globals.insert(name.to_string(), value);
                return Ok(true);
            }
            return Err(Error::Message("no self instance"));
        };
        if name == "alarm" {
            if let (Some(i), Value::Real(v)) = (index, &value) {
                return Ok(inst.set_alarm(i as usize, crate::alarms::steps(*v)));
            }
            return Ok(false);
        }
        if index.is_none() {
            // A builtin field (x, y, depth, ...) is written in place; a user
            // variable is then overwritten without rebuilding its name (D23).
            if inst.set(name, &value) {
                return Ok(true);
            }
            inst.vars.set(name, value);
            return Ok(true);
        }
        inst.vars.insert(key(name, index), value);
        Ok(true)
    }

    fn call(&mut self, name: &str, args: &[Value]) -> Result<Value, Error> {
        // A DnD "execute script" action names the script directly, so the
        // script table is consulted before the builtin table. One lookup:
        // the body rides straight into `run_script_body` instead of being
        // hashed again by a second table read.
        if let Some(body) = self.scripts.get(name).cloned() {
            return self.run_script_body(name, body, args);
        }
        crate::builtins::call(self, name, args)
    }

    fn select(&mut self, target: &Value) -> Result<Vec<i32>, Error> {
        match target {
            // GM's special object selectors, which `with` accepts directly:
            // all = every live instance, self = the caller, other = the
            // current other, noone = none. They are not object slots; treating
            // -3 as an object index selected nothing.
            Value::Real(-3.0) => Ok(self.live().map(|i| i.id).collect()),
            Value::Real(-1.0) => Ok(self
                .live()
                .filter(|i| i.id == self.self_id)
                .map(|i| i.id)
                .collect()),
            Value::Real(-2.0) => Ok(self
                .live()
                .filter(|i| i.id == self.other_id)
                .map(|i| i.id)
                .collect()),
            Value::Real(-4.0) => Ok(Vec::new()),
            Value::Real(o) if *o < 0.0 => Ok(Vec::new()),
            Value::Real(o) => Ok(self.of_object(*o as usize)),
            Value::Str(s) => {
                let idx = object_slot(self, s);
                Ok(idx.map(|o| self.of_object(o)).unwrap_or_default())
            }
        }
    }

    fn enter_instance(&mut self, id: i32) {
        self.other_id = self.self_id;
        self.self_id = id;
    }

    fn leave_instance(&mut self) {
        self.self_id = self.other_id;
        self.other_id = 0;
    }

    fn object_get(
        &mut self,
        object: &str,
        field: &str,
        index: Option<u32>,
    ) -> Result<Value, Error> {
        let idx = object_slot(self, object).ok_or(Error::Message("no such object"))?;
        // GM reads 0 from an object with no live instances instead of failing.
        // First live id only: cloning the whole bucket to keep element 0
        // charged every `Obj.field` read in a 600-instance room.
        let Some(first) = self.first_of_object(idx) else {
            return Ok(Value::Real(0.0));
        };
        if index.is_none() {
            if let Some(v) = self.world_variable(field) {
                return Ok(v);
            }
        }
        // `first_of_object` only returns live ids, so the index lookup
        // cannot miss on a consistent world; fall back to the same 0 as
        // the no-instance read above rather than panicking if it ever does.
        let Some(inst) = self
            .id_index
            .get(&first)
            .and_then(|s| self.instances.get(*s))
        else {
            return Ok(Value::Real(0.0));
        };
        if field == "alarm" {
            return Ok(match index {
                Some(i) => inst
                    .alarm(i as usize)
                    .map(|v| Value::Real(v as f64))
                    .unwrap_or(Value::Real(0.0)),
                None => Value::Real(0.0),
            });
        }
        if index.is_none() {
            if let Some(v) = inst.get(field) {
                return Ok(v);
            }
            if let Some(v) = self.computed_var(first, field) {
                return Ok(v);
            }
        }
        let stored = match index {
            None => inst.vars.get(field),
            Some(i) => inst.vars.get(&key(field, Some(i))),
        };
        Ok(stored.cloned().unwrap_or(Value::Real(0.0)))
    }

    fn object_set(
        &mut self,
        object: &str,
        field: &str,
        index: Option<u32>,
        value: Value,
    ) -> Result<(), Error> {
        if index.is_none() && self.set_world_variable(field, &value)? {
            return Ok(());
        }
        let idx = object_slot(self, object).ok_or(Error::Message("no such object"))?;
        let ids = self.of_object(idx);
        // Same as instance_set: `Monkey.x = ...` bypasses `get`, so a
        // box-affecting field drops those instances' cached boxes.
        if index.is_none() && Self::box_affecting(field) {
            for id in &ids {
                self.invalidate_box(*id);
            }
        }
        for id in ids {
            // The loop only writes fields (no event dispatch), so every id
            // stays live; skip defensively instead of panicking if the
            // index ever disagrees.
            let Some(&slot) = self.id_index.get(&id) else {
                continue;
            };
            let Some(inst) = self.instances.get_mut(slot) else {
                continue;
            };
            // `Other.alarm[n] = steps` is the same built-in alarm array as
            // `alarm[n] = steps` in the instance's own scope. Without this
            // branch the assignment became a user variable literally named
            // "alarm[7]" and the other object's alarm never fired (the
            // Monkey's attack set SCOREKEEP.alarm[7] to clear `anim`).
            if field == "alarm" {
                if let (Some(i), Value::Real(v)) = (index, &value) {
                    inst.set_alarm(i as usize, crate::alarms::steps(*v));
                }
                continue;
            }
            if index.is_none() {
                if inst.set(field, &value) {
                    continue;
                }
                inst.vars.set(field, value.clone());
                continue;
            }
            inst.vars.insert(key(field, index), value.clone());
        }
        Ok(())
    }
}
