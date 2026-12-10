//! B6 (second half): the text builtins' conversion of a GML string.
//!
//! The old path made the string (`str_arg` copies it out of the value) and then
//! handed it to a converter that always allocated a second copy; the new path
//! converts the owned string in place. The baseline below is the old converter;
//! both forms are called the way the builtins call them, with one `to_string()`
//! modelling `str_arg`. A counting allocator reports bytes per call.

use gmrt::builtins::{runner_text, runner_text_owned};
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
}

#[global_allocator]
static A: Counting = Counting;

/// The old conversion: always a fresh `String`.
fn old_runner_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\\' && chars.peek() == Some(&'#') {
            chars.next();
            out.push('#');
        } else if ch == '#' {
            out.push('\n');
        } else {
            out.push(ch);
        }
    }
    out
}

fn main() {
    const RUNS: usize = 100_000;
    let plain = "Score: 1240 GP";
    let wrapped = "Welcome.#Buy AP?";

    for &text in &[plain, wrapped] {
        // Sanity: the new converter must produce the old one's bytes.
        assert_eq!(runner_text_owned(text.to_string()), old_runner_text(text));

        ALLOCATED.store(0, Ordering::Relaxed);
        let start = Instant::now();
        for _ in 0..RUNS {
            std::hint::black_box(old_runner_text(&text.to_string()));
        }
        let old_ns = start.elapsed().as_nanos() as f64 / RUNS as f64;
        let old_bytes = ALLOCATED.swap(0, Ordering::Relaxed) as f64 / RUNS as f64;

        let start = Instant::now();
        for _ in 0..RUNS {
            std::hint::black_box(runner_text_owned(text.to_string()));
        }
        let new_ns = start.elapsed().as_nanos() as f64 / RUNS as f64;
        let new_bytes = ALLOCATED.load(Ordering::Relaxed) as f64 / RUNS as f64;

        println!(
            "{:?}: old {old_ns:.0} ns / {old_bytes:.0} B, new {new_ns:.0} ns / {new_bytes:.0} B, \
             {:.1}% of old time",
            text,
            100.0 * new_ns / old_ns,
        );
    }

    // `runner_text` must still agree with the owned form.
    assert_eq!(runner_text(wrapped), runner_text_owned(wrapped.to_string()));
}
