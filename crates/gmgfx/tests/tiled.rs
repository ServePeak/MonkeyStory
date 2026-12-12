//! B7: a tiled layer drawn in one pass must write the same bytes as one
//! `blit` per tile. This pins the parity of the single-pass grid against the
//! per-tile loop it replaced, including partial alpha and clipped edges.

use gmgfx::canvas::Canvas;
use gmgfx::draw::{blit, blit_tiled, Blend};
use gmgfx::texture::Texture;
use std::sync::Arc;

fn texture(w: u32, h: u32) -> Texture {
    let mut pixels = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            // Opaque runs, partial alpha and holes, so the run copy, the blend
            // and the skip branches are all exercised.
            let a = match (x + y) % 5 {
                0 => 0,
                1 | 2 => 128,
                _ => 255,
            };
            pixels.extend_from_slice(&[(x * 8) as u8, (y * 8) as u8, 200, a]);
        }
    }
    Texture::raw(w, h, Arc::from(pixels))
}

#[test]
fn a_tiled_grid_matches_one_blit_per_tile() {
    let tex = texture(8, 8);
    let mut old = Canvas::new(64, 48);
    let mut new = Canvas::new(64, 48);
    let offsets = [
        (0.0, 0.0),
        (-5.0, -7.0),
        (37.5, 21.25),
        (60.0, 40.0),
        (-300.0, 10.0),
    ];
    let grids = [(1i64, 1i64), (4, 3), (9, 7)];
    for &(x, y) in &offsets {
        for &(cols, rows) in &grids {
            old.fill_gm_colour(0x10_20_30);
            new.fill_gm_colour(0x10_20_30);
            for ty in 0..rows {
                for tx in 0..cols {
                    blit(
                        &mut old,
                        &tex,
                        x + (tx * 8) as f64,
                        y + (ty * 8) as f64,
                        1.0,
                        1.0,
                        Blend::Normal,
                    );
                }
            }
            blit_tiled(&mut new, &tex, x, y, 1.0, 1.0, cols, rows, Blend::Normal);
            assert_eq!(old, new, "grid at ({x}, {y}) {cols}x{rows} differs");
        }
    }
}

/// A scaled grid takes the per-tile fallback inside `blit_tiled`; it must still
/// equal the loop it stands in for.
#[test]
fn a_scaled_grid_falls_back_byte_identically() {
    let tex = texture(8, 8);
    let mut old = Canvas::new(64, 48);
    let mut new = Canvas::new(64, 48);
    for ty in 0..4 {
        for tx in 0..6 {
            blit(
                &mut old,
                &tex,
                (tx * 12) as f64,
                (ty * 12) as f64,
                1.5,
                1.5,
                Blend::Normal,
            );
        }
    }
    blit_tiled(&mut new, &tex, 0.0, 0.0, 1.5, 1.5, 6, 4, Blend::Normal);
    assert_eq!(old, new, "scaled grid differs");
}
