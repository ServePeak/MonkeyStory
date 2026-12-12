//! Debug switches, read once.
//!
//! These are diagnostics, not game state. Reading the environment on every
//! dispatch/action/rectangle put a getenv in the hottest loops; the values
//! cannot change while a run is in progress, so cache them.

use std::sync::OnceLock;

#[derive(Debug)]
/// Diagnostic switches, read from the environment once per process. All
/// off by default; `trace` gates the per-frame stderr narration.
pub struct Flags {
    pub trace: bool,
    pub trace_rect: bool,
    pub trace_create: bool,
    pub trace_save: bool,
    pub coll_trace: bool,
    pub mp_watch: bool,
    pub jp_watch: bool,
    pub debug_collide: bool,
}

fn read(name: &str) -> bool {
    std::env::var_os(name).is_some()
}

/// The process-wide flags, parsed from the environment on first use.
pub fn flags() -> &'static Flags {
    static FLAGS: OnceLock<Flags> = OnceLock::new();
    FLAGS.get_or_init(|| Flags {
        trace: read("MONKEYSTORY_TRACE"),
        trace_rect: read("MONKEYSTORY_TRACE_RECT"),
        trace_create: read("MONKEYSTORY_TRACE_CREATE"),
        trace_save: read("MONKEYSTORY_TRACE_SAVE"),
        coll_trace: read("MONKEY_COLL_TRACE"),
        mp_watch: read("MONKEY_MP_WATCH"),
        jp_watch: read("MONKEY_JP_WATCH"),
        debug_collide: read("MONKEYSTORY_DEBUG_COLLIDE"),
    })
}
