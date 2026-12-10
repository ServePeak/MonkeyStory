//! Name resolution: locals declared with `var`, globals, and instance variables.
//!
//! From the note: built-in instance variables have ids < 10000, user instance
//! variables ≥ 10000 and globals ≥ 100000, and the default resolver errors for
//! an unknown name unless the default-read flag is set — in which case an unset
//! user variable reads as 0. Array indices are encoded `row * 32000 + col`, and
//! an index ≥ 32000 or < 0 is a runtime error with the runner's text.

use crate::error::Error;
use crate::host::{Host, Who};
use crate::value::Value;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

/// Largest array index the runner accepts on either axis.
pub const MAX_INDEX: u32 = 32000;

#[derive(Debug, Default)]
pub struct Scope {
    globals: BTreeMap<Rc<str>, Value>,
    /// One frame per open block; a `var` lives in the innermost. Frames are
    /// small vectors searched linearly rather than `BTreeMap`s: a block holds
    /// a handful of locals, so a vector avoids a node allocation per `var`
    /// and a tree walk per access. Keys are shared handles, so a script's
    /// `argumentN` frame is a refcount per key rather than seventeen
    /// formatted `String`s per call.
    locals: Vec<Vec<(Rc<str>, Value)>>,
    /// Names declared `globalvar`: a bare read or write goes to the globals.
    global_names: HashSet<Rc<str>>,
    /// Retired frame vectors kept for reuse: script calls push one frame
    /// per call, and allocating it each time dominated small-script cost.
    pool: Vec<Vec<(Rc<str>, Value)>>,
}

impl Scope {
    pub fn new() -> Self {
        Scope {
            globals: BTreeMap::new(),
            // One capacity-1 outer vec, so constructing a fresh scope never
            // allocates; the frame slot itself comes from the pool on
            // `reset`/`push_block`. The pooled-scope path calls this on
            // every return, so this must stay allocation-free.
            locals: Vec::from([Vec::new()]),
            global_names: HashSet::new(),
            pool: Vec::new(),
        }
    }

    pub fn push_block(&mut self) {
        self.locals.push(Vec::new());
    }

    pub fn pop_block(&mut self) {
        if self.locals.len() > 1 {
            self.locals.pop();
        }
    }

    /// Reset to the fresh state `Scope::new` gives, keeping every vector's
    /// capacity (locals frames, retired-frame pool) so a pooled scope
    /// re-enters service without allocating again.
    pub fn reset(&mut self) {
        self.globals.clear();
        self.global_names.clear();
        // Drain frames into the pool, keeping `locals`' own capacity: the
        // old `mem::take` left an empty vec behind and pushed a fresh frame
        // into it, allocating the outer vec again on every pooled reuse.
        for mut frame in self.locals.drain(..) {
            frame.clear();
            self.pool.push(frame);
        }
        // Reuse a pooled frame as the base frame when one is available.
        let base = self.pool.pop().unwrap_or_default();
        self.locals.push(base);
    }

    /// Push a frame with pre-bound values; script calls use it for `argumentN`.
    pub fn push_frame(&mut self, values: Vec<(Rc<str>, Value)>) {
        self.locals.push(values);
    }

    /// Take a spare frame vector from the pool, or allocate one.
    pub fn take_pooled_frame(&mut self) -> Vec<(Rc<str>, Value)> {
        self.pool.pop().unwrap_or_default()
    }

    /// Return a frame's capacity to the pool for the next script call.
    pub fn return_frame(&mut self, mut frame: Vec<(Rc<str>, Value)>) {
        frame.clear();
        self.pool.push(frame);
    }

    /// Pop the top frame and hand it back, restoring the pool entry.
    pub fn pop_block_to_pool(&mut self) {
        if self.locals.len() > 1 {
            let frame = self.locals.pop().unwrap();
            self.return_frame(frame);
        }
    }

