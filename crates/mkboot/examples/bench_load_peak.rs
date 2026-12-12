//! E4 harness: what the load peak holds.
//!
//! `mkboot::load` parses the payload into a `Stream`, which copies every record
//! out of the payload, and only then decodes it — so the payload, the stream's
//! copies and the decoded game all exist at once. `mkboot::load_game` (what the
//! shells use) walks the payload and decodes each record as it is reached, so
//! the container is never materialised a second time. This measures the live
//! bytes each path adds on top of the payload.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

struct Tracking;

unsafe impl GlobalAlloc for Tracking {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        LIVE.fetch_add(layout.size(), Ordering::Relaxed);
        PEAK.fetch_max(LIVE.load(Ordering::Relaxed), Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        System.dealloc(ptr, layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        LIVE.fetch_add(new_size, Ordering::Relaxed);
        LIVE.fetch_sub(layout.size(), Ordering::Relaxed);
        PEAK.fetch_max(LIVE.load(Ordering::Relaxed), Ordering::Relaxed);
        System.realloc(ptr, layout, new_size)
    }
}

#[global_allocator]
static GLOBAL: Tracking = Tracking;

const SECTIONS: usize = 9;
const RECORDS: usize = 100;
const RECORD_BYTES: usize = 128 * 1024;

/// A decoded stream of the same shape the loader walks: header, one constants
/// entry, nine sections of empty-name records, then the room-order section.
fn payload() -> Vec<u8> {
    fn push_u32(out: &mut Vec<u8>, v: u32) {
        out.extend_from_slice(&v.to_le_bytes());
    }
    let mut out = Vec::new();
    push_u32(&mut out, 0); // filler dword count
    push_u32(&mut out, 0); // zero
    push_u32(&mut out, 7); // word
    out.extend_from_slice(&[0u8; 16]); // serial
                                       // The constants table: a version, a count, then length-prefixed pairs.
    push_u32(&mut out, 0x2BC);
    push_u32(&mut out, 1);
    push_u32(&mut out, 1);
    out.push(b'a');
    push_u32(&mut out, 1);
    out.push(b'1');
    for _ in 0..SECTIONS {
        push_u32(&mut out, 0x2BC);
        push_u32(&mut out, RECORDS as u32);
        for _ in 0..RECORDS {
            push_u32(&mut out, RECORD_BYTES as u32);
            let start = out.len();
            push_u32(&mut out, 0); // the record's leading dword
            push_u32(&mut out, 0); // a zero name length: an empty index slot
            out.resize(start + RECORD_BYTES, 0x5a);
        }
    }
    // A non-version dword ends the section walk (700 is a version code, so the
    // room-order header must not be reachable as the next section).
    push_u32(&mut out, 0xFFFF_FFFF);
    push_u32(&mut out, 700);
    push_u32(&mut out, 2);
    push_u32(&mut out, 0);
    push_u32(&mut out, 1);
    out
}

/// The high-water mark above what was live when the load started.
fn measure(run: impl FnOnce() -> mkboot::Game) -> (usize, usize) {
    let base = LIVE.load(Ordering::Relaxed);
    PEAK.store(base, Ordering::Relaxed);
    let game = run();
    let peak = PEAK.load(Ordering::Relaxed);
    let rooms = game.rooms.len();
    (peak.saturating_sub(base), rooms)
}

fn main() {
    let payload = payload();
    let held = payload.len();

    // The old shape: parse copies every record into a `Stream`, then decode.
    let (parsed, rooms_parsed) = measure(|| {
        let stream = gmdata::stream::parse(&payload).expect("the synthetic stream parses");
        mkboot::game_from_stream(&stream)
    });

    // What the shells do now: decode each record as the walk reaches it.
    let (walked, rooms_walked) =
        measure(|| mkboot::game_from_payload(&payload).expect("the synthetic stream decodes"));
    assert_eq!(
        rooms_parsed, rooms_walked,
        "both paths decode the same rooms"
    );
    assert_eq!(rooms_walked, RECORDS, "one room slot per record");

    println!("payload: {held} B");
    println!("peak over the payload, parsed into a Stream: {parsed} B");
    println!("peak over the payload, walked and decoded:    {walked} B");
    println!(
        "saving: {} B ({:.1}% of the parsed peak)",
        parsed - walked,
        100.0 * (parsed - walked) as f64 / parsed.max(1) as f64
    );
}
