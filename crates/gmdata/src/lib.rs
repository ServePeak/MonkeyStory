//! Reads a GameMaker 8.1 game the way the MonkeyStory runner reads it.
//!
//! The authority for every layout here is the runner's own loader, documented
//! under `decompile/notes/`; see `monkeystory-rust/docs/superpowers/specs/`.

pub mod container;
pub mod background;
pub mod font;
pub mod object;
pub mod room;
pub mod script;
pub mod sound;
pub mod sprite;
pub mod inventory;
pub mod stream;
pub mod fixtures;
