//! Blitting: origin, scale, alpha and the two blend modes the game uses.
//!
//! Nearest-neighbour sampling, because the data is pixel art at integer scales
//! and anything smoother would not match the runner's D3D point filtering.

use crate::canvas::Canvas;
use crate::texture::Texture;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Blend {
    /// Source over destination, using the source alpha.
    Normal,
    /// Channel-wise addition, saturating.
    Add,
}

/// Draw a texture with its top-left at `(dest_x, dest_y)` and the given scale.
pub fn blit(dst: &mut Canvas, tex: &Texture, dest_x: f64, dest_y: f64, xscale: f64, yscale: f64, blend: Blend) {
    if tex.width == 0 || tex.height == 0 || xscale == 0.0 || yscale == 0.0 {
        return;
    }
    if !(dest_x.is_finite() && dest_y.is_finite() && xscale.is_finite() && yscale.is_finite()) {
        return;
    }
    let w = (tex.width as f64 * xscale.abs()).round().max(1.0) as i64;
    let h = (tex.height as f64 * yscale.abs()).round().max(1.0) as i64;
    let x0 = dest_x.round() as i64;
    let y0 = dest_y.round() as i64;
    // Only the part of the destination rectangle that lands on the canvas: a
    // scale the game produced by dividing by an unset variable would otherwise
    // walk for ever.
    let Some((dx_start, dx_end, dy_start, dy_end)) = crate::clip::visible(dst.width, dst.height, x0, y0, w, h) else {
        return;
    };
    for dy in dy_start..dy_end {
        for dx in dx_start..dx_end {
            // Nearest-neighbour at scale 1 (a copy); bilinear when scaled,
            // which is what the runner's D3D path does for a filtered draw.
            // GFX_NEAREST forces nearest everywhere, for A/B runs.
            let nearest = ((xscale == 1.0 && yscale == 1.0) || std::env::var_os("GFX_NEAREST").is_some()) && std::env::var_os("GFX_FORCE_LINEAR").is_none();
            let src = if nearest {
                let tx = (dx - x0).clamp(0, tex.width as i64 - 1) as u32;
                let ty = (dy - y0).clamp(0, tex.height as i64 - 1) as u32;
                tex.pixel(tx, ty)
            } else {
                // D3D8 samples texel centres: ((dst + 0.5) / scale) - 0.5,
                // then POINT-samples (the game never sets the filters, so
                // the defaults hold: D3DTEXF_POINT).
                let u = ((dx - x0) as f64 + 0.5) / w as f64 * tex.width as f64 - 0.5;
                let v = ((dy - y0) as f64 + 0.5) / h as f64 * tex.height as f64 - 0.5;
                let x0t = (u.floor() as i64).clamp(0, tex.width as i64 - 1) as u32;
                let y0t = (v.floor() as i64).clamp(0, tex.height as i64 - 1) as u32;
                tex.pixel(x0t, y0t)
            };
            let mut src = src;
            if std::env::var_os("GFX_BINARY_ALPHA").is_some() && src[3] != 0 {
                src[3] = 255;
            }
            let (x, y) = (dx, dy);
            match blend {
                Blend::Normal => {
                    if src[3] == 0 {
                        continue;
                    }
                    if src[3] == 255 {
                        dst.set(x, y, src);
                    } else {
                        let d = dst.get(x, y);
                        let a = src[3] as u32;
                        let ia = 255 - a;
                        let q565 = std::env::var_os("GFX_565").is_some();
                        let q565r = std::env::var_os("GFX_565R").is_some();
                        let mix = |s: u8, d: u8| {
                            let v = ((s as u32 * a + d as u32 * ia) / 255) as u8;
                            if q565 { v & 0xF8 | (v >> 5) }
                            else if q565r {
                                let t = ((v as u16) + 4) & 0xF8;
                                ((t | (((v >> 5) & 1) as u16)) as u8)
                            }
                            else { v }
                        };
                        dst.set(x, y, [mix(src[0], d[0]), mix(src[1], d[1]), mix(src[2], d[2]), 255]);
                    }
                }
                Blend::Add => {
                    let d = dst.get(x, y);
                    let add = |s: u8, d: u8| s.saturating_add(d);
                    dst.set(x, y, [add(src[0], d[0]), add(src[1], d[1]), add(src[2], d[2]), 255]);
                }
            }
        }
    }
}

/// Draw a sub-rectangle of a texture, as `draw_sprite_part` does.
pub fn blit_part(
    dst: &mut Canvas,
    tex: &Texture,
    left: u32,
    top: u32,
    width: u32,
    height: u32,
    dest_x: f64,
    dest_y: f64,
    blend: Blend,
) {
    if width == 0 || height == 0 {
        return;
    }
    let mut clipped = Texture {
        width,
        height,
        pixels: vec![0; (width as usize) * (height as usize) * 4],
    };
    for y in 0..height {
        for x in 0..width {
            let src = tex.pixel(left + x, top + y);
            let i = ((y * width + x) * 4) as usize;
            clipped.pixels[i..i + 4].copy_from_slice(&src);
        }
    }
    blit(dst, &clipped, dest_x, dest_y, 1.0, 1.0, blend);
}
