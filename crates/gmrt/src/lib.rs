//! The runtime: instances, the frame loop, events, alarms and collision.
//!
//! The frame order comes from `FUN_0053e53c` — see
//! `decompile/notes/execution-model.md` — not from the GM documentation.

pub mod audio;
pub mod builtins;
pub mod alarms;
pub mod debug;
pub mod collision;
pub mod collision_table;
pub mod constants;
pub mod draw;
pub mod events;
pub mod frame;
pub mod render;
pub mod save;
pub mod instance;
pub mod message;
pub mod motion;
pub mod view;
pub mod timing;
pub mod world;
pub use world::World;
pub use gmsnd; // the audio surface the tests drive
