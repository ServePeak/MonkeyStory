//! Script records: the GML source the game ships.
//!
//! Layout (verified against `FUN_004adc48` and the record dump):
//! `u32 version, u32 length, length bytes of source`. The name comes from the
//! record's own prefix, not this payload.

use crate::container::Error;
use crate::stream::{latin1, need, u32_at, Decoded};

#[derive(Debug, Clone)]
pub struct Script {
    pub name: String,
    /// The source exactly as stored: Latin-1 bytes, CRLF line endings kept.
    pub source: String,
}

/// Read a named record as a script.
pub fn read(decoded: &Decoded) -> Result<Script, Error> {
    let name = decoded
        .name
        .as_ref()
        .ok_or(Error::MissingName("script"))?;
    let p = &decoded.payload;
    need(p, 0, 8)?;
    let len = u32_at(p, 4) as usize;
    if 8 + len > p.len() {
        return Err(Error::Length(len, p.len() - 8));
    }
    Ok(Script {
        name: latin1(name),
        source: latin1(&p[8..8 + len]),
    })
}