    pub fn declare_local(&mut self, names: &[String]) {
        let top = self.locals.last_mut().expect("a scope");
        for n in names {
            match top.iter_mut().find(|(key, _)| &**key == n.as_str()) {
                Some((_, slot)) => *slot = Value::Real(0.0),
                None => top.push((Rc::from(n.as_str()), Value::Real(0.0))),
            }
        }
    }

    pub fn declare_global(&mut self, names: &[String]) {
        for n in names {
            let key = Rc::from(n.as_str());
            self.global_names.insert(Rc::clone(&key));
            self.globals.entry(key).or_insert(Value::Real(0.0));
        }
    }

    /// Encode a subscript list: one index is itself, two are row/column.
    pub fn encode_index(idx: &[Value]) -> Result<Option<u32>, Error> {
        Ok(match idx.len() {
            0 => None,
            1 => Some(Self::one(&idx[0])?),
            _ => {
                let row = Self::one(&idx[0])?;
                let col = Self::one(&idx[1])?;
                // `one` already rejects every component >= MAX_INDEX, so the
                // packed value cannot reach MAX_INDEX * MAX_INDEX.
                Some(row.saturating_mul(MAX_INDEX).saturating_add(col))
            }
        })
    }

    fn one(v: &Value) -> Result<u32, Error> {
        let n = match v {
            Value::Real(n) => *n,
            Value::Str(_) => return Err(Error::Type),
        };
        if n < 0.0 {
            return Err(Error::ArrayIndexNegative);
        }
        if n >= MAX_INDEX as f64 {
            return Err(Error::ArrayIndexLarge);
        }
        Ok(n as u32)
    }

    pub fn get(
        &self,
        name: &str,
        index: Option<u32>,
        who: Who,
        host: &mut dyn Host,
    ) -> Result<Value, Error> {
        if who == Who::Global {
            return match host.instance_get(who, name, index)? {
                Some(v) => Ok(v),
                None => Ok(Value::Real(0.0)),
            };
        }
        // The empty check first: most scopes declare no `globalvar` names,
        // and hashing every variable access into an empty set was pure cost.
        if !self.global_names.is_empty() && self.global_names.contains(name) {
            return Ok(self.globals.get(name).cloned().unwrap_or(Value::Real(0.0)));
        }
        // Only a bare name consults locals. `other.x` and `global.x`
        // resolve their prefix first (FUN_00527280), so a local named `x`
        // must not shadow the other instance's field.
        if who == Who::Self_ && index.is_none() {
            for frame in self.locals.iter().rev() {
                if let Some((_, v)) = frame.iter().find(|(key, _)| &**key == name) {
                    return Ok(v.clone());
                }
            }
        }
        match host.instance_get(who, name, index)? {
            Some(v) => Ok(v),
            None => Err(Error::Message("unknown variable")),
        }
    }

    pub fn set(
        &mut self,
        name: &str,
        index: Option<u32>,
        who: Who,
        host: &mut dyn Host,
        value: Value,
    ) -> Result<(), Error> {
        if who == Who::Global {
            if !host.instance_set(who, name, index, value)? {
                return Err(Error::Message("unknown variable"));
            }
            return Ok(());
        }
        // The empty check first: most scopes declare no `globalvar` names,
        // and hashing every variable access into an empty set was pure cost.
        if !self.global_names.is_empty() && self.global_names.contains(name) {
            // Update in place when the key exists: `Rc::from(name)` per write
            // allocated a fresh key buffer even for an overwrite. Only the
            // first insert allocates.
            match self.globals.get_mut(name) {
                Some(slot) => *slot = value,
                None => {
                    self.globals.insert(Rc::from(name), value);
                }
            }
            return Ok(());
        }
        if who == Who::Self_ && index.is_none() {
            for frame in self.locals.iter_mut().rev() {
                if let Some((_, slot)) = frame.iter_mut().find(|(key, _)| &**key == name) {
                    *slot = value;
                    return Ok(());
                }
            }
        }
        if !host.instance_set(who, name, index, value)? {
            return Err(Error::Message("unknown variable"));
        }
        Ok(())
    }
}
