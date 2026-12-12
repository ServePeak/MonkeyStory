//! E2: a room change's renderer, built fresh vs reused.
//!
//! The baseline is `FrameRenderer::capture`, which also allocates and zeroes a
//! full surface. The new path hands the outgoing canvas to `capture_into`,
//! which only resizes it. A counting allocator reports bytes per room change;
//! the two renderers must agree on size and snapshot first.

use gmgfx::canvas::Canvas;
use gmgfx::renderer::FrameRenderer;
use gmrt::world::World;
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
        System.dealloc(ptr, layout);
    }
}

#[global_allocator]
static A: Counting = Counting;

fn main() {
    const RUNS: usize = 200;
    let world = World::default();

    // Parity: the reused path must produce the same surface size and snapshot.
    let fresh = FrameRenderer::capture(&world, 640, 480);
    let mut reused = FrameRenderer::blank();
    reused.canvas = Canvas::new(640, 480);
    reused.capture_into(&world, 640, 480);
    assert_eq!(
        (
            fresh.canvas.width,
            fresh.canvas.height,
            fresh.canvas.pixels.len()
        ),
        (
            reused.canvas.width,
            reused.canvas.height,
            reused.canvas.pixels.len()
        ),
        "reused canvas differs from a fresh one"
    );
    assert_eq!(fresh.items.len(), reused.items.len(), "snapshot differs");

    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..RUNS {
        std::hint::black_box(FrameRenderer::capture(&world, 640, 480));
    }
    let old_ns = start.elapsed().as_nanos() as f64 / RUNS as f64;
    let old_bytes = ALLOCATED.swap(0, Ordering::Relaxed) as f64 / RUNS as f64;

    let start = Instant::now();
    for _ in 0..RUNS {
        reused.capture_into(&world, 640, 480);
        std::hint::black_box(reused.items.len());
    }
    let new_ns = start.elapsed().as_nanos() as f64 / RUNS as f64;
    let new_bytes = ALLOCATED.load(Ordering::Relaxed) as f64 / RUNS as f64;

    println!(
        "room change, 640x480: old {old_ns:.1} us / {old_bytes:.0} B, \
         new {new_ns:.1} us / {new_bytes:.0} B, {:.1}% of old time",
        100.0 * new_ns / old_ns,
    );
}
