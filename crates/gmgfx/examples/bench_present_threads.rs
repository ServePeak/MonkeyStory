//! A/B probe for the parallel BGRA -> 0RGB present conversion.
//!
//! The shipped conversion is one `chunks_exact(4)` walk (see
//! `bench_present`). This probe times that walk against the same walk split
//! into row bands across `std::thread::scope` workers, at title (640x480)
//! and cage (1300x550) sizes, and checks the outputs are byte-identical.
//! Bands are disjoint slices, so the result cannot depend on scheduling.
//!
//! Run (release, this VM is heavily throttled so use ratios only):
//!   cargo run --release -p gmgfx --example bench_present_threads

use std::thread;
use std::time::Instant;

fn convert_serial(canvas: &[u8], out: &mut [u32]) {
    for (slot, px) in out.iter_mut().zip(canvas.chunks_exact(4)) {
        let b = px[0] as u32;
        let g = px[1] as u32;
        let r = px[2] as u32;
        *slot = (r << 16) | (g << 8) | b;
    }
}

fn convert_parallel(canvas: &[u8], out: &mut [u32], width: usize, threads: usize) {
    let _ = threads;
    // Persistent rayon pool: no per-frame spawn cost. Band width is a fixed
    // row count so many frames can share one task split.
    use rayon::prelude::*;
    let row_px = width.max(1);
    out.par_chunks_mut(row_px * 32)
        .zip(canvas.par_chunks(width.max(1) * 4 * 32))
        .for_each(|(o, c)| convert_serial(c, o));
}

fn bench(label: &str, w: usize, h: usize, iters: usize) {
    let npix = w * h;
    let mut canvas = vec![0u8; npix * 4];
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) * 4;
            canvas[i] = (x & 0xFF) as u8;
            canvas[i + 1] = (y & 0xFF) as u8;
            canvas[i + 2] = ((x + y) & 0xFF) as u8;
            canvas[i + 3] = 255;
        }
    }
    let mut serial = vec![0u32; npix];
    let mut parallel = vec![0u32; npix];
    convert_serial(&canvas, &mut serial);
    let cores = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    convert_parallel(&canvas, &mut parallel, w, cores);
    assert_eq!(
        serial, parallel,
        "{label}: parallel output differs from serial"
    );

    let t0 = Instant::now();
    for _ in 0..iters {
        convert_serial(&canvas, &mut serial);
    }
    let t_serial = t0.elapsed();
    std::hint::black_box(&serial);

    let t0 = Instant::now();
    for _ in 0..iters {
        convert_parallel(&canvas, &mut parallel, w, cores);
    }
    let t_parallel = t0.elapsed();
    std::hint::black_box(&parallel);

    let per = |d: std::time::Duration| d.as_secs_f64() * 1e6 / iters as f64;
    println!(
        "{label} {w}x{h}: serial {:.1} us, parallel({cores} threads) {:.1} us ({:.2}x, {:+.1}%)",
        per(t_serial),
        per(t_parallel),
        t_serial.as_secs_f64() / t_parallel.as_secs_f64(),
        (t_parallel.as_secs_f64() / t_serial.as_secs_f64() - 1.0) * 100.0,
    );
}

fn main() {
    bench("title", 640, 480, 200);
    bench("cage", 1300, 550, 200);
}
