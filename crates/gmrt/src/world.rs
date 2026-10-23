//! The world: instances, their ids, the object table, and the GML host.
//!
//! The runner never reuses an instance id, keeps destroyed instances out of
//! iteration, and reads a user variable that was never written as 0.

use crate::instance::{Instance, ALARM_COUNT};
use gmvm::error::Error;
use gmvm::host::{Host, Who};
use gmvm::value::Value;
use std::collections::{BTreeMap, HashMap};

/// One object's definition as the runtime needs it: identity, inheritance, the
/// sprite it draws with, and its event/action tree.
#[derive(Debug, Clone)]
pub struct ObjectDef {
    pub name: String,
    /// Index of the parent object, `-1` for none. `def == 4` walks this chain.
    pub parent: i32,
    pub sprite: i32,
    pub mask: i32,
    pub depth: f64,
    pub solid: bool,
    pub visible: bool,
    pub persistent: bool,
    /// The object's event tree, as the data file carries it.
    pub events: Vec<gmdata::object::Event>,
}

impl ObjectDef {
    /// Build a definition from the data file's object record.
    pub fn from_record(name: String, rec: &gmdata::object::Object, depth: f64) -> Self {
        ObjectDef {
            name,
            parent: rec.f14 as i32,
            sprite: rec.f04 as i32,
            mask: rec.f18 as i32,
            depth,
            solid: rec.f08,
            visible: rec.f10,
            persistent: rec.f09,
            events: rec.events.clone(),
        }
    }

    /// The action lists this object runs for `(group, kind)`, in the file's
    /// order. That is the runner's `CEvent` lookup.
    pub fn actions_for(&self, group: u32, kind: u32) -> Vec<&[gmdata::object::Action]> {
        self.events
            .iter()
            .filter(|e| e.group == group && e.kind as u32 == kind)
            .map(|e| e.actions.as_slice())
            .collect()
    }
}

#[derive(Debug)]
pub struct World {
    pub instances: Vec<Instance>,
    pub objects: Vec<ObjectDef>,
    pub next_id: i32,
    /// Frame counter (`PTR_DAT_0058f468`).
    pub clock: u64,
    /// Set when a phase asked for a room change; the frame loop checks it after
    /// every phase, which is what makes a warp instant.
    pub room_change: Option<i32>,
    /// The instance currently bound to `self` (0 when none).
    pub self_id: i32,
    pub other_id: i32,
    /// Scripts, installed once at boot. `Rc` so a call can clone the table
    /// cheaply while the interpreter borrows the world.
    pub scripts: HashMap<String, std::rc::Rc<Vec<gmvm::ast::Stmt>>>,
}

impl Default for World {
    fn default() -> Self {
        World {
            instances: Vec::new(),
            objects: Vec::new(),
            // The runner's first id is 100000.
            next_id: 100_000,
            clock: 0,
            room_change: None,
            self_id: 0,
            other_id: 0,
            scripts: HashMap::new(),
        }
    }
}

impl World {
    pub fn create(&mut self, object: usize) -> i32 {
        let id = self.next_id;
        self.next_id += 1;
        let mut inst = Instance::new(id, object);
        if let Some(def) = self.objects.get(object) {
            inst.depth = def.depth;
            inst.visible = def.visible;
            inst.solid = def.solid;
            inst.persistent = def.persistent;
        }
        self.instances.push(inst);
        id
    }

    pub fn get(&mut self, id: i32) -> Result<&mut Instance, Error> {
        self.instances
            .iter_mut()
            .find(|i| i.id == id)
            .ok_or(Error::Message("no such instance"))
    }

    pub fn get_ref(&self, id: i32) -> Option<&Instance> {
        self.instances.iter().find(|i| i.id == id)
    }

    /// Destroy: the runner marks it dead and drops it from the list.
    pub fn destroy(&mut self, id: i32) {
        if let Some(inst) = self.instances.iter_mut().find(|i| i.id == id) {
            inst.alive = false;
        }
        self.instances.retain(|i| i.id != id);
    }

    /// Live instances in creation order (the runner's slot order).
    pub fn live(&self) -> impl Iterator<Item = &Instance> {
        self.instances.iter().filter(|i| i.alive)
    }

    pub fn count(&self) -> usize {
        self.instances.iter().filter(|i| i.alive).count()
    }

