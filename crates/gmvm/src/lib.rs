//! A GML interpreter with the runner's semantics.
//!
//! The runner compiles GML to bytecode; this port interprets the source, which
//! ships in the game data. Semantics come from `decompile/notes/subsystem-gml.md`
//! and from the handlers it cites.

pub mod error;
pub mod value;
