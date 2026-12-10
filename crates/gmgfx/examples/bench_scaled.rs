//! B9: the scaled blit used to divide twice per destination pixel.
//!
//! The baseline below is the old inner loop (texel-centre formula, floor and
//! clamp, one divide per axis per pixel) writing through `Canvas::set`. The
//! new path uses `blit`, which resolves the x mapping once per column. The
//! texture is fully opaque, so both write the same bytes and the outputs are
//! compared before timing.

use gmgfx::canvas::Canvas;
use gmgfx::draw::{blit, Blend};
use gmgfx::texture::Texture;
use std::time::Instant;

fn texture(w: u32, h: u32) -> Texture {
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            pixels.extend_from_slice(&[
                (x * 7) as u8,
                (y * 11) as u8,
                (x ^ y) as u8,
                255,
            ]);
        }
    }
    Texture::raw(w, h, pixels.into())
}

fn old_blit(dst: &mut Canvas, tex: &Texture, dest_x: f64, dest_y: f64, xscale: f64, yscale: f64) {
    let w = (tex.width as f64 * xscale.abs()).round().max(1.0) as i64;
    let h = (tex.height as f64 * yscale.abs()).round().max(1.0) as i64;
    let x0 = dest_x.round() as i64;
    let y0 = dest_y.round() as i64;
    let dx_start = x0.max(0);
    let dx_end = (x0 + w).min(dst.width as i64);
    let dy_start = y0.max(0);
    let dy_end = (y0 + h).min(dst.height as i64);
    for dy in dy_start..dy_end {
        let v = ((dy - y0) as f64 + 0.5) / h as f64 * tex.height as f64 - 0.5;
        let ty = (v.floor() as i64).clamp(0, tex.height as i64 - 1) as u32;
        for dx in dx_start..dx_end {
            let u = ((dx - x0) as f64 + 0.5) / w as f64 * tex.width as f64 - 0.5;
            let tx = (u.floor() as i64).clamp(0, tex.width as i64 - 1) as u32;
            dst.set(dx, dy, tex.pixel(tx, ty));
        }
    }
}

fn run(scale_x: f64, scale_y: f64, runs: u32) {
    let tex = texture(64, 64);
    let mut old = Canvas::new(640, 480);
    let mut new = Canvas::new(640, 480);
    old_blit(&mut old, &tex, 100.0, 60.0, scale_x, scale_y);
    blit(&mut new, &tex, 100.0, 60.0, scale_x, scale_y, Blend::Normal);
    assert_eq!(old, new, "scaled blit changed bytes at {scale_x}x{scale_y}");

    let start = Instant::now();
    for _ in 0..runs {
        old_blit(&mut old, &tex, 100.0, 60.0, scale_x, scale_y);
    }
    let old_ns = start.elapsed().as_nanos() as f64 / runs as f64;
    let start = Instant::now();
    for _ in 0..runs {
        blit(&mut new, &tex, 100.0, 60.0, scale_x, scale_y, Blend::Normal);
    }
    let new_ns = start.elapsed().as_nanos() as f64 / runs as f64;
    let px = ((64.0 * scale_x).round() * (64.0 * scale_y).round()) as f64;
    println!(
        "scale {scale_x}x{scale_y} ({px:.0} px): old {old_ns:.0} ns, new {new_ns:.0} ns, \
         {:.1}% of old ({:.2} → {:.2} ns/px)",
        100.0 * new_ns / old_ns,
        old_ns / px,
        new_ns / px,
    );
}

fn main() {
    run(2.0, 2.0, 4000);
    run(1.37, 1.37, 4000);
    run(3.0, 1.5, 4000);
}
