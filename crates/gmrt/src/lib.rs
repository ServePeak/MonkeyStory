//! The runtime: instances, the frame loop, events, alarms and collision.
//!
//! The frame order comes from `FUN_0053e53c` — see
//! `decompile/notes/execution-model.md` — not from the GM documentation.

pub mod alarms;
pub mod audio;
pub mod builtins;
pub mod builtins_actions;
pub mod collision;
pub mod collision_table;
pub mod constants;
pub mod debug;
pub mod draw;
pub mod events;
pub mod frame;
pub mod instance;
pub mod message;
pub mod motion;
pub mod render;
pub mod resolution;
pub mod save;
pub mod settings;
pub mod slots;
pub mod timing;
pub mod view;
pub mod world;
pub use gmsnd;
pub use world::World; // the audio surface the tests drive
