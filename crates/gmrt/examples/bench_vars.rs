//! Synthetic instance-variable benchmark: `BTreeMap<String, Value>` (the old
//! representation) against the sorted `Vars` vector.
//!
//!   cargo run -p gmrt --example bench_vars --release

use gmrt::instance::Vars;
use gmvm::value::Value;
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

struct Counting;

static ALLOCATED: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATED.fetch_add(layout.size(), Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if new_size > layout.size() {
            ALLOCATED.fetch_add(new_size - layout.size(), Ordering::Relaxed);
        }
        System.realloc(ptr, layout, new_size)
    }
}

#[global_allocator]
static A: Counting = Counting;

const NAMES: [&str; 12] = [
    "hp",
    "fakehp",
    "maxhp",
    "target_id",
    "state",
    "Invincible",
    "avoid",
    "damagetaken",
    "xper",
    "yper",
    "AP",
    "spdb",
];

fn names() -> Vec<String> {
    NAMES.iter().map(|n| n.to_string()).collect()
}

fn main() {
    let instances: usize = std::env::var("INSTANCES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5_000);
    let lookups: usize = std::env::var("LOOKUPS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(100_000);

    let keys = names();
    let mut map: Vec<BTreeMap<String, Value>> = Vec::with_capacity(instances);
    let mut vars: Vec<Vars> = Vec::with_capacity(instances);

    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..instances {
        let mut m = BTreeMap::new();
        for (i, k) in keys.iter().enumerate() {
            m.insert(k.clone(), Value::Real(i as f64));
        }
        map.push(m);
    }
    let map_build = start.elapsed();

    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..instances {
        let mut v = Vars::new();
        for (i, k) in keys.iter().enumerate() {
            v.insert(k.clone(), Value::Real(i as f64));
        }
        vars.push(v);
    }
    let vars_build = start.elapsed();
    let vars_bytes = ALLOCATED.load(Ordering::Relaxed);

    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    let map_clone: Vec<_> = map.iter().cloned().collect();
    let map_clone_time = start.elapsed();
    let map_clone_bytes = ALLOCATED.load(Ordering::Relaxed);

    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    let vars_clone: Vec<_> = vars.iter().cloned().collect();
    let vars_clone_time = start.elapsed();
    let clone_bytes = ALLOCATED.load(Ordering::Relaxed);

    let mut acc = 0.0;
    let start = Instant::now();
    for i in 0..lookups {
        let m = &map[i % instances];
        if let Some(Value::Real(v)) = m.get("target_id") {
            acc += *v;
        }
    }
    let map_get = start.elapsed();

    let start = Instant::now();
    for i in 0..lookups {
        let v = &vars[i % instances];
        if let Some(Value::Real(v)) = v.get("target_id") {
            acc += *v;
        }
    }
    let vars_get = start.elapsed();
    std::hint::black_box((&map_clone, &vars_clone, acc));

    println!(
        "{} instances x {} vars\n\
         build: BTreeMap {:.1} us | Vars {:.1} us ({:.1}%), {} B\n\
         clone: BTreeMap {:.1} us / {} B | Vars {:.1} us / {} B\n\
         {} gets: BTreeMap {:.1} us | Vars {:.1} us ({:.1}%)",
        instances,
        keys.len(),
        map_build.as_secs_f64() * 1e6,
        vars_build.as_secs_f64() * 1e6,
        100.0 * vars_build.as_secs_f64() / map_build.as_secs_f64(),
        vars_bytes,
        map_clone_time.as_secs_f64() * 1e6,
        map_clone_bytes,
        vars_clone_time.as_secs_f64() * 1e6,
        clone_bytes,
        lookups,
        map_get.as_secs_f64() * 1e6,
        vars_get.as_secs_f64() * 1e6,
        100.0 * vars_get.as_secs_f64() / map_get.as_secs_f64(),
    );
}
