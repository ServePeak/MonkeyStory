//! E3 harness: the copy a room record used to cost.
//!
//! `Game.rooms` is `Vec<Option<Arc<Room>>>` now, so a shell, a probe or a room
//! change holds a handle instead of copying the record (the mobile scene used
//! to clone the room's layers on every room change). This clones a room shaped
//! like the cage — 1,800 tiles, two background layers, eight views, a 58-byte
//! creation code and 615 placed instances — against an `Arc` clone.

use gmdata::room::{BackgroundLayer, Instance, Room, Tile, View};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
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

const TILES: usize = 1_800;

fn room() -> Room {
    Room {
        name: "rm_cage".into(),
        caption: "Monkey Cage".into(),
        width: 1_300,
        height: 550,
        speed: 30,
        flag14: false,
        colour: 0xC0C0C0,
        flag1c: true,
        creation_code: "sound_loop(HenesysBGM)".into(),
        backgrounds: (0..2)
            .map(|i| BackgroundLayer {
                enabled: true,
                foreground: i == 1,
                background: 3,
                x: 0,
                y: 0,
                tile_h: true,
                tile_v: false,
                hspeed: 0,
                vspeed: 0,
                stretch: false,
            })
            .collect(),
        views_enabled: false,
        views: (0..8)
            .map(|_| View {
                visible: true,
                xview: 0,
                yview: 0,
                wview: 640,
                hview: 480,
                xport: 0,
                yport: 0,
                wport: 640,
                hport: 480,
                hborder: 32,
                vborder: 32,
                hspeed: -1,
                vspeed: -1,
                object: -1,
            })
            .collect(),
        // The cage's 615 placed instances, as the room record holds them.
        instances: (0..615)
            .map(|i| Instance {
                fields: [i, 0, 0, 0],
                name: String::new(),
            })
            .collect(),
        tiles: (0..TILES)
            .map(|i| Tile([i as u32, 0, 3, 0, 0, 32, 32, 0, 0]))
            .collect(),
    }
}

fn main() {
    let record = room();
    let shared = Arc::new(room());

    const RUNS: usize = 1_000;
    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    let mut kept = 0usize;
    for _ in 0..RUNS {
        let copy = record.clone();
        kept += copy.tiles.len();
    }
    let cloned = start.elapsed();
    let cloned_bytes = ALLOCATED.swap(0, Ordering::Relaxed);

    let start = Instant::now();
    let mut seen = 0usize;
    for _ in 0..RUNS {
        let handle = Arc::clone(&shared);
        seen += handle.tiles.len();
    }
    let shared_time = start.elapsed();
    let shared_bytes = ALLOCATED.swap(0, Ordering::Relaxed);
    assert_eq!(kept, seen, "the same room either way");

    println!(
        "room clone: {:.0} ns / {} B each   Arc clone: {:.0} ns / {} B each",
        cloned.as_secs_f64() * 1e9 / RUNS as f64,
        cloned_bytes / RUNS,
        shared_time.as_secs_f64() * 1e9 / RUNS as f64,
        shared_bytes / RUNS
    );
    println!(
        "per room change: {} B -> {} B ({:.0}% fewer bytes)",
        cloned_bytes / RUNS,
        shared_bytes / RUNS,
        100.0 * (1.0 - shared_bytes as f64 / cloned_bytes.max(1) as f64)
    );
}
