//! Blitting: origin, scale, alpha and the two blend modes the game uses.
//!
//! Nearest-neighbour sampling, because the data is pixel art at integer scales
//! and anything smoother would not match the runner's D3D point filtering.

use crate::canvas::Canvas;
use crate::texture::Texture;

/// GM stores colours as 0x00BBGGRR (`c_red` is 255); the canvas is BGRA.
fn bgr_to_bgra(colour: u32, alpha: f64) -> [u8; 4] {
    let r = (colour & 0xFF) as u8;
    let g = ((colour >> 8) & 0xFF) as u8;
    let b = ((colour >> 16) & 0xFF) as u8;
    [b, g, r, (alpha.clamp(0.0, 1.0) * 255.0) as u8]
}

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
                    let v = crate::canvas::div255(s as u32 * a + d as u32 * ia) as u8;
                    if f.q565 {
                        v & 0xF8 | (v >> 5)
                    } else if f.q565r {
                        let t = ((v as u16) + 4) & 0xF8;
                        (t | (((v >> 5) & 1) as u16)) as u8
                    } else {
                        v
                    }
                };
                dst.set(
                    x,
                    y,
                    [mix(src[0], d[0]), mix(src[1], d[1]), mix(src[2], d[2]), 255],
                );
            }
        }
        Blend::Add => {
            let d = dst.get(x, y);
            let add = |s: u8, d: u8| s.saturating_add(d);
            dst.set(
                x,
                y,
                [add(src[0], d[0]), add(src[1], d[1]), add(src[2], d[2]), 255],
            );
        }
    }
}

