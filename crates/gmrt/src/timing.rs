//! Per-phase frame timing, off unless `MONKEYSTORY_FRAME_TIMING` is set.
//!
//! The frame spine (`frame::frame_with_background`) marks each phase; the
//! numbers are accumulated in atomics and printed by a harness. When the
//! variable is unset every mark is one relaxed load, so the shipped binaries
//! pay a few nanoseconds per frame for the ability to be profiled.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

/// The frame phases, in spine order; discriminants index `PHASES` and the
/// accumulator arrays, so variants must stay in this order.
#[derive(Clone, Copy)]
pub enum Phase {
    PurgeInput = 0,
    BeginStep = 1,
    Alarms = 2,
    InputEvents = 3,
    Step = 4,
    Motion = 5,
    Draw = 6,
    Collision = 7,
    EndStepPresent = 8,
}

/// Display names for `Phase`, same order as the enum.
pub const PHASES: [&str; 9] = [
    "purge/input",
    "begin step",
    "alarms",
    "input events",
    "step",
    "motion + boundary",
    "draw events",
    "collision",
    "end step + present",
];

static ENABLED: AtomicBool = AtomicBool::new(false);
static INIT: std::sync::Once = std::sync::Once::new();
static NANOS: [AtomicU64; 9] = [const { AtomicU64::new(0) }; 9];

/// Whether phase timing is being recorded in this process.
pub fn enabled() -> bool {
    INIT.call_once(|| {
        // OR with any earlier `enable()` call: `main` may have forced it on
        // for `--debug` after room entry already latched the env-only value.
        let on = ENABLED.load(Ordering::Relaxed)
            || std::env::var_os("MONKEYSTORY_FRAME_TIMING").is_some();
        ENABLED.store(on, Ordering::Relaxed);
    });
    ENABLED.load(Ordering::Relaxed)
}

/// Force phase timing on (the desktop shell's `--debug` HUD). Safe to call
/// before or after the first `enabled()`; see the OR there.
pub fn enable() {
    ENABLED.store(true, Ordering::Relaxed);
}

/// Add one measured phase duration to the accumulators.
pub fn add(phase: Phase, d: std::time::Duration) {
    NANOS[phase as usize].fetch_add(d.as_nanos() as u64, Ordering::Relaxed);
}

/// Close the phase that started at `t` and restart the clock. One relaxed load
/// when timing is off. On wasm there is no monotonic clock, so this is a
/// no-op and `t` (a `Duration` there) is never read.
#[cfg(not(target_arch = "wasm32"))]
pub fn mark(phase: Phase, t: &mut std::time::Instant) {
    if enabled() {
        let now = std::time::Instant::now();
        add(phase, now.duration_since(*t));
        *t = now;
    }
}

#[cfg(target_arch = "wasm32")]
pub fn mark(_phase: Phase, _t: &mut std::time::Duration) {}

/// Current accumulated nanoseconds per phase, for delta reporting
/// (the `--debug` HUD in the desktop shell). Always valid; zero when
/// timing was never enabled, which the caller reads as "no data".
pub fn snapshot() -> [u64; 9] {
    let mut out = [0u64; 9];
    for (i, n) in NANOS.iter().enumerate() {
        out[i] = n.load(Ordering::Relaxed);
    }
    out
}

/// Print the accumulated time per phase, with the share of the total.
pub fn report(frames: u64) {
    let total: u64 = NANOS.iter().map(|n| n.load(Ordering::Relaxed)).sum();
    if total == 0 {
        println!("frame timing: no phase ran (set MONKEYSTORY_FRAME_TIMING=1)");
        return;
    }
    println!("frame timing over {frames} frames:");
    for (i, name) in PHASES.iter().enumerate() {
        let ns = NANOS[i].load(Ordering::Relaxed);
        println!(
            "  {name:<20} {:>9.1} µs/frame  {:>5.1}%",
            ns as f64 / 1e3 / frames as f64,
            100.0 * ns as f64 / total as f64
        );
    }
    println!(
        "  {:<20} {:>9.1} µs/frame",
        "sum",
        total as f64 / 1e3 / frames as f64
    );
}
