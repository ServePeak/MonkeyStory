//! Synthetic asset benchmark: measures what building the shared texture map
//! allocates, without the shipped executable.
//!
//!   cargo run -p mkboot --example bench_assets

use gmdata::sprite::{Bitmap, Sprite};
use mkboot::Game;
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

fn main() {
    const SPRITES: usize = 200;
    const FRAMES: usize = 4;
    const EDGE: u32 = 64;
    let frame_bytes = (EDGE * EDGE * 4) as usize;
    let mut sprites = Vec::new();
    for i in 0..SPRITES {
        let frames = (0..FRAMES)
            .map(|_| Bitmap::raw(EDGE, EDGE, vec![0u8; frame_bytes].into(),))
            .collect();
        sprites.push(Some(Sprite {
            name: format!("sprite{i}"),
            origin: (0, 0),
            frames,
            transparent: false,
            masks: Vec::new(),
        }));
    }
    let game = Game {
        sounds: Vec::new(),
        sprites,
        backgrounds: Vec::new(),
        scripts: Vec::new(),
        fonts: Vec::new(),
        objects: Vec::new(),
        rooms: Vec::new(),
        game_id: 0,
        room_order: Vec::new(),
        resources: Default::default(),
        constants: Vec::new(),
        collision_table: Default::default(),
        sound_table: Default::default(),
        scripts_cache: Default::default(),
        facing_pairs: Default::default(),
        fonts_cache: Default::default(),
        object_events: Default::default(),
        resource_map: Default::default(),
        sprite_name_map: Default::default(),
        sound_name_map: Default::default(),
        constants_map: Default::default(),
    };
    let pixel_total = SPRITES * FRAMES * frame_bytes;
    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    let textures = mkboot::textures(&game);
    let elapsed = start.elapsed();
    let allocated = ALLOCATED.load(Ordering::Relaxed);
    println!(
        "sprites={SPRITES} frames={FRAMES} source_pixels={:.1}MB build_ms={:.2} allocated={:.2}MB",
        pixel_total as f64 / 1e6,
        elapsed.as_secs_f64() * 1000.0,
        allocated as f64 / 1e6
    );
    assert_eq!(textures.len(), SPRITES);
}
