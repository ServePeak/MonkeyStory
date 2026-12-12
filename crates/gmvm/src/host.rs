//! The seam between the VM and whatever owns instances.
//!
//! Builtin functions, builtin instance variables and user instance variables all
//! live on the far side: the runtime supplies them, the VM only resolves names.

use crate::error::Error;
use crate::value::Value;

/// Which instance a bare name resolves against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    Self_,
    Other,
    /// An explicit `global.name` access. The host owns the storage; it is not
    /// an instance variable, so it must not resolve against self.
    Global,
}

/// The VM's view of instances: resolve names, dispatch builtins, select
/// `with` targets. One implementation per runtime (`gmrt::world::World`).
pub trait Host {
    /// Read a variable on an instance. `None` means "no such variable"; an
    /// error is "not a variable at all" (the runner's wrong-name error).
    fn instance_get(
        &mut self,
        who: Who,
        name: &str,
        index: Option<u32>,
    ) -> Result<Option<Value>, Error>;
    /// Write a variable; `Ok(false)` when the instance has no such variable and
    /// it should be created.
    fn instance_set(
        &mut self,
        who: Who,
        name: &str,
        index: Option<u32>,
        value: Value,
    ) -> Result<bool, Error>;
    /// Call a builtin, a script or a library function by name.
    fn call(&mut self, name: &str, args: &[Value]) -> Result<Value, Error>;
    /// Read `Object.field`: an object accessor resolves against the object
    /// table, not against self. Hosts that do not model objects refuse it.
    fn object_get(
        &mut self,
        _object: &str,
        _field: &str,
        _index: Option<u32>,
    ) -> Result<Value, Error> {
        Err(Error::Message(
            "object access is not available in this host",
        ))
    }

    /// Write `Object.field`.
    fn object_set(
        &mut self,
        _object: &str,
        _field: &str,
        _index: Option<u32>,
        _value: Value,
    ) -> Result<(), Error> {
        Err(Error::Message(
            "object access is not available in this host",
        ))
    }

    /// Instances selected by `with (target)`.
    fn select(&mut self, target: &Value) -> Result<Vec<i32>, Error>;
    /// Bind `self` to an instance for the duration of a `with` body, and undo it.
    fn enter_instance(&mut self, id: i32);
    fn leave_instance(&mut self);
}
