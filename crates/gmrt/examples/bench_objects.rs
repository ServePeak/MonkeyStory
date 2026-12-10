//! `of_object` benchmark: applies-to lookups for a parent object in a room of
//! 600 instances spread across its children.
//!
//!   cargo run -p gmrt --example bench_objects --release
//!
//! Both paths run in one process on the same world, so old and new see the
//! same machine state. The old path is the code `of_object` used to run: scan
//! every live instance and walk its parent chain. The new path reads the
//! ancestor bucket built when instances were created.

use gmrt::world::{ObjectDef, World};
use std::alloc::{GlobalAlloc, Layout, System};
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

fn def(name: &str, parent: i32) -> ObjectDef {
    ObjectDef {
        name: name.into(),
        parent,
        sprite: 0,
        mask: 0,
        depth: 0.0,
        solid: false,
        visible: true,
        persistent: false,
        events: Vec::new().into(),
    }
}

fn build(instances: usize, children: usize) -> World {
    let mut w = World::default();
    w.objects.push(def("Actor", -1));
    for i in 0..children {
        w.objects.push(def(&format!("Actor{i}"), 0));
    }
    for i in 0..instances {
        w.create(1 + i % children);
    }
    w
}

/// What `of_object` did before the ancestor buckets.
fn old_of_object(w: &World, object: usize) -> Vec<i32> {
    let mut out = Vec::new();
    for inst in w.live() {
        if w.object_matches(inst.object, object as i32) {
            out.push(inst.id);
        }
    }
    out
}

fn measure(label: &str, runs: usize, mut f: impl FnMut() -> usize) {
    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..runs {
        std::hint::black_box(f());
    }
    let us = start.elapsed().as_secs_f64() * 1e6;
    let bytes = ALLOCATED.load(Ordering::Relaxed);
    println!(
        "{label}: {:.1} us total, {:.3} us/lookup, {}B per lookup, hits={}",
        us,
        us / runs as f64,
        bytes / runs,
        std::hint::black_box(f())
    );
}

fn main() {
    let instances: usize = std::env::var("INSTANCES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(600);
    let children: usize = std::env::var("CHILDREN")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(8);
    let runs: usize = std::env::var("RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(instances);
    let w = build(instances, children);

    measure("room scan (old path)", runs, || old_of_object(&w, 0).len());
    measure("ancestor bucket", runs, || w.of_object(0).len());
    measure("child bucket", runs, || w.of_object(1).len());
    println!("instances={instances} children={children} runs={runs}");
}
