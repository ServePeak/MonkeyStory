//! B6: per-text-op line splitting.
//!
//! The baseline reproduces the old `text_lines` (a `Vec<&str>` per op) and then
//! draws each line with `draw_text`; the new path is `FrameRenderer::op`, whose
//! split is lazy and whose alignment count is arithmetic. Both must produce the
//! same canvas, which is asserted before timing. A counting allocator reports
//! bytes per op so the removed allocation is visible.

use gmgfx::canvas::Canvas;
use gmgfx::renderer::FrameRenderer;
use gmgfx::text::draw_text;
use gmdata::font::Font;
use gmdata::sprite::Bitmap;
use gmrt::draw::Op;
use std::alloc::{GlobalAlloc, Layout, System};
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
}

#[global_allocator]
static A: Counting = Counting;

fn font() -> Font {
    Font {
        name: "Synthetic".into(),
        face: "Arial".into(),
        size: 12,
        bold: 0,
        italic: 0,
        first_char: 0,
        last_char: 255,
        tables: vec![vec![8u32; 256]; 6],
        atlas: Bitmap::raw(16, 16, vec![0u8; 16 * 16 * 4].into()),
    }
}

fn old_lines(text: &str) -> Vec<&str> {
    let bytes = text.as_bytes();
    let mut lines = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' || bytes[i] == b'\n' {
            lines.push(&text[start..i]);
            if bytes[i] == b'\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                i += 1;
            }
            start = i + 1;
        }
        i += 1;
    }
    if start < bytes.len() {
        lines.push(&text[start..]);
    }
    lines
}

fn old_op(canvas: &mut Canvas, f: &Font, text: &str) {
    let rgba = [255, 255, 255, 255];
    let lines = old_lines(text);
    let line_height = gmgfx::text::line_height(f);
    let mut pen_y = 0.0;
    for line in lines {
        draw_text(canvas, f, line, 0.0, pen_y, rgba);
        pen_y += line_height;
    }
}

fn main() {
    const RUNS: usize = 20_000;
    let text = "Score: 12345\nLives: 3\nLevel: 2\nTime 1:23";
    let f = Arc::new(font());
    let op = Op::Text {
        font: 4,
        text: text.into(),
        x: 0.0,
        y: 0.0,
        colour: 0x00FF_FFFF,
        alpha: 1.0,
        halign: 0,
        valign: 0,
    };

    let mut old_canvas = Canvas::new(640, 480);
    let mut new_canvas = Canvas::new(640, 480);
    old_op(&mut old_canvas, &f, text);
    let mut r = FrameRenderer::new(640, 480);
    r.fonts.insert(4, Arc::clone(&f));
    r.op(&op);
    assert_eq!(old_canvas, r.canvas, "lazy split changed the drawn bytes");

    ALLOCATED.store(0, Ordering::Relaxed);
    let start = Instant::now();
    for _ in 0..RUNS {
        old_op(&mut old_canvas, &f, text);
    }
    let old_ns = start.elapsed().as_nanos() as f64 / RUNS as f64;
    let old_bytes = ALLOCATED.swap(0, Ordering::Relaxed) as f64 / RUNS as f64;

    let start = Instant::now();
    for _ in 0..RUNS {
        r.op(&op);
    }
    let new_ns = start.elapsed().as_nanos() as f64 / RUNS as f64;
    let new_bytes = ALLOCATED.load(Ordering::Relaxed) as f64 / RUNS as f64;

    println!(
        "text op ({RUNS} runs): old {old_ns:.0} ns / {old_bytes:.0} B, \
         new {new_ns:.0} ns / {new_bytes:.0} B, {:.1}% of old time",
        100.0 * new_ns / old_ns,
    );
}
