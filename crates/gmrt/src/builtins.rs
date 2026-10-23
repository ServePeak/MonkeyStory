//! The builtins the runtime implements itself, reached through the GML host.

use crate::world::World;
use gmvm::error::Error;
use gmvm::value::Value;

/// Dispatch a builtin the runtime owns. Names it does not own are errors for
/// now; each plan adds the ones its tests exercise, and the registry names the
/// rest so nothing silently returns a wrong value.
pub fn call(_world: &mut World, name: &str, _args: &[Value]) -> Result<Value, Error> {
    Err(Error::Message(Box::leak(
        format!("builtin {name} is not implemented in the runtime yet").into_boxed_str(),
    )))
}
