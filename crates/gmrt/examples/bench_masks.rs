//! Synthetic sprite-mask clone benchmark: how much a `SpriteInfo` copy costs
//! when a world is built for a room.
//!
//!   cargo run -p gmrt --example bench_masks --release

use gmrt::world::{MaskData, SpriteInfo};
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
    let masks: usize = std::env::var("MASKS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300);
    let edge: usize = std::env::var("EDGE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(64);
    let runs: usize = std::env::var("RUNS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(200);

    let sprite = SpriteInfo {
        width: edge as f64,
        height: edge as f64,
        xorigin: 0.0,
        yorigin: 0.0,
        masks: (0..masks)
            .map(|_| MaskData {
                width: edge,
                height: edge,
                left: 0.0,
                top: 0.0,
                right: edge as f64 - 1.0,
                bottom: edge as f64 - 1.0,
                pixels: vec![1u8; edge * edge].into(),
            })
            .collect(),
        frames: 1,
    };
    let pixel_bytes = masks * edge * edge;

    let mut copies = Vec::with_capacity(runs);
    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..runs {
        copies.push(sprite.clone());
    }
    let elapsed = start.elapsed();
    let allocated = ALLOCATED.load(Ordering::Relaxed);
    std::hint::black_box(&copies);

    // Bit-packed probe against the old one-byte-per-pixel array, on the same
    // pixel pattern (every fourth pixel solid).
    let flat: Vec<u8> = (0..edge * edge).map(|i| (i % 4 == 0) as u8).collect();
    let packed = gmdata::sprite::MaskPixels::from_bytes(&flat);
    let probes = 2_000_000usize;
    let start = Instant::now();
    let mut hits = 0usize;
    for i in 0..probes {
        let at = (i * 37) % flat.len();
        if flat[at] != 0 {
            hits += 1;
        }
    }
    let byte_ns = start.elapsed().as_nanos() as f64 / probes as f64;
    let start = Instant::now();
    let mut bit_hits = 0usize;
    for i in 0..probes {
        let at = (i * 37) % flat.len();
        if packed.has(at) {
            bit_hits += 1;
        }
    }
    let bit_ns = start.elapsed().as_nanos() as f64 / probes as f64;
    assert_eq!(hits, bit_hits);

    println!(
        "clone: {} masks of {}x{} ({} B of mask pixels packed to {} B)\n\
         {} clones: {:.1} us total, {:.3} us/clone, {} B/clone allocated\n\
         probe: byte {} ns | packed {} ns ({:.1}%)",
        masks,
        edge,
        edge,
        pixel_bytes,
        masks * ((edge * edge + 63) / 64) * 8,
        runs,
        elapsed.as_secs_f64() * 1e6,
        elapsed.as_secs_f64() * 1e6 / runs as f64,
        allocated / runs,
        byte_ns,
        bit_ns,
        100.0 * bit_ns / byte_ns,
    );
}
