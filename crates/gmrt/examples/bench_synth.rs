//! Synthetic frame benchmark: no game data needed. Builds a room-shaped world
//! with 600 instances and measures the frame spine, its allocation volume and
//! the per-frame box/cache work.
//!
//!   cargo run -p gmrt --example bench_synth
//!
//! The numbers are a lower bound on a real room (no events, no draw ops beyond
//! the implicit sprite), which is what makes them reproducible here.

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
use gmrt::world::{ObjectDef, SpriteInfo, World};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

struct Counting;

static ALLOCATED: AtomicUsize = AtomicUsize::new(0);
/// Allocation-count histogram by 16-byte size bucket, filled only during the
/// one frame selected with `SIZES=1`. Diagnostics for finding the remaining
/// per-instance allocations, not part of the normal benchmark.
static SIZES: [AtomicUsize; 257] = [const { AtomicUsize::new(0) }; 257];
static TRACKING: AtomicUsize = AtomicUsize::new(0);

fn track(size: usize) {
    if TRACKING.load(Ordering::Relaxed) == 0 {
        return;
    }
    // Small allocations by 16-byte bucket; large ones by KiB so a 62 KB
    // vector growth is distinguishable from a 600-byte one.
    let bucket = if size < 1024 {
        size / 16
    } else {
        64 + (size / 1024).min(192)
    };
    SIZES[bucket].fetch_add(1, Ordering::Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATED.fetch_add(layout.size(), Ordering::Relaxed);
        track(layout.size());
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if new_size > layout.size() {
            ALLOCATED.fetch_add(new_size - layout.size(), Ordering::Relaxed);
            track(new_size - layout.size());
        }
        System.realloc(ptr, layout, new_size)
    }
}

#[global_allocator]
static A: Counting = Counting;

fn rss_mb() -> f64 {
    let text = std::fs::read_to_string("/proc/self/statm").unwrap_or_default();
    let pages: f64 = text
        .split_whitespace()
        .nth(1)
        .and_then(|n| n.parse().ok())
        .unwrap_or(0.0);
    pages * 4096.0 / 1e6
}

fn build(instances: usize) -> World {
    let mut w = World::default();
    w.objects.push(ObjectDef {
        name: "Solids".into(),
        parent: -1,
        sprite: 0,
        mask: 0,
        depth: 0.0,
        solid: true,
        visible: true,
        persistent: false,
        events: Vec::new().into(),
    });
    w.sprites.insert(
        0,
        SpriteInfo {
            width: 16.0,
            height: 16.0,
            xorigin: 8.0,
            yorigin: 8.0,
            masks: Vec::new(),
            frames: 8,
        },
    );
    for i in 0..instances {
        let id = w.create(0);
        if let Ok(mut inst) = w.get(id) {
            inst.x = ((i % 40) * 20 + 10) as f64;
            inst.y = ((i / 40) * 20 + 10) as f64;
            inst.xstart = inst.x;
            inst.ystart = inst.y;
            inst.xprevious = inst.x;
            inst.yprevious = inst.y;
            inst.hspeed = if i % 2 == 0 { 1.0 } else { -1.0 };
            inst.depth = (i % 7) as f64 - 3.0;
        }
    }
    w
}

fn main() {
    let instances: usize = std::env::var("INSTANCES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(600);
    let frames: usize = std::env::var("FRAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300);
    let mut w = build(instances);
    let mut renderer = Recording::default();
    let input = Input::empty();

    for _ in 0..10 {
        frame(&mut w, &mut renderer, &input, (640, 480)).unwrap();
    }
    w.purge_dead();
    let rss_before = rss_mb();
    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    let mut per_frame = Vec::with_capacity(frames);
    for _ in 0..frames {
        if std::env::var("CLEAR_RECORDING").is_ok() {
            renderer.instances.clear();
            renderer.alphas.clear();
            renderer.views.clear();
        }
        let before = ALLOCATED.load(Ordering::Relaxed);
        frame(&mut w, &mut renderer, &input, (640, 480)).unwrap();
        per_frame.push(ALLOCATED.load(Ordering::Relaxed) - before);
    }
    let elapsed = start.elapsed();
    let allocated = ALLOCATED.load(Ordering::Relaxed);
    if std::env::var("PER_FRAME").is_ok() {
        let mut sorted = per_frame.clone();
        sorted.sort_unstable();
        println!(
            "per_frame_alloc min={} median={} max={} top={:?}",
            sorted.first().copied().unwrap_or(0),
            sorted.get(sorted.len() / 2).copied().unwrap_or(0),
            sorted.last().copied().unwrap_or(0),
            sorted.iter().rev().take(8).collect::<Vec<_>>()
        );
    }
    println!(
        "frames={frames} instances={} total_ms={:.1} ms_per_frame={:.3} alloc_per_frame={:.0}B rss_delta={:+.1}MB",
        w.count(),
        elapsed.as_secs_f64() * 1000.0,
        elapsed.as_secs_f64() * 1000.0 / frames as f64,
        allocated as f64 / frames as f64,
        rss_mb() - rss_before
    );

    // One `boxes()` rebuild with the cache invalidated: the retained capacity
    // should make this allocation-free.
    w.invalidate_boxes();
    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    let boxes = w.boxes();
    let elapsed = start.elapsed();
    println!(
        "boxes={} rebuild_us={:.1} alloc={}B",
        boxes.len(),
        elapsed.as_secs_f64() * 1e6,
        ALLOCATED.load(Ordering::Relaxed)
    );
    drop(boxes);

    if std::env::var("SIZES").is_ok() {
        for bucket in SIZES.iter() {
            bucket.store(0, Ordering::Relaxed);
        }
        TRACKING.store(1, Ordering::Relaxed);
        frame(&mut w, &mut renderer, &input, (640, 480)).unwrap();
        TRACKING.store(0, Ordering::Relaxed);
        for tracked in 1..=3 {
            if tracked > 1 {
                for bucket in SIZES.iter() {
                    bucket.store(0, Ordering::Relaxed);
                }
                TRACKING.store(1, Ordering::Relaxed);
                frame(&mut w, &mut renderer, &input, (640, 480)).unwrap();
                TRACKING.store(0, Ordering::Relaxed);
            }
            let mut parts = Vec::new();
            for (bucket, count) in SIZES.iter().enumerate() {
                let n = count.load(Ordering::Relaxed);
                if n > 0 {
                    let label = if bucket < 64 {
                        format!("{}B", bucket * 16)
                    } else {
                        format!("{}KB", bucket - 64)
                    };
                    parts.push(format!("{label} x{n}"));
                }
            }
            println!("sizes[{tracked}]: {}", parts.join(", "));
        }
    }

    // One input frame: the edge tables are rebuilt from two sorted slices.
    w.reset_input();
    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    w.set_input(Input {
        keys: vec![37, 38, 39, 65],
        pressed: vec![39],
        mouse: vec![0],
        ..Input::empty()
    });
    let elapsed = start.elapsed();
    println!(
        "set_input_us={:.1} alloc={}B pressed={:?} released={:?}",
        elapsed.as_secs_f64() * 1e6,
        ALLOCATED.load(Ordering::Relaxed),
        w.input.pressed,
        w.input.released
    );
}
