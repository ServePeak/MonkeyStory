//! Event-lookup benchmark: how much work the runtime does before a Step
//! event's actions run, for a room of 600 instances.
//!
//!   cargo run -p gmrt --example bench_events
//!
//! It measures the lookup path only (`action_lists`), not action execution:
//! 600 instance dispatches of the same `(object, 3/0)` event, once through the
//! old deep-cloning resolver and once through `World::action_lists`, which
//! resolves the tree once and shares it.

use gmdata::object::{Action, Event};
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

fn action(index: usize) -> Action {
    Action {
        f04: 1,
        f08: 611,
        f0c: 6,
        bool16: false,
        bool20: false,
        bool24: false,
        invert: false,
        field28: 0,
        name: "action_set_variable".into(),
        code: String::new(),
        field36: 0,
        int_params: Vec::new(),
        field72: u32::MAX,
        relative: false,
        negate: false,
        str_params: vec![format!("variable{index}"), format!("value{index}")],
    }
}

fn build(instances: usize, actions: usize) -> World {
    let mut w = World::default();
    w.objects.push(ObjectDef {
        name: "Actor".into(),
        parent: -1,
        sprite: 0,
        mask: 0,
        depth: 0.0,
        solid: false,
        visible: true,
        persistent: false,
        events: vec![Event {
            group: 3,
            kind: 0,
            actions: (0..actions).map(action).collect(),
        }]
        .into(),
    });
    for _ in 0..instances {
        w.create(0);
    }
    w
}

fn measure(label: &str, runs: usize, mut f: impl FnMut()) {
    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..runs {
        f();
    }
    println!(
        "{label}: {:.1} us total, {:.3} us/dispatch, {}B per dispatch, {}B total",
        start.elapsed().as_secs_f64() * 1e6,
        start.elapsed().as_secs_f64() * 1e6 / runs as f64,
        ALLOCATED.load(Ordering::Relaxed) / runs,
        ALLOCATED.load(Ordering::Relaxed)
    );
}

fn main() {
    let instances: usize = std::env::var("INSTANCES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(600);
    let actions: usize = std::env::var("ACTIONS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(30);
    let w = build(instances, actions);

    measure("deep clone (old path)", instances, || {
        let lists = gmrt::events::action_lists(&w, 0, 3, 0);
        std::hint::black_box(&lists);
    });
    measure("shared cache", instances, || {
        let lists = w.action_lists(0, 3, 0);
        std::hint::black_box(&lists);
    });
    println!(
        "instances={instances} actions_per_list={actions} bytes_per_action={}",
        std::mem::size_of::<Action>()
    );
}
