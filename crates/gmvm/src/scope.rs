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

/// Largest array index the runner accepts on either axis.
pub const MAX_INDEX: u32 = 32000;

#[derive(Debug, Default)]
pub struct Scope {
    globals: BTreeMap<String, Value>,
    /// One map per open block; a `var` lives in the innermost.
    locals: Vec<BTreeMap<String, Value>>,
    /// Names declared `globalvar`: a bare read or write goes to the globals.
    global_names: HashSet<String>,
}

impl Scope {
    pub fn new() -> Self {
        Scope {
            globals: BTreeMap::new(),
            locals: vec![BTreeMap::new()],
            global_names: HashSet::new(),
        }
    }

    pub fn push_block(&mut self) {
        self.locals.push(BTreeMap::new());
    }

    pub fn pop_block(&mut self) {
        if self.locals.len() > 1 {
            self.locals.pop();
        }
    }

    /// Push a frame with pre-bound values; script calls use it for `argumentN`.
    pub fn push_frame(&mut self, values: BTreeMap<String, Value>) {
        self.locals.push(values);
    }

    pub fn declare_local(&mut self, names: &[String]) {
        let top = self.locals.last_mut().expect("a scope");
        for n in names {
            top.insert(n.clone(), Value::Real(0.0));
        }
    }

    pub fn declare_global(&mut self, names: &[String]) {
        for n in names {
            self.global_names.insert(n.clone());
            self.globals.entry(n.clone()).or_insert(Value::Real(0.0));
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
        if self.global_names.contains(name) {
            return Ok(self.globals.get(name).cloned().unwrap_or(Value::Real(0.0)));
        }
        // Only a bare name consults locals. `other.x` and `global.x`
        // resolve their prefix first (FUN_00527280), so a local named `x`
        // must not shadow the other instance's field.
        if who == Who::Self_ && index.is_none() {
            for frame in self.locals.iter().rev() {
                if let Some(v) = frame.get(name) {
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
        if self.global_names.contains(name) {
            self.globals.insert(name.to_string(), value);
            return Ok(());
        }
        if who == Who::Self_ && index.is_none() {
            for frame in self.locals.iter_mut().rev() {
                if let Some(slot) = frame.get_mut(name) {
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
