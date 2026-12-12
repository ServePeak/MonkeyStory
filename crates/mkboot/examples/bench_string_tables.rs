//! C8 / E3: sharing per-world tables and borrowing the room's layers.
//!
//! C8: each room's world used to clone the resource map, the sprite and sound
//! slot→name maps and the resolved constants. The old path here clones those
//! maps; the new path hands every world one `Shared` handle (an `Arc`).
//!
//! E3: the desktop shell cloned the room's `Vec<BackgroundLayer>` every frame
//! just to draw it; it now borrows the game's room record.
//!
//!   cargo run -p mkboot --example bench_string_tables --release

use gmdata::room::BackgroundLayer;
use gmrt::world::Shared;
use std::alloc::{GlobalAlloc, Layout, System};
use std::collections::{BTreeMap, HashMap};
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

fn measure(label: &str, runs: usize, mut f: impl FnMut()) {
    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..runs {
        f();
    }
    let us = start.elapsed().as_secs_f64() * 1e6 / runs as f64;
    let bytes = ALLOCATED.swap(0, Ordering::Relaxed) / runs;
    println!("{label}: {us:.3} us per room, {bytes} B per room");
}

fn main() {
    const RESOURCES: usize = 3000;
    const SPRITES: usize = 900;
    const SOUNDS: usize = 200;
    const ROOMS: usize = 5000;

    let resources: HashMap<String, f64> = (0..RESOURCES)
        .map(|i| (format!("resource name {i}"), i as f64))
        .collect();
    let sprite_names: BTreeMap<i32, String> = (0..SPRITES)
        .map(|i| (i as i32, format!("sprite name {i}")))
        .collect();
    let sound_names: BTreeMap<i32, String> = (0..SOUNDS)
        .map(|i| (i as i32, format!("sound name {i}")))
        .collect();
    let constants: HashMap<String, f64> = gmrt::constants::table();

    measure("C8 clone (old path)", ROOMS, || {
        let r = resources.clone();
        let s = sprite_names.clone();
        let n = sound_names.clone();
        let c = constants.clone();
        std::hint::black_box((r.len(), s.len(), n.len(), c.len()));
    });

    let shared_resources = Arc::new(resources);
    let shared_sprites = Arc::new(sprite_names);
    let shared_sounds = Arc::new(sound_names);
    let shared_constants = Arc::new(constants);
    measure("C8 shared (new path)", ROOMS, || {
        let r: Shared<HashMap<String, f64>> = Shared::shared(Arc::clone(&shared_resources));
        let s: Shared<BTreeMap<i32, String>> = Shared::shared(Arc::clone(&shared_sprites));
        let n: Shared<BTreeMap<i32, String>> = Shared::shared(Arc::clone(&shared_sounds));
        let c: Shared<HashMap<String, f64>> = Shared::shared(Arc::clone(&shared_constants));
        std::hint::black_box((r.len(), s.len(), n.len(), c.len()));
    });

    // Copy-on-write: a world adding a resource does not edit the game's table.
    let mut local = Shared::shared(Arc::clone(&shared_resources));
    local.insert("room-local".into(), 1.0);
    assert_eq!(local.len(), RESOURCES + 1, "the write lands locally");
    assert_eq!(
        shared_resources.len(),
        RESOURCES,
        "the game table is untouched"
    );

    let layer = BackgroundLayer {
        enabled: true,
        foreground: false,
        background: 3,
        x: 0,
        y: 0,
        tile_h: true,
        tile_v: true,
        hspeed: 2,
        vspeed: 0,
        stretch: false,
    };
    let layers = vec![layer; 3];
    measure("E3 layer clone (old path)", 60_000, || {
        std::hint::black_box(layers.clone().len());
    });
    measure("E3 borrowed (new path)", 60_000, || {
        std::hint::black_box(layers.len());
    });
    println!(
        "copy-on-write verified; 3 layers = {} B per frame",
        std::mem::size_of::<BackgroundLayer>() * 3
    );
}
