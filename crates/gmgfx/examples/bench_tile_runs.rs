//! B7: a tiled layer drawn in one pass instead of one `blit` per tile.
//!
//! The baseline is the old layer loop: a `blit` at every tile position. The new
//! path is `blit_tiled`, one clipped pass over the whole grid. Both must write
//! the same canvas, which is asserted before timing.

use gmgfx::canvas::Canvas;
use gmgfx::draw::{blit, blit_tiled, Blend};
use gmgfx::texture::Texture;
use std::sync::Arc;
use std::time::Instant;

fn texture(w: u32, h: u32) -> Texture {
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let a = if (x + y) % 11 == 0 { 0 } else { 255 };
            pixels.extend_from_slice(&[(x * 8) as u8, (y * 8) as u8, 180, a]);
        }
    }
    Texture::raw(w, h, Arc::from(pixels))
}

fn main() {
    const RUNS: usize = 2_000;
    let tex = texture(32, 32);
    let (w, h) = (640u32, 480u32);
    // A tiled layer covers the room plus the extra tile on each edge.
    let cols = ((w / 32) + 1) as i64;
    let rows = ((h / 32) + 1) as i64;

    let mut old_canvas = Canvas::new(w, h);
    let mut new_canvas = Canvas::new(w, h);
    for ty in 0..rows {
        for tx in 0..cols {
            blit(
                &mut old_canvas,
                &tex,
                (tx * 32) as f64,
                (ty * 32) as f64,
                1.0,
                1.0,
                Blend::Normal,
            );
        }
    }
    blit_tiled(
        &mut new_canvas,
        &tex,
        0.0,
        0.0,
        1.0,
        1.0,
        cols,
        rows,
        Blend::Normal,
    );
    assert_eq!(
        old_canvas, new_canvas,
        "the single-pass grid changed the drawn bytes"
    );

    let start = Instant::now();
    for _ in 0..RUNS {
        for ty in 0..rows {
            for tx in 0..cols {
                blit(
                    &mut old_canvas,
                    &tex,
                    (tx * 32) as f64,
                    (ty * 32) as f64,
                    1.0,
                    1.0,
                    Blend::Normal,
                );
            }
        }
    }
    let old_ns = start.elapsed().as_nanos() as f64 / RUNS as f64;

    let start = Instant::now();
    for _ in 0..RUNS {
        blit_tiled(
            &mut new_canvas,
            &tex,
            0.0,
            0.0,
            1.0,
            1.0,
            cols,
            rows,
            Blend::Normal,
        );
    }
    let new_ns = start.elapsed().as_nanos() as f64 / RUNS as f64;

    println!(
        "tiled layer {cols}x{rows} ({} tiles): old {:.1} us, new {:.1} us, \
         {:.1}% of old time ({:.1}% faster)",
        cols * rows,
        old_ns / 1000.0,
        new_ns / 1000.0,
        100.0 * new_ns / old_ns,
        100.0 * (1.0 - new_ns / old_ns),
    );
}
