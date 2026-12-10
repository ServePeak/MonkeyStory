//! D12 harness: what starting a sound copies.
//!
//! `Entry` owned its sample as a `Vec<u8>`, so a play that cloned the entry
//! copied the whole sample, and rodio's `Cursor::new(bytes.to_vec())` copied it
//! again to give the decoder an owning source. The sample is now shared as an
//! `Arc<[u8]>`: a clone is a refcount bump and the decoder reads the table's
//! own bytes.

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

fn measure(name: &str, bytes: usize, plays: usize) {
    let sample: Vec<u8> = vec![0x5a; bytes];
    let sample = Arc::<[u8]>::from(sample);

    // The old path: the entry clone and rodio's cursor each copied the sample.
    let mut copied = 0usize;
    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..plays {
        let owned: Vec<u8> = (*sample).to_vec();
        let cursor = std::io::Cursor::new(owned);
        copied += std::hint::black_box(&cursor).get_ref().len();
    }
    let old = start.elapsed();
    let old_bytes = ALLOCATED.swap(0, Ordering::Relaxed);

    // The new path: a `Cursor<Arc<[u8]>>` over the table's own bytes.
    let mut shared = 0usize;
    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..plays {
        let cursor = std::io::Cursor::new(Arc::clone(&sample));
        shared += std::hint::black_box(&cursor).get_ref().len();
    }
    let new = start.elapsed();
    let new_bytes = ALLOCATED.swap(0, Ordering::Relaxed);
    assert_eq!(copied, shared, "the same bytes reach the decoder");

    println!(
        "{name} ({} B): old {:.0} ns / {} B per play -> new {:.0} ns / {} B  ({:.1}% of old time, {:.0}% fewer bytes)",
        bytes,
        old.as_secs_f64() * 1e9 / plays as f64,
        old_bytes / plays,
        new.as_secs_f64() * 1e9 / plays as f64,
        new_bytes / plays,
        100.0 * new.as_secs_f64() / old.as_secs_f64(),
        100.0 * (1.0 - new_bytes as f64 / old_bytes.max(1) as f64)
    );
}

fn main() {
    // The game's Jump WAV is 5,818 B and its BGM is 1,284,306 B.
    measure("Jump effect", 5_818, 100_000);
    measure("BGM track", 1_284_306, 200);
}
