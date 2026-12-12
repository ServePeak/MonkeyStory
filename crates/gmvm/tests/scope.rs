//! Task 5: scopes. Rules from the note's variable-storage section.

use gmvm::error::Error;
use gmvm::host::{Host, Who};
use gmvm::scope::{Scope, MAX_INDEX};
use gmvm::value::Value;
use std::collections::BTreeMap;

fn r(v: f64) -> Value {
    Value::Real(v)
}

/// An instance with builtin `x`/`y` and user variables that read 0 when unset.
#[derive(Default)]
struct Fake {
    x: f64,
    y: f64,
    user: BTreeMap<String, Value>,
}

impl Host for Fake {
    fn instance_get(
        &mut self,
        _who: Who,
        name: &str,
        index: Option<u32>,
    ) -> Result<Option<Value>, Error> {
        match name {
            "x" if index.is_none() => Ok(Some(r(self.x))),
            "y" if index.is_none() => Ok(Some(r(self.y))),
            _ if index.is_some() => Ok(Some(
                self.user.get(&key(name, index)).cloned().unwrap_or(r(0.0)),
            )),
            // A user variable reads 0 before it is written.
            _ => Ok(Some(self.user.get(name).cloned().unwrap_or(r(0.0)))),
        }
    }

    fn instance_set(
        &mut self,
        _who: Who,
        name: &str,
        index: Option<u32>,
        value: Value,
    ) -> Result<bool, Error> {
        match name {
            "x" if index.is_none() => {
                if let Value::Real(v) = value {
                    self.x = v;
                }
            }
            "y" if index.is_none() => {
                if let Value::Real(v) = value {
                    self.y = v;
                }
            }
            _ => {
                self.user.insert(key(name, index), value);
            }
        }
        Ok(true)
    }

    fn call(&mut self, _name: &str, _args: &[Value]) -> Result<Value, Error> {
        Ok(r(0.0))
    }

    fn select(&mut self, _target: &Value) -> Result<Vec<i32>, Error> {
        Ok(vec![])
    }

    fn enter_instance(&mut self, _id: i32) {}

    fn leave_instance(&mut self) {}
}

fn key(name: &str, index: Option<u32>) -> String {
    match index {
        None => name.to_string(),
        Some(i) => format!("{name}[{i}]"),
    }
}

#[test]
fn a_local_shadows_and_then_disappears() {
    let mut s = Scope::new();
    let mut host = Fake::default();
    s.set("x", None, Who::Self_, &mut host, r(5.0)).unwrap();
    s.push_block();
    s.declare_local(&["x".to_string()]);
    s.set("x", None, Who::Self_, &mut host, r(9.0)).unwrap();
    assert_eq!(s.get("x", None, Who::Self_, &mut host).unwrap(), r(9.0));
    s.pop_block();
    // Back to the instance's own x, untouched by the local.
    assert_eq!(s.get("x", None, Who::Self_, &mut host).unwrap(), r(5.0));
}

#[test]
fn a_globalvar_writes_the_global_table() {
    let mut s = Scope::new();
    let mut host = Fake::default();
    s.declare_global(&["g".to_string()]);
    s.set("g", None, Who::Self_, &mut host, r(3.0)).unwrap();
    // A nested scope still sees the global, not an instance variable.
    s.push_block();
    assert_eq!(s.get("g", None, Who::Self_, &mut host).unwrap(), r(3.0));
    assert_eq!(host.user.get("g"), None, "the host was not touched");
}

#[test]
fn an_unset_user_variable_reads_zero() {
    let s = Scope::new();
    let mut host = Fake::default();
    assert_eq!(
        s.get("never_written", None, Who::Self_, &mut host).unwrap(),
        r(0.0)
    );
}

#[test]
fn array_indices_are_checked_and_two_dimensional_ones_are_encoded() {
    assert_eq!(Scope::encode_index(&[r(3.0)]).unwrap(), Some(3));
    assert_eq!(
        Scope::encode_index(&[r(2.0), r(5.0)]).unwrap(),
        Some(2 * MAX_INDEX + 5)
    );
    assert_eq!(
        Scope::encode_index(&[r(-1.0)]).unwrap_err(),
        Error::ArrayIndexNegative
    );
    assert_eq!(
        Scope::encode_index(&[r(MAX_INDEX as f64)]).unwrap_err(),
        Error::ArrayIndexLarge
    );
}

#[test]
fn indexed_instance_variables_round_trip() {
    let mut s = Scope::new();
    let mut host = Fake::default();
    let idx = Scope::encode_index(&[r(4.0)]).unwrap();
    s.set("arr", idx, Who::Self_, &mut host, r(7.0)).unwrap();
    assert_eq!(s.get("arr", idx, Who::Self_, &mut host).unwrap(), r(7.0));
    // A different index is a different slot.
    let other = Scope::encode_index(&[r(5.0)]).unwrap();
    assert_eq!(s.get("arr", other, Who::Self_, &mut host).unwrap(), r(0.0));
}

/// `other.x` must read the other instance even when a local named `x` is
/// alive: the runner resolves the prefix before the name.
#[test]
fn a_local_does_not_shadow_other_dot_x() {
    let mut s = Scope::new();
    let mut host = Fake::default();
    host.x = 42.0;
    s.declare_local(&["x".into()]);
    s.set("x", None, Who::Self_, &mut host, r(7.0)).unwrap();
    assert_eq!(s.get("x", None, Who::Self_, &mut host), Ok(r(7.0)));
    assert_eq!(s.get("x", None, Who::Other, &mut host), Ok(r(42.0)));
    s.set("x", None, Who::Other, &mut host, r(99.0)).unwrap();
    assert_eq!(host.x, 99.0, "the write hit the other instance");
    assert_eq!(
        s.get("x", None, Who::Self_, &mut host),
        Ok(r(7.0)),
        "local still intact"
    );
}
