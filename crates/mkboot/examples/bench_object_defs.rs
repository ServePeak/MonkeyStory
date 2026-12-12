//! C4: sharing object event trees between rooms.
//!
//! Every room change used to rebuild 878 `ObjectDef`s, deep-cloning each
//! object's event tree (actions plus their GML strings). The old path here
//! reproduces that (`ObjectDef::from_record` per object); the new path clones
//! pre-shared event trees, as `mkboot::world_with` now does. A counting
//! allocator reports bytes per room build.
//!
//!   cargo run -p mkboot --example bench_object_defs --release

use gmdata::object::{Action, Event, Object};
use gmrt::world::ObjectDef;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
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

fn action(i: usize) -> Action {
    Action {
        f04: 1,
        f08: 713,
        f0c: 7,
        bool16: i % 2 == 0,
        bool20: false,
        bool24: true,
        invert: false,
        field28: 0,
        name: format!("action_{i}"),
        code: String::new(),
        field36: 0,
        int_params: vec![i as u32, 0, 4, 0, 0, 0, 0, 0],
        field72: u32::MAX,
        relative: false,
        negate: false,
        str_params: vec![format!("global.var{i} = self.x + {i};")],
    }
}

fn record(slot: usize, events: usize, actions: usize) -> Object {
    Object {
        name: format!("object {slot}"),
        f04: slot as u32,
        f08: slot % 3 == 0,
        f09: true,
        f0c: slot as i32 - 10,
        f10: slot % 11 == 0,
        f14: u32::MAX,
        f18: u32::MAX,
        events: (0..events)
            .map(|e| Event {
                group: 3,
                kind: e as i32,
                actions: (0..actions).map(action).collect(),
            })
            .collect(),
    }
}

fn measure(label: &str, runs: usize, mut f: impl FnMut() -> usize) {
    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..runs {
        std::hint::black_box(f());
    }
    let us = start.elapsed().as_secs_f64() * 1e6 / runs as f64;
    let bytes = ALLOCATED.swap(0, Ordering::Relaxed) / runs;
    println!("{label}: {us:.1} us per room, {bytes} B per room");
}

fn main() {
    const OBJECTS: usize = 878;
    const ROOMS: usize = 200;
    let records: Vec<Object> = (0..OBJECTS).map(|i| record(i, 12, 6)).collect();

    measure("deep clone (old path)", ROOMS, || {
        let defs: Vec<ObjectDef> = records
            .iter()
            .map(|r| ObjectDef::from_record(r.name.clone(), r, 0.0))
            .collect();
        defs.len()
    });

    // What `Game::object_events` caches once for the whole game.
    let shared: Vec<Arc<Vec<Event>>> = records.iter().map(|r| Arc::new(r.events.clone())).collect();

    measure("shared trees (new path)", ROOMS, || {
        let defs: Vec<ObjectDef> = records
            .iter()
            .zip(shared.iter())
            .map(|(r, e)| ObjectDef::from_shared_events(r.name.clone(), r, Arc::clone(e)))
            .collect();
        assert!(defs.iter().zip(shared.iter()).all(|(d, e)| {
            d.events.as_slice().len() == e.len() && std::ptr::eq(d.events.as_slice(), e.as_slice())
        }));
        defs.len()
    });

    // Copy-on-write still isolates a mutation (tests and authored events).
    let mut a =
        ObjectDef::from_shared_events(records[0].name.clone(), &records[0], Arc::clone(&shared[0]));
    let b =
        ObjectDef::from_shared_events(records[0].name.clone(), &records[0], Arc::clone(&shared[0]));
    a.events.push(Event {
        group: 8,
        kind: 0,
        actions: vec![],
    });
    assert_eq!(a.events.len(), 13, "the write lands on a private copy");
    assert_eq!(b.events.len(), 12, "the other handle is untouched");
    assert_eq!(shared[0].len(), 12, "and the game cache is untouched");
    println!("copy-on-write isolation verified ({OBJECTS} objects, 12 events x 6 actions each)");
}
