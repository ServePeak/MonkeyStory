//! A GML interpreter with the runner's semantics.
//!
//! The runner compiles GML to bytecode; this port interprets the source, which
//! ships in the game data. Semantics come from `decompile/notes/subsystem-gml.md`
//! and from the handlers it cites.

pub mod ast;
pub mod error;
pub mod host;
pub mod interp;
pub mod lexer;
pub mod parser;
pub mod registry;
pub mod scope;
pub mod value;
