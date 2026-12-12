//! Pass-21 A/B for `blit_part` (room tiles): a mostly-opaque 32x32 tile over
//! a 1300x550 canvas at the cage's tile count, plus a mixed-alpha variant.
//! Prints the canvas fingerprint so a change can be checked byte-for-byte
//! across the run-copy change (run before/after), and min-of-3 timing.

use gmgfx::canvas::Canvas;
use gmgfx::draw::{blit_part, Blend};
use gmgfx::texture::Texture;
use std::sync::Arc;
use std::time::Instant;

fn texture(w: u32, h: u32, mixed: bool) -> Texture {
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            // Mostly opaque with a transparent diagonal and a partial band,
            // like a real tile sheet edge.
            let a = if (x + y) % 11 == 0 {
                0
            } else if mixed && y % 7 == 0 {
                128
            } else {
                255
            };
            pixels.extend_from_slice(&[(x * 8) as u8, (y * 8) as u8, 180, a]);
        }
    }
    Texture::raw(w, h, Arc::from(pixels))
}

fn draw_grid(canvas: &mut Canvas, tex: &Texture) {
    // 41x18 tiles of 32px cover 1312x576: the cage's 123 room tiles plus
    // overdraw is a fair proxy; use 738 blits to stress the path.
    for ty in 0..18i64 {
        for tx in 0..41i64 {
            blit_part(
                canvas,
                tex,
                0,
                0,
                32,
                32,
                (tx * 32) as f64,
                (ty * 32) as f64,
                Blend::Normal,
            );
        }
    }
}

fn bench(label: &str, tex: &Texture, mixed: bool) {
    let mut canvas = Canvas::new(1300, 550);
    draw_grid(&mut canvas, tex);
    let fp = canvas.fingerprint();
    let mut best = f64::INFINITY;
    for _ in 0..3 {
        let t0 = Instant::now();
        for _ in 0..200 {
            draw_grid(&mut canvas, tex);
        }
        let us = t0.elapsed().as_secs_f64() * 1e6 / 200.0;
        best = best.min(us);
    }
    println!("{label}: {best:.1} us/grid (min of 3x200) fingerprint={fp:#018x}");
    let _ = mixed;
}

fn main() {
    bench("opaque-ish tile grid", &texture(32, 32, false), false);
    bench("mixed-alpha tile grid", &texture(32, 32, true), true);
    // A sub-rect part (bars/ghosts use blit_part_ext; draw_sprite_part uses
    // this shape): left/top offset partway, odd dest, clipped at edges.
    let tex = texture(48, 40, true);
    let mut canvas = Canvas::new(640, 480);
    let mut best = f64::INFINITY;
    for _ in 0..3 {
        canvas.fill_gm_colour(0x102030 >> 8);
        let t0 = Instant::now();
        for _ in 0..2000 {
            for ty in 0..15i64 {
                for tx in 0..21i64 {
                    blit_part(
                        &mut canvas,
                        &tex,
                        7,
                        5,
                        33,
                        29,
                        (tx * 32 - 3) as f64,
                        (ty * 32 - 2) as f64,
                        Blend::Normal,
                    );
                }
            }
        }
        best = best.min(t0.elapsed().as_secs_f64() * 1e6 / 2000.0);
    }
    println!(
        "offset part grid: {best:.1} us/grid (min of 3x2000) fingerprint={:#018x}",
        canvas.fingerprint()
    );
}
