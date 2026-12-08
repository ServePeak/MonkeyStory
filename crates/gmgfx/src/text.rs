//! Glyph drawing.
//!
//! Settled from `FUN_00518948`, the font builder that writes the six tables:
//!
//! * `+0x1c`   the glyph's x in the atlas
//! * `+0x41c`  the glyph's y in the atlas
//! * `+0x81c`  its width (the builder advances x by width + 1)
//! * `+0xc1c`  its height
//! * `+0x101c` the advance, the sum of the three character-width metrics
//! * `+0x141c` the left bearing (the A metric)
//!
//! `FUN_00518ee4` indexes the advance by character code, clamped to
//! `first_char..last_char`. This module reads the same six tables out of the font
//! record and draws a string with them.

use crate::canvas::Canvas;
use gmdata::font::Font;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Table {
    X = 0,
    Y = 1,
    Width = 2,
    Height = 3,
    Advance = 4,
    Bearing = 5,
}

impl Table {
    pub fn of(font: &Font, which: Table, ch: u8) -> u32 {
        let table = &font.tables[which as usize];
        let idx = (ch as usize).min(table.len().saturating_sub(1));
        table[idx]
    }
}

/// The font's line height — the runner's FUN_00519fbc, which draw_text uses
/// both for the alignment shift and the per-line y advance. The glyph Height
/// table holds the font's height (the same value for every glyph).
pub fn line_height(font: &Font) -> f64 {
    Table::of(font, Table::Height, b'A') as f64
}

/// Draw `text` at `(x, y)` in the font's colour, advancing by each glyph's
/// advance. Returns the pen position after the last glyph.
pub fn draw_text(
    canvas: &mut Canvas,
    font: &Font,
    text: &str,
    x: f64,
    y: f64,
    colour: [u8; 4],
) -> f64 {
    draw_text_opt(canvas, font, text, x, y, colour, true)
}

/// The pen position after `text`, drawing when `ink` is set: a measure pass
/// (`ink = false`) walks the same advances without touching pixels, which is
/// what an aligned draw needs — the runner measures, shifts the origin, and
/// draws ONCE. Drawing twice left ghost glyphs offset by half the width.
pub fn draw_text_opt(
    canvas: &mut Canvas,
    font: &Font,
    text: &str,
    x: f64,
    y: f64,
    colour: [u8; 4],
    ink: bool,
) -> f64 {
    let mut pen = x;
    let atlas = &font.atlas;
    let aw = atlas.width;
    let ah = atlas.height;
    for b in text.bytes() {
        if b == b'\n' || b == b'\r' {
            pen = x;
            continue;
        }
        // FUN_005193a8 draws only codes inside first..last. Out-of-range
        // bytes still advance, by advance[first_char] (FUN_00518ee4).
        let in_range = (b as u32) >= font.first_char && (b as u32) <= font.last_char;
        if !in_range {
            let fallback = Table::of(font, Table::Advance, font.first_char as u8);
            pen += if fallback == 0 { 1.0 } else { fallback as f64 };
            continue;
        }
        // The runner adds the glyph's left bearing (+0x141c) to the pen
        // before drawing; ignoring it shifted every glyph one pixel left.
        let bearing = Table::of(font, Table::Bearing, b) as i64;
        let gx = Table::of(font, Table::X, b);
        let gy = Table::of(font, Table::Y, b);
        let gw = Table::of(font, Table::Width, b);
        // The height is stored per glyph; it is the same value for all of them
        // (the font's height), which the builder writes from one local.
        let gh = Table::of(font, Table::Height, b);
        let adv = Table::of(font, Table::Advance, b);
        if ink {
            // An inked pixel in the atlas is any non-zero coverage byte.
            for py in 0..gh {
                for px in 0..gw {
                    let sx = gx + px;
                    let sy = gy + py;
                    if sx >= aw || sy >= ah {
                        continue;
                    }
                    let i = (sy * aw + sx) as usize;
                    let coverage = atlas.pixels.get(i).copied().unwrap_or(0);
                    if coverage != 0 {
                        // The atlas stores the glyph's coverage, not a yes/no
                        // mask: GDI's antialiased edge pixels carry 15, 29,
                        // 58, ... 255. Drawing every non-zero byte at full
                        // alpha made the 12-pixel Arial look like its bold
                        // face. Scale the requested colour's alpha by the
                        // coverage byte, exactly as the runner's glyph blit
                        // does.
                        let alpha = (colour[3] as u32 * coverage as u32 / 255) as u8;
                        if alpha != 0 {
                            canvas.blend_pixel(
                                pen.round() as i64 + bearing + px as i64,
                                y.round() as i64 + py as i64,
                                [colour[0], colour[1], colour[2], alpha],
                            );
                        }
                    }
                }
            }
        }
        pen += if adv == 0 { (gw + 1) as f64 } else { adv as f64 };
    }
    pen
}

