//! A2/A3/A4/A7 sizing harness: what the presenter's per-frame CPU work costs
//! before any host upload.
//!
//! Both shells convert the BGRA canvas into the surface's 0RGB `u32` words with
//! one pass per present, and `Canvas::fingerprint` is the cheap "did anything
//! change" test A3 would need. Neither can be skipped on this container (there
//! is no window), but their cost per 640×480 frame bounds what A2/A3/A4/A7 can
//! win.

use gmgfx::canvas::Canvas;
use std::time::Instant;

fn main() {
    let (w, h) = (640u32, 480u32);
    let mut canvas = Canvas::new(w, h);
    // A plausible room: a vertical gradient with a few blocks over it.
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let v = (y * 255 / h) as u8;
            canvas.pixels[i] = v;
            canvas.pixels[i + 1] = v / 2;
            canvas.pixels[i + 2] = (x * 255 / w) as u8;
            canvas.pixels[i + 3] = 255;
        }
    }

    const ITERS: usize = 1_000;
    let surface_bytes = (w * h * 4) as f64;

    // The change test A3 needs before it may skip an upload.
    let start = Instant::now();
    let mut last = 0u64;
    for _ in 0..ITERS {
        last = std::hint::black_box(canvas.fingerprint());
    }
    let hash = start.elapsed();
    std::hint::black_box(last);

    // The BGRA -> 0RGB pass both shells run per present (A4/A7 remove it).
    let mut buffer = vec![0u32; (w * h) as usize];
    let start = Instant::now();
    for _ in 0..ITERS {
        for (slot, px) in buffer.iter_mut().zip(canvas.pixels.chunks_exact(4)) {
            let b = px[0] as u32;
            let g = px[1] as u32;
            let r = px[2] as u32;
            *slot = (r << 16) | (g << 8) | b;
        }
    }
    let convert = start.elapsed();
    std::hint::black_box(&buffer);

    // A4 sizing: can the pass be made cheaper without changing the canvas?
    // A canvas word is `b | g<<8 | r<<16 | a<<24`, so the 0RGB target is that
    // word masked to its low three bytes — the same pixels with no per-channel
    // shifts. If this is not faster, the pass is bandwidth-bound and can only
    // be removed (A4), not tuned.
    let start = Instant::now();
    for _ in 0..ITERS {
        for (slot, px) in buffer.iter_mut().zip(canvas.pixels.chunks_exact(4)) {
            *slot = u32::from_ne_bytes([px[0], px[1], px[2], px[3]]) & 0x00FF_FFFF;
        }
    }
    let masked = start.elapsed();
    std::hint::black_box(&buffer);

    let per = |d: std::time::Duration| d.as_secs_f64() * 1e6 / ITERS as f64;
    println!(
        "surface {:.0}×{:.0}: {:.0} B/present",
        w as f64, h as f64, surface_bytes
    );
    println!(
        "fingerprint 640x480: {:.1} µs/frame, {:.0} MB/s ({:.1}% of a present's bytes)",
        per(hash),
        surface_bytes * ITERS as f64 / hash.as_secs_f64() / 1e6,
        100.0
    );
    println!(
        "BGRA -> 0RGB 640x480 (byte-wise): {:.1} µs/frame, {:.0} MB/s",
        per(convert),
        surface_bytes * ITERS as f64 / convert.as_secs_f64() / 1e6
    );
    println!(
        "BGRA -> 0RGB 640x480 (word mask): {:.1} µs/frame, {:.0} MB/s ({:+.1}% vs byte-wise)",
        per(masked),
        surface_bytes * ITERS as f64 / masked.as_secs_f64() / 1e6,
        (masked.as_secs_f64() / convert.as_secs_f64() - 1.0) * 100.0
    );
}
