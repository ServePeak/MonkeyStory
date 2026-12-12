//! D23 harness: the `name[index]` key allocation on a variable access.
//!
//! `World::instance_get`/`instance_set` built the key with `name.to_string()`
//! for a bare name — one heap allocation per user-variable read and per write —
//! and then looked it up in the instance's sorted `Vars`. A bare name can be
//! borrowed instead, and an existing variable can be overwritten in place, so
//! the common access allocates nothing. This measures both shapes on a
//! 12-variable instance.

use gmrt::instance::Vars;
use gmvm::value::Value;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

static ALLOCATED: AtomicUsize = AtomicUsize::new(0);

struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATED.fetch_add(layout.size(), Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATED.fetch_add(new_size.saturating_sub(layout.size()), Ordering::Relaxed);
        System.realloc(ptr, layout, new_size)
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

const NAMES: [&str; 12] = [
    "hp",
    "maxhp",
    "mp",
    "maxmp",
    "LEVEL",
    "EXP",
    "spdb",
    "haste",
    "AP",
    "avoid",
    "Invincible",
    "direction",
];

fn vars() -> Vars {
    let mut vars = Vars::new();
    for (i, name) in NAMES.iter().enumerate() {
        vars.insert((*name).to_string(), Value::Real(i as f64));
    }
    vars
}

fn main() {
    const OPS: usize = 1_000_000;
    let mut vars = vars();

    // The old read: build the key, then look it up.
    let mut sink = 0.0f64;
    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    for i in 0..OPS {
        let name = NAMES[i % NAMES.len()];
        let key = name.to_string();
        if let Some(Value::Real(v)) = vars.get(&key) {
            sink += *v;
        }
    }
    let old_read = start.elapsed();
    let old_read_bytes = ALLOCATED.swap(0, Ordering::Relaxed);

    // The new read: the name is borrowed.
    let start = Instant::now();
    for i in 0..OPS {
        let name = NAMES[i % NAMES.len()];
        if let Some(Value::Real(v)) = vars.get(name) {
            sink += *v;
        }
    }
    let new_read = start.elapsed();
    let new_read_bytes = ALLOCATED.swap(0, Ordering::Relaxed);

    // The old write: a fresh key String per assignment.
    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    for i in 0..OPS {
        let name = NAMES[i % NAMES.len()];
        vars.insert(name.to_string(), Value::Real(i as f64));
    }
    let old_write = start.elapsed();
    let old_write_bytes = ALLOCATED.swap(0, Ordering::Relaxed);

    // The new write: overwrite the existing entry in place.
    let start = Instant::now();
    for i in 0..OPS {
        let name = NAMES[i % NAMES.len()];
        vars.set(name, Value::Real(i as f64));
    }
    let new_write = start.elapsed();
    let new_write_bytes = ALLOCATED.swap(0, Ordering::Relaxed);

    std::hint::black_box(sink);
    std::hint::black_box(&vars);

    let line = |label: &str,
                old: std::time::Duration,
                old_bytes: usize,
                new: std::time::Duration,
                new_bytes: usize| {
        println!(
            "{label}: old {:.1} ns / {} B -> new {:.1} ns / {} B  ({:.1}% of old time)",
            old.as_secs_f64() * 1e9 / OPS as f64,
            old_bytes / OPS,
            new.as_secs_f64() * 1e9 / OPS as f64,
            new_bytes / OPS,
            100.0 * new.as_secs_f64() / old.as_secs_f64()
        );
    };
    line(
        "user-variable read ",
        old_read,
        old_read_bytes,
        new_read,
        new_read_bytes,
    );
    line(
        "user-variable write",
        old_write,
        old_write_bytes,
        new_write,
        new_write_bytes,
    );
}