#[cfg(test)]
mod tests {
    use super::*;
    use gmdata::font::Font;
    use gmdata::sprite::Bitmap;

    fn toy() -> Font {
        // A 4x4 atlas where the cell at (0,0) is solid, and a one-glyph table.
        let pixels = vec![255u8; 16];
        let mut tables = vec![vec![0u32; 256]; 6];
        for ch in b'A'..=b'Z' {
            tables[Table::X as usize][ch as usize] = 0;
            tables[Table::Y as usize][ch as usize] = 0;
            tables[Table::Width as usize][ch as usize] = 2;
            tables[Table::Height as usize][ch as usize] = 2;
            tables[Table::Advance as usize][ch as usize] = 3;
        }
        let _ = tables;
        Font {
            name: "toy".into(),
            face: "toy".into(),
            size: 4,
            bold: 0,
            italic: 0,
            first_char: 32,
            last_char: 127,
            tables,
            atlas: Bitmap { width: 4, height: 4, pixels },
        }
    }

    #[test]
    fn the_tables_are_indexed_by_character_code() {
        let f = toy();
        assert_eq!(Table::of(&f, Table::Width, b'A'), 2);
        assert_eq!(Table::of(&f, Table::Advance, b'Z'), 3);
    }

    #[test]
    fn a_translucent_glyph_is_composited_not_written_raw() {
        let f = toy();
        let mut c = Canvas::new(4, 4);
        c.fill_gm_colour(0x000000);
        draw_text(&mut c, &f, "A", 0.0, 0.0, [255, 255, 255, 128]);
        // 128/255 of white over black is 128, not the raw 255 the old
        // canvas.set path stored.
        assert_eq!(c.get(0, 0), [128, 128, 128, 255]);
    }

    #[test]
    fn a_partial_coverage_glyph_keeps_its_partial_alpha() {
        let mut f = toy();
        // The atlas's bytes are coverage, not a boolean: a 128 edge pixel
        // must blend halfway, not become as solid as the glyph's interior.
        for byte in f.atlas.pixels.iter_mut() {
            *byte = 128;
        }
        let mut c = Canvas::new(4, 4);
        c.fill_gm_colour(0x000000);
        draw_text(&mut c, &f, "A", 0.0, 0.0, [255, 255, 255, 255]);
        assert_eq!(c.get(0, 0), [128, 128, 128, 255]);
    }

    #[test]
    fn a_glyph_draws_at_the_pen_and_the_pen_advances() {
        let f = toy();
        let mut c = Canvas::new(16, 8);
        let end = draw_text(&mut c, &f, "AA", 1.0, 1.0, [255, 255, 255, 255]);
        // Each glyph is 2x2 at the pen, with a 3 pixel advance.
        assert_eq!(c.get(1, 1), [255, 255, 255, 255]);
        assert_eq!(c.get(2, 2), [255, 255, 255, 255]);
        assert_eq!(c.get(3, 1), [0, 0, 0, 0]);
        assert_eq!(c.get(4, 1), [255, 255, 255, 255]);
        assert_eq!(end, 7.0, "1 + 3 + 3");
    }
}
