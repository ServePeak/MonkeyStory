//! C10 measurement: what materialising every sprite texture costs now that the
//! pixels are shared (C1).
//!
//! `mkboot::textures` builds one `Vec<Texture>` per sprite slot at boot. Since
//! C1 a `Texture` is a 24-byte header over the frame's own `Arc<[u8]>`, so the
//! "121.6 MB materialised" cost is gone and what is left is headers. This
//! builds the whole set (3,274 slots, four frames each, as the shipped data
//! has) against the slots one room can reach, to see what laziness would save.

use gmgfx::texture::{SpriteTable, Texture};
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

const SLOTS: i32 = 3_274;
const FRAMES: usize = 4;
/// A room reaches a few dozen sprite slots: its instances, its object
/// definitions and a handful of GML assignments.
const ROOM_SLOTS: i32 = 60;

fn build(slots: i32, pixels: &Arc<[u8]>) -> (SpriteTable, usize, std::time::Duration) {
    let start = Instant::now();
    ALLOCATED.store(0, Ordering::Relaxed);
    let mut table = SpriteTable::new();
    for slot in 0..slots {
        let frames: Vec<Texture> = (0..FRAMES)
            .map(|_| Texture::raw(32, 32, Arc::clone(pixels)))
            .collect();
        table.insert(slot, frames);
    }
    let elapsed = start.elapsed();
    let bytes = ALLOCATED.swap(0, Ordering::Relaxed);
    (table, bytes, elapsed)
}

fn main() {
    let pixels: Arc<[u8]> = vec![7u8; 32 * 32 * 4].into();

    let (all, all_bytes, all_time) = build(SLOTS, &pixels);
    let (room, room_bytes, room_time) = build(ROOM_SLOTS, &pixels);
    assert_eq!(all.len(), SLOTS as usize);
    assert_eq!(room.len(), ROOM_SLOTS as usize);

    println!(
        "eager boot: {} slots x {} frames -> {} B / {:.1} us",
        SLOTS,
        FRAMES,
        all_bytes,
        all_time.as_secs_f64() * 1e6
    );
    println!(
        "one room:   {} slots        -> {} B / {:.1} us",
        ROOM_SLOTS,
        room_bytes,
        room_time.as_secs_f64() * 1e6
    );
    println!(
        "lazy saving: {} B ({:.3}% of the eager set), {:.1} us of boot",
        all_bytes - room_bytes,
        100.0 * (all_bytes - room_bytes) as f64 / all_bytes as f64,
        (all_time - room_time).as_secs_f64() * 1e6
    );
}
