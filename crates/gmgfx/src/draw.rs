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

/// The debug switches the blitter reads once per call. They used to be read
/// inside the pixel loop, which made every blitted pixel do five environment
/// lookups; that alone was most of the frame time.
#[derive(Clone, Copy)]
struct GfxFlags {
    force_nearest: bool,
    force_linear: bool,
    binary_alpha: bool,
    q565: bool,
    q565r: bool,
}

impl GfxFlags {
    fn read() -> Self {
        GfxFlags {
            force_nearest: std::env::var_os("GFX_NEAREST").is_some(),
            force_linear: std::env::var_os("GFX_FORCE_LINEAR").is_some(),
            binary_alpha: std::env::var_os("GFX_BINARY_ALPHA").is_some(),
            q565: std::env::var_os("GFX_565").is_some(),
            q565r: std::env::var_os("GFX_565R").is_some(),
        }
    }
}

/// The flags are fixed for the life of the process; read them once instead of
/// once per blit.
fn flags() -> GfxFlags {
    static FLAGS: std::sync::OnceLock<GfxFlags> = std::sync::OnceLock::new();
    *FLAGS.get_or_init(GfxFlags::read)
}

/// Composite one source pixel. Kept separate and inlined so the nearest and
/// scaled loops below share exactly the same blending rules.
#[inline(always)]
fn put_pixel(dst: &mut Canvas, x: i64, y: i64, mut src: [u8; 4], blend: Blend, f: GfxFlags) {
    if f.binary_alpha && src[3] != 0 {
        src[3] = 255;
    }
    match blend {
        Blend::Normal => {
            if src[3] == 0 {
                return;
            }
            if src[3] == 255 {
                dst.set(x, y, src);
            } else {
                let d = dst.get(x, y);
                let a = src[3] as u32;
                let ia = 255 - a;
                let mix = |s: u8, d: u8| {
                    let v = ((s as u32 * a + d as u32 * ia) / 255) as u8;
                    if f.q565 {
                        v & 0xF8 | (v >> 5)
                    } else if f.q565r {
                        let t = ((v as u16) + 4) & 0xF8;
                        ((t | (((v >> 5) & 1) as u16)) as u8)
                    } else {
                        v
                    }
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
    let f = flags();
    // Nearest-neighbour at scale 1 (a copy); point-sampled when scaled, which
    // is what the runner's D3D path does for a filtered draw. GFX_NEAREST
    // forces nearest everywhere, for A/B runs.
    let nearest = ((xscale == 1.0 && yscale == 1.0) || f.force_nearest) && !f.force_linear;
    for dy in dy_start..dy_end {
        for dx in dx_start..dx_end {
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
            put_pixel(dst, dx, dy, src, blend, f);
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
    if width == 0 || height == 0 || tex.width == 0 || tex.height == 0 {
        return;
    }
    if !(dest_x.is_finite() && dest_y.is_finite()) {
        return;
    }
    // Blit directly out of the source texture. The old implementation copied
    // every part into a fresh texture first, which allocated and copied each
    // tile of the room every frame; the tiles are the hottest draw call.
    let x0 = dest_x.round() as i64;
    let y0 = dest_y.round() as i64;
    let Some((dx_start, dx_end, dy_start, dy_end)) =
        crate::clip::visible(dst.width, dst.height, x0, y0, width as i64, height as i64)
    else {
        return;
    };
    let f = flags();
    let max_x = tex.width - 1;
    let max_y = tex.height - 1;
    for dy in dy_start..dy_end {
        for dx in dx_start..dx_end {
            let sx = left.saturating_add((dx - x0) as u32).min(max_x);
            let sy = top.saturating_add((dy - y0) as u32).min(max_y);
            put_pixel(dst, dx, dy, tex.pixel(sx, sy), blend, f);
        }
    }
}