    /// Resolve `who` to an instance id.
    fn who(&self, who: Who) -> i32 {
        match who {
            Who::Self_ => self.self_id,
            Who::Other => self.other_id,
        }
    }

    /// Instances of an object and its descendants — what `with (object)` means.
    pub fn of_object(&self, object: usize) -> Vec<i32> {
        let mut out = Vec::new();
        for inst in self.live() {
            let mut o = inst.object as i32;
            loop {
                if o == object as i32 {
                    out.push(inst.id);
                    break;
                }
                match self.objects.get(o as usize) {
                    Some(def) if def.parent >= 0 => o = def.parent,
                    _ => break,
                }
            }
        }
        out
    }

    /// Run a script by name with `self` bound to `id`.
    pub fn run_script(&mut self, name: &str, args: &[Value]) -> Result<Value, Error> {
        let body = self
            .scripts
            .get(name)
            .cloned()
            .ok_or(Error::Message("no such script"))?;
        let saved = self.self_id;
        let scripts = self.scripts.clone();
        let result = {
            let mut interp = gmvm::interp::Interp::new(self);
            interp.scripts = scripts;
            interp.call_script(name, &body, args)
        };
        self.self_id = saved;
        result
    }
}

fn key(name: &str, index: Option<u32>) -> String {
    match index {
        None => name.to_string(),
        Some(i) => format!("{name}[{i}]"),
    }
}

impl Host for World {
    fn instance_get(&mut self, who: Who, name: &str, index: Option<u32>) -> Result<Option<Value>, Error> {
        let id = self.who(who);
        let Some(inst) = self.instances.iter().find(|i| i.id == id) else {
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
        }
        Ok(Some(inst.vars.get(&key(name, index)).cloned().unwrap_or(Value::Real(0.0))))
    }

    fn instance_set(&mut self, who: Who, name: &str, index: Option<u32>, value: Value) -> Result<bool, Error> {
        let id = self.who(who);
        let Some(inst) = self.instances.iter_mut().find(|i| i.id == id) else {
            return Err(Error::Message("no self instance"));
        };
        if name == "alarm" {
            if let (Some(i), Value::Real(v)) = (index, &value) {
                return Ok(inst.set_alarm(i as usize, *v as i32));
            }
            return Ok(false);
        }
        if index.is_none() && inst.set(name, &value) {
            return Ok(true);
        }
        inst.vars.insert(key(name, index), value);
        Ok(true)
    }

    fn call(&mut self, name: &str, args: &[Value]) -> Result<Value, Error> {
        crate::builtins::call(self, name, args)
    }

    fn select(&mut self, target: &Value) -> Result<Vec<i32>, Error> {
        match target {
            Value::Real(o) => Ok(self.of_object(*o as usize)),
            Value::Str(s) => {
                let idx = self.objects.iter().position(|d| d.name == **s);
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

    fn object_get(&mut self, object: &str, field: &str, index: Option<u32>) -> Result<Value, Error> {
        let idx = self
            .objects
            .iter()
            .position(|d| d.name == object)
            .ok_or(Error::Message("no such object"))?;
        let ids = self.of_object(idx);
        let Some(first) = ids.first().copied() else {
            return Err(Error::Message("no instance of that object"));
        };
        let inst = self.instances.iter().find(|i| i.id == first).expect("live instance");
        if index.is_none() {
            if let Some(v) = inst.get(field) {
                return Ok(v);
            }
        }
        Ok(inst.vars.get(&key(field, index)).cloned().unwrap_or(Value::Real(0.0)))
    }

    fn object_set(&mut self, object: &str, field: &str, index: Option<u32>, value: Value) -> Result<(), Error> {
        let idx = self
            .objects
            .iter()
            .position(|d| d.name == object)
            .ok_or(Error::Message("no such object"))?;
        let ids = self.of_object(idx);
        for id in ids {
            let inst = self.instances.iter_mut().find(|i| i.id == id).expect("live");
            if index.is_none() && inst.set(field, &value) {
                continue;
            }
            inst.vars.insert(key(field, index), value.clone());
        }
        Ok(())
    }
}

/// The alarm count is part of the runtime's shape; re-exported for tests.
pub const ALARMS: usize = ALARM_COUNT;

/// A user map for hosts that need one.
pub type UserVars = BTreeMap<String, Value>;