thread_local! {
    /// B9: destination column → source texel for the scaled paths. The mapping
    /// depends only on x, so the per-pixel division happens once per column
    /// per blit instead of once per pixel. The buffer is reused, so a frame of
    /// scaled sprites allocates nothing extra.
    static COLUMNS: std::cell::RefCell<Vec<u32>> = const { std::cell::RefCell::new(Vec::new()) };
    /// Palette-expanded source row for compact textures, reused across rows
    /// and blits (the same trick as `COLUMNS`).
    static ROWBUF: std::cell::RefCell<Vec<u8>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Run `body` over one source row of `tex` at full-frame row `y`, as RGBA
/// bytes plus the full-frame x of the row's first pixel (the crop origin
/// for compact storage, 0 for raw). Rows outside a compact frame's cropped
/// rect arrive empty (every pixel transparent). The old dense paths read
/// `tex.pixels[...]` directly; this is that read, storage-aware.
fn with_tex_row<R>(tex: &Texture, y: u32, body: impl FnOnce(&[u8], u32) -> R) -> R {
    use gmdata::sprite::PixelStorage;
    match tex.resolved_storage() {
        PixelStorage::Raw(p) => {
            let stride = tex.width as usize * 4;
            let at = y as usize * stride;
            if stride > 0 && at + stride <= p.len() {
                body(&p[at..at + stride], 0)
            } else {
                body(&[], 0)
            }
        }
        PixelStorage::Compact(c) => {
            let row = y.checked_sub(c.origin.1).filter(|&r| r < c.height);
            match row {
                None => body(&[], 0),
                Some(r) => match &c.palette {
                    None => {
                        let cw = c.width as usize;
                        let at = r as usize * cw * 4;
                        let end = (at + cw * 4).min(c.indices.len());
                        if at <= end {
                            body(&c.indices[at..end], c.origin.0)
                        } else {
                            body(&[], 0)
                        }
                    }
                    Some(_) => ROWBUF.with(|cell| {
                        let mut buf = cell.borrow_mut();
                        buf.clear();
                        buf.extend_from_slice(&c.row_rgba(r as usize).unwrap_or_default());
                        body(&buf, c.origin.0)
                    }),
                },
            }
        }
        PixelStorage::Lazy(_) => body(&[], 0),
    }
}

/// Alpha of full-frame texel `tx` in a row from [`with_tex_row`]; 0 outside
/// the stored rect.
#[inline(always)]
fn row_alpha(row: &[u8], xoff: u32, tx: u32) -> u8 {
    match tx.checked_sub(xoff) {
        Some(c) => row.get(c as usize * 4 + 3).copied().unwrap_or(0),
        None => 0,
    }
}

/// The RGBA quad of full-frame texel `tx` in a row from [`with_tex_row`].
#[inline(always)]
fn row_pixel(row: &[u8], xoff: u32, tx: u32) -> [u8; 4] {
    match tx.checked_sub(xoff) {
        Some(c) => {
            let at = c as usize * 4;
            match row.get(at..at + 4) {
                Some(p) => [p[0], p[1], p[2], p[3]],
                None => [0, 0, 0, 0],
            }
        }
        None => [0, 0, 0, 0],
    }
}

/// Whether `tex` can serve every row through [`with_tex_row`] densely:
/// raw storage with a full rect, or any compact storage (rows outside the
/// crop are empty rows, which the dense loops already read as transparent).
fn tex_dense(tex: &Texture) -> bool {
    use gmdata::sprite::PixelStorage;
    match tex.resolved_storage() {
        PixelStorage::Raw(p) => p.len() >= tex.width as usize * tex.height as usize * 4,
        PixelStorage::Compact(_) => true,
        PixelStorage::Lazy(_) => false,
    }
}

/// Fill the reusable column table with `map(dx)` for `dx_start..dx_end`, then
/// run `body` with it.
fn with_columns<R>(
    dx_start: i64,
    dx_end: i64,
    map: impl Fn(i64) -> u32,
    body: impl FnOnce(&[u32]) -> R,
) -> R {
    COLUMNS.with(|cell| {
        let mut cols = cell.borrow_mut();
        cols.clear();
        cols.extend((dx_start..dx_end).map(map));
        body(&cols)
    })
}

/// Draw a texture with its top-left at `(dest_x, dest_y)` and the given scale.
pub fn blit(
    dst: &mut Canvas,
    tex: &Texture,
    dest_x: f64,
    dest_y: f64,
    xscale: f64,
    yscale: f64,
    blend: Blend,
) {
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
    let Some((dx_start, dx_end, dy_start, dy_end)) =
        crate::clip::visible(dst.width, dst.height, x0, y0, w, h)
    else {
        return;
    };
    let f = flags();
    // Nearest-neighbour at scale 1 (a copy); point-sampled when scaled, which
    // is what the runner's D3D path does for a filtered draw. GFX_NEAREST
    // forces nearest everywhere, for A/B runs.
    let nearest = ((xscale == 1.0 && yscale == 1.0) || f.force_nearest) && !f.force_linear;
    if nearest {
        // Row at a time: the source row is fixed for the destination row, so
        // the bounds checks and the `pixel()` length test leave the loop.
        let tw = tex.width as i64;
        let th = tex.height as i64;
        let dense = tex_dense(tex);
        for dy in dy_start..dy_end {
            let ty = (dy - y0).clamp(0, th - 1) as u32;
            if dense && blend == Blend::Normal {
                with_tex_row(tex, ty, |src_row, xoff| {
                    let dst_base = dy as usize * dst.width as usize * 4;
                    let mut dx = dx_start;
                    while dx < dx_end {
                        let tx = (dx - x0).clamp(0, tw - 1) as u32;
                        let a = row_alpha(src_row, xoff, tx);
                        if a == 255 {
                            // An opaque run under source-over is a copy: the
                            // destination is overwritten, not blended. Stay off
                            // `Blend::Add`, which always reads the destination.
                            let c0 = tx.saturating_sub(xoff) as usize;
                            let mut run = 1usize;
                            while (dx + run as i64) < dx_end {
                                let next = tx + run as u32;
                                if next >= tex.width
                                    || row_alpha(src_row, xoff, next) != 255
                                    || (dx + run as i64 - x0) != next as i64
                                {
                                    break;
                                }
                                run += 1;
                            }
                            let at = dst_base + dx as usize * 4;
                            let s = c0 * 4;
                            if at + run * 4 <= dst.pixels.len() && s + run * 4 <= src_row.len() {
                                dst.pixels[at..at + run * 4]
                                    .copy_from_slice(&src_row[s..s + run * 4]);
                            }
                            dx += run as i64;
                        } else if a == 0 {
                            dx += 1;
                        } else {
                            let src = row_pixel(src_row, xoff, tx);
                            put_pixel(dst, dx, dy, src, blend, f);
                            dx += 1;
                        }
                    }
                });
            } else {
                for dx in dx_start..dx_end {
                    let tx = (dx - x0).clamp(0, tw - 1) as u32;
                    put_pixel(dst, dx, dy, tex.pixel(tx, ty), blend, f);
                }
            }
        }
        return;
    }
    // D3D8 samples texel centres: ((dst + 0.5) / scale) - 0.5, then
    // POINT-samples (the game never sets the filters, so the defaults hold:
    // D3DTEXF_POINT). The x half of that formula is row-independent, so it is
    // resolved once into the column table; the arithmetic per column is the
    // same expression, so the sampled texels are unchanged.
    with_columns(
        dx_start,
        dx_end,
        |dx| {
            let u = ((dx - x0) as f64 + 0.5) / w as f64 * tex.width as f64 - 0.5;
            (u.floor() as i64).clamp(0, tex.width as i64 - 1) as u32
        },
        |cols| {
            // Dense textures (pass 14): the stretched backgrounds and scaled
            // sprites that cover the surface took the per-pixel `put_pixel` +
            // `Canvas::set` round trip — a bounds check and a slice copy per
            // pixel. Under Normal blending an opaque pixel IS that copy and
            // a transparent one is a no-op, so both can write the destination
            // row directly; only partial alpha goes through `put_pixel`,
            // which keeps every flag (`binary_alpha`, the q565 mixes) and the
            // byte-identical result. `Blend::Add` always reads destination,
            // so it stays on `put_pixel` below.
            let dense = blend == Blend::Normal && tex_dense(tex);
            for dy in dy_start..dy_end {
                let v = ((dy - y0) as f64 + 0.5) / h as f64 * tex.height as f64 - 0.5;
                let y0t = (v.floor() as i64).clamp(0, tex.height as i64 - 1) as u32;
                if dense {
                    with_tex_row(tex, y0t, |src_row, xoff| {
                        let dst_base = dy as usize * dst.width as usize * 4;
                        let mut i = 0usize;
                        let span = (dx_end - dx_start) as usize;
                        while i < span {
                            let tx = cols[i];
                            let a = row_alpha(src_row, xoff, tx);
                            if a == 255 {
                                let at = dst_base + (dx_start as usize + i) * 4;
                                let s = tx.saturating_sub(xoff) as usize * 4;
                                if at + 4 <= dst.pixels.len() && s + 4 <= src_row.len() {
                                    dst.pixels[at..at + 4].copy_from_slice(&src_row[s..s + 4]);
                                }
                                i += 1;
                            } else if a == 0 {
                                i += 1;
                            } else {
                                let src = row_pixel(src_row, xoff, tx);
                                put_pixel(dst, dx_start + i as i64, dy, src, blend, f);
                                i += 1;
                            }
                        }
                    });
                } else {
                    for (i, dx) in (dx_start..dx_end).enumerate() {
                        put_pixel(dst, dx, dy, tex.pixel(cols[i], y0t), blend, f);
                    }
                }
            }
        },
    );
}

/// Draw a `cols` by `rows` grid of `tex` starting at `(dest_x, dest_y)` with
/// the given scale, as a tiled background layer does.
///
/// B7: a tiled layer used to call `blit` once per tile, which re-did the clip
/// rectangle and the per-tile set-up for what is one texture at integer steps.
/// At a unit scale the whole grid is now one clipped pass whose source column
/// and row wrap inside the tile, so a 20 by 15 layer pays one clip instead of
/// 300 — the destination bytes are the same ones the per-tile loop wrote.
/// Any other scale falls back to the per-tile calls it replaced.
pub fn blit_tiled(
    dst: &mut Canvas,
    tex: &Texture,
    dest_x: f64,
    dest_y: f64,
    xscale: f64,
    yscale: f64,
    cols: i64,
    rows: i64,
    blend: Blend,
) {
    if tex.width == 0 || tex.height == 0 || cols <= 0 || rows <= 0 {
        return;
    }
    if xscale == 0.0 || yscale == 0.0 {
        return;
    }
    if !(dest_x.is_finite() && dest_y.is_finite() && xscale.is_finite() && yscale.is_finite()) {
        return;
    }
    let w = (tex.width as f64 * xscale.abs()).round().max(1.0) as i64;
    let h = (tex.height as f64 * yscale.abs()).round().max(1.0) as i64;
    let x0 = dest_x.round() as i64;
    let y0 = dest_y.round() as i64;
    let f = flags();
    let nearest = ((xscale == 1.0 && yscale == 1.0) || f.force_nearest) && !f.force_linear;
    let tw = tex.width as i64;
    let th = tex.height as i64;
    if !nearest || w != tw || h != th {
        // The scaled and filtered paths sample with their own formula; keep
        // them per tile so their arithmetic is unchanged.
        for ty in 0..rows {
            for tx in 0..cols {
                blit(
                    dst,
                    tex,
                    (x0 + tx * w) as f64,
                    (y0 + ty * h) as f64,
                    xscale,
                    yscale,
                    blend,
                );
            }
        }
        return;
    }
    let total_w = w.saturating_mul(cols);
    let total_h = h.saturating_mul(rows);
    let Some((dx_start, dx_end, dy_start, dy_end)) =
        crate::clip::visible(dst.width, dst.height, x0, y0, total_w, total_h)
    else {
        return;
    };
    let dense = tex_dense(tex);
    if !(dense && blend == Blend::Normal) {
        // Undersized pixels or colour addition: the general per-pixel rule, as
        // `blit` applies it.
        for dy in dy_start..dy_end {
            let ty = (dy - y0).rem_euclid(h) as u32;
            for dx in dx_start..dx_end {
                let tx = (dx - x0).rem_euclid(w) as u32;
                put_pixel(dst, dx, dy, tex.pixel(tx, ty), blend, f);
            }
        }
        return;
    }
    let wu = w as usize;
    let dx_end = dx_end as usize;
    for dy in dy_start..dy_end {
        let ty = (dy - y0).rem_euclid(h) as u32;
        with_tex_row(tex, ty, |row, xoff| {
            let dst_base = dy as usize * dst.width as usize * 4;
            // Position inside the tile; the grid wrap is this counter reaching the
            // tile's width, so no modulo runs per pixel.
            let mut tx = (dx_start - x0).rem_euclid(w) as usize;
            let mut left = wu - tx;
            let mut dx = dx_start as usize;
            while dx < dx_end {
                let a = row_alpha(row, xoff, tx as u32);
                if a == 255 {
                    // An opaque run under source-over is a copy, up to the tile
                    // edge (where the source wraps) or the clip end.
                    let limit = left.min(dx_end - dx);
                    let mut run = 1usize;
                    while run < limit && row_alpha(row, xoff, (tx + run) as u32) == 255 {
                        run += 1;
                    }
                    let at = dst_base + dx * 4;
                    let s = tx.saturating_sub(xoff as usize) * 4;
                    if at + run * 4 <= dst.pixels.len() && s + run * 4 <= row.len() {
                        dst.pixels[at..at + run * 4].copy_from_slice(&row[s..s + run * 4]);
                    }
                    dx += run;
                    tx += run;
                    left -= run;
                } else if a == 0 {
                    dx += 1;
                    tx += 1;
                    left -= 1;
                } else {
                    let src = row_pixel(row, xoff, tx as u32);
                    put_pixel(dst, dx as i64, dy, src, Blend::Normal, f);
                    dx += 1;
                    tx += 1;
                    left -= 1;
                }
                if left == 0 {
                    tx = 0;
                    left = wu;
                }
            }
        });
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
    let dense = tex_dense(tex);
    for dy in dy_start..dy_end {
        let sy = top.saturating_add((dy - y0) as u32).min(max_y);
        let dst_base = dy as usize * dst.width as usize * 4;
        if dense && blend == Blend::Normal {
            with_tex_row(tex, sy, |row, xoff| {
                // Same opaque-run copy as `blit`'s nearest path (pass 21): a
                // room tile is mostly opaque, and the per-pixel 4-byte copy
                // left the run detection the plain blit already had. A run
                // only extends while the source advances one texel per
                // destination pixel: once `left + (dx - x0)` passes `max_x`
                // the clamp saturates `sx` and pixels repeat instead of
                // advancing, so the sequential check stops the run there.
                let mut dx = dx_start;
                while dx < dx_end {
                    let sx = left.saturating_add((dx - x0) as u32).min(max_x);
                    let a = row_alpha(row, xoff, sx);
                    if a == 255 {
                        let c0 = sx.saturating_sub(xoff) as usize;
                        let mut run = 1usize;
                        while (dx + run as i64) < dx_end {
                            let next_unclamped = left.saturating_add((dx + run as i64 - x0) as u32);
                            if next_unclamped > max_x
                                || next_unclamped != sx + run as u32
                                || row_alpha(row, xoff, next_unclamped) != 255
                            {
                                break;
                            }
                            run += 1;
                        }
                        let s = c0 * 4;
                        let d = dst_base + dx as usize * 4;
                        if d + run * 4 <= dst.pixels.len() && s + run * 4 <= row.len() {
                            dst.pixels[d..d + run * 4].copy_from_slice(&row[s..s + run * 4]);
                        }
                        dx += run as i64;
                        continue;
                    }
                    if a == 0 {
                        dx += 1;
                        continue;
                    }
                    put_pixel(dst, dx, dy, row_pixel(row, xoff, sx), blend, f);
                    dx += 1;
                }
            });
        } else {
            for dx in dx_start..dx_end {
                let sx = left.saturating_add((dx - x0) as u32).min(max_x);
                put_pixel(dst, dx, dy, tex.pixel(sx, sy), blend, f);
            }
        }
    }
}

/// Draw a sub-rectangle of a texture with a colour tint and alpha, without
/// first copying the rectangle into a texture of its own. This is the path the
/// HP/MP/EXP bars and ghost sprites take every frame; `crop` allocated and
/// copied the rectangle before every draw.
#[allow(clippy::too_many_arguments)]
pub fn blit_part_ext(
    dst: &mut Canvas,
    tex: &Texture,
    left: u32,
    top: u32,
    width: u32,
    height: u32,
    dest_x: f64,
    dest_y: f64,
    xscale: f64,
    yscale: f64,
    colour: u32,
    alpha: f64,
) {
    if width == 0 || height == 0 || tex.width == 0 || tex.height == 0 {
        return;
    }
    if !(dest_x.is_finite() && dest_y.is_finite() && xscale.is_finite() && yscale.is_finite()) {
        return;
    }
    if xscale == 0.0 || yscale == 0.0 {
        return;
    }
    let max_x = tex.width - 1;
    let max_y = tex.height - 1;
    let x0 = dest_x.round() as i64;
    let y0 = dest_y.round() as i64;
    let dw = (width as f64 * xscale.abs()).round().max(1.0) as i64;
    let dh = (height as f64 * yscale.abs()).round().max(1.0) as i64;
    let Some((dx_start, dx_end, dy_start, dy_end)) =
        crate::clip::visible(dst.width, dst.height, x0, y0, dw, dh)
    else {
        return;
    };
    let f = flags();
    // `blit_tinted`'s own fast path: an untinted, fully opaque draw is the
    // plain blit. Keep it byte-identical, including the nearest/scaled choice
    // that `blit` makes from the flags and the scale.
    if colour == 0x00FF_FFFF && alpha >= 0.999 {
        let nearest = ((xscale == 1.0 && yscale == 1.0) || f.force_nearest) && !f.force_linear;
        if nearest && xscale == 1.0 && yscale == 1.0 {
            // Scale-1 untinted sub-rect: blit_part's dense path already does
            // this with opaque-run copies instead of per-pixel tex.pixel().
            blit_part(
                dst,
                tex,
                left,
                top,
                width,
                height,
                dest_x,
                dest_y,
                Blend::Normal,
            );
            return;
        }
        if nearest {
            for dy in dy_start..dy_end {
                let ty = (dy - y0).clamp(0, height as i64 - 1) as u32;
                let sy = top.saturating_add(ty).min(max_y);
                for dx in dx_start..dx_end {
                    let tx = (dx - x0).clamp(0, width as i64 - 1) as u32;
                    let sx = left.saturating_add(tx).min(max_x);
                    put_pixel(dst, dx, dy, tex.pixel(sx, sy), Blend::Normal, f);
                }
            }
        } else {
            with_columns(
                dx_start,
                dx_end,
                |dx| {
                    let u = ((dx - x0) as f64 + 0.5) / dw as f64 * width as f64 - 0.5;
                    (u.floor() as i64).clamp(0, width as i64 - 1) as u32
                },
                |cols| {
                    for dy in dy_start..dy_end {
                        let v = ((dy - y0) as f64 + 0.5) / dh as f64 * height as f64 - 0.5;
                        let ty = (v.floor() as i64).clamp(0, height as i64 - 1) as u32;
                        let sy = top.saturating_add(ty).min(max_y);
                        for (i, dx) in (dx_start..dx_end).enumerate() {
                            let sx = left.saturating_add(cols[i]).min(max_x);
                            put_pixel(dst, dx, dy, tex.pixel(sx, sy), Blend::Normal, f);
                        }
                    }
                },
            );
        }
        return;
    }
    let tint = bgr_to_bgra(colour, alpha);
    with_columns(
        dx_start,
        dx_end,
        |dx| (((dx - x0) as f64 / dw as f64) * width as f64) as u32,
        |cols| {
            for dy in dy_start..dy_end {
                let ty = (((dy - y0) as f64 / dh as f64) * height as f64) as u32;
                let sy = top.saturating_add(ty).min(max_y);
                for (i, dx) in (dx_start..dx_end).enumerate() {
                    let sx = left.saturating_add(cols[i]).min(max_x);
                    let p = tex.pixel(sx, sy);
                    if p[3] == 0 {
                        continue;
                    }
                    // Integer composite, exactly as `blit_rotated` does it.
                    // The f64 form it replaces truncates identically:
                    // c*t <= 65025 is exact in f64 and (c*t)/255.0 never
                    // crosses an integer boundary (exhaustive test in
                    // canvas.rs), so div255 is byte-identical and cheaper.
                    let a = crate::canvas::div255(p[3] as u32 * tint[3] as u32) as u8;
                    dst.blend_pixel(
                        dx,
                        dy,
                        [
                            crate::canvas::div255(p[0] as u32 * tint[0] as u32) as u8,
                            crate::canvas::div255(p[1] as u32 * tint[1] as u32) as u8,
                            crate::canvas::div255(p[2] as u32 * tint[2] as u32) as u8,
                            a,
                        ],
                    );
                }
            }
        },
    );
}
