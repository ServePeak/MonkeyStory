//! Settings paint (0.3.1), shared by the three shells.
//!
//! `gmrt::settings` owns state/geometry/actions (it cannot depend on
//! `gmgfx`); this module owns the pixels. Shells call
//! [`paint_settings`] after the sim frame, exactly like the message
//! box overlay — host paint, never sim ops, so a closed panel leaves
//! frames byte-identical.
//!
//! Style (user-directed 2026-12-15: "follow the exact same button
//! pattern in title screen, don't make up a new style"): the
//! affordance and every panel row are the title screen's own Play
//! button — sprite 27 (`Button` slot 21 at (160,272) in the boot
//! room), blitted unscaled — with the game's own font (slot 0, the
//! shell's message font) in black centred over it. The baked
//! "Play" word is overpainted with the sprite's own green texture
//! sampled from its interior, so the result is the title pattern
//! with our label, not a look-alike. The panel backing is the
//! Credits button's lime texture (sprite 171, object slot 210)
//! tiled unscaled and framed with its edge colour; when a shell has
//! no sprite table (unit tests), a flat fill in the same colours
//! keeps the layout legible.

use crate::canvas::Canvas;
use crate::draw::{blit, Blend};
use crate::texture::SpriteTable;
use gmdata::font::Font;
use gmrt::settings::{button_rect, panel_rect, row_rect, Settings};

/// Title Play button sprite (`Button` object slot 21, `f04` = 27).
pub const TITLE_BUTTON_SPRITE: i32 = 27;
/// Title Credits button sprite (`Creditsbutton` slot 210, `f04` = 171):
/// the lime texture the panel backing tiles.
pub const TITLE_PANEL_SPRITE: i32 = 171;

/// Flat-fallback fills (used only when the shell's sprite table has
/// no title sprites — unit tests): sampled from the sprites above.
const FALLBACK_FILL: [u8; 4] = [49, 196, 49, 255]; // BGRA of sprite 27's common green
const FALLBACK_PANEL: [u8; 4] = [24, 189, 132, 255]; // BGRA of sprite 171's common lime
const BORDER: [u8; 4] = [176, 0, 0, 255]; // BGRA pure blue, sprite 27's border
const BLACK: [u8; 4] = [0, 0, 0, 255];

/// Paint the affordance button (closed) or the panel (open).
/// No-op when disabled — the parity/headless case.
///
/// `textures` is the shell's sprite table (the same one the frame
/// renderer draws from), so the title sprites are the game's own
/// pixels. `None` keeps the layout with flat fallback colours.
pub fn paint_settings(
    canvas: &mut Canvas,
    font: &Font,
    settings: &Settings,
    textures: Option<&SpriteTable>,
) {
    if !settings.enabled {
        return;
    }
    let (w, h) = (canvas.width as f64, canvas.height as f64);
    if settings.open {
        paint_panel(canvas, font, settings, w, h, textures);
    } else {
        let r = button_rect(w, h);
        paint_title_button(canvas, font, textures, r, "Settings");
    }
}

fn paint_panel(
    canvas: &mut Canvas,
    font: &Font,
    settings: &Settings,
    w: f64,
    h: f64,
    textures: Option<&SpriteTable>,
) {
    let panel = panel_rect(w, h);
    // Lime Credits texture, word-free bands only (sprite 171's baked
    // "Credits" occupies rows 7..30; rows 31pc are clean), tiled
    // unscaled under the blue edge.
    paint_panel_backing(canvas, panel, textures);
    stroke_rect(canvas, panel, BORDER);
    // Two-line title strip: "Settings" + the full resolution value
    // (too wide for its 96px button to carry both words).
    let title = gmrt::settings::Rect { h: 18.0, ..panel };
    paint_centered(canvas, font, title, "Settings", BLACK);
    let sub = gmrt::settings::Rect {
        y: panel.y + 18.0,
        h: 18.0,
        ..panel
    };
    paint_centered(
        canvas,
        font,
        sub,
        &format!("Resolution: {}", settings.res_label),
        BLACK,
    );
    for (i, (label, _)) in gmrt::settings::rows(&settings.res_label).iter().enumerate() {
        let row = row_rect(panel, i);
        paint_title_button(canvas, font, textures, row, &label);
    }
}

/// Panel backing: sprite 171's word-free strip (rows 31..40; the
/// baked "Credits" occupies rows 7..30) tiled unscaled. Pixels are
/// written opaque (colours only, alpha forced): the strip sits
/// under the sprite's soft edge, and blending that partial alpha
/// over the game frame bands visibly. Flat lime fallback when the
/// shell has no such sprite (unit tests).
fn paint_panel_backing(
    canvas: &mut Canvas,
    panel: gmrt::settings::Rect,
    textures: Option<&SpriteTable>,
) {
    let tex = textures
        .and_then(|t| t.get(&TITLE_PANEL_SPRITE))
        .and_then(|f| f.first());
    let Some(tex) = tex.filter(|t| t.width >= 16 && t.height > 32) else {
        fill_rect(canvas, panel, FALLBACK_PANEL);
        return;
    };
    let px = tex.pixels();
    // Rows 31..35 are the sprite's opaque interior; 36..39 are its
    // soft bottom edge (partial alpha, dark RGB). Tile 31..35 only,
    // mirror-repeated so no seam shows; alpha forced opaque.
    let strip_y = 31i64;
    let strip_h = ((tex.height as i64 - strip_y).min(5)).max(1);
    let period = strip_h * 2;
    let (x0, y0) = (panel.x as i64, panel.y as i64);
    let (x1, y1) = (x0 + panel.w as i64, y0 + panel.h as i64);
    for y in y0..y1 {
        let ph = (y - y0).rem_euclid(period);
        let off = if ph < strip_h { ph } else { period - 1 - ph };
        let sy = strip_y + off;
        for x in x0..x1 {
            let sx = (x - x0).rem_euclid(tex.width as i64);
            let at = ((sy * tex.width as i64 + sx) * 4) as usize;
            if at + 4 <= px.len() {
                canvas.set(x, y, [px[at], px[at + 1], px[at + 2], 255]);
            }
        }
    }
}

/// One title-pattern button at `r` (96x64): the Play sprite blitted
/// unscaled, its baked word erased with its own texture, our label
/// centred in black in the game's font.
fn paint_title_button(
    canvas: &mut Canvas,
    font: &Font,
    textures: Option<&SpriteTable>,
    r: gmrt::settings::Rect,
    label: &str,
) {
    let tex = textures
        .and_then(|t| t.get(&TITLE_BUTTON_SPRITE))
        .and_then(|f| f.first());
    match tex {
        Some(tex) if tex.width > 0 && tex.height > 0 => {
            blit(canvas, tex, r.x, r.y, 1.0, 1.0, Blend::Normal);
            erase_baked_word(canvas, tex, r);
            stroke_rect(canvas, r, BORDER);
        }
        _ => {
            fill_rect(canvas, r, FALLBACK_FILL);
            stroke_rect(canvas, r, BORDER);
        }
    }
    paint_centered(canvas, font, r, label, BLACK);
}

/// Overpaint sprite 27's baked "Play" with the sprite's own interior
/// texture (rows sampled just under the blue border, repeated), so
/// only green pattern remains under our label. The border is
/// repainted by the caller.
fn erase_baked_word(canvas: &mut Canvas, tex: &crate::texture::Texture, r: gmrt::settings::Rect) {
    let px = tex.pixels();
    let (tw, th) = (tex.width as i64, tex.height as i64);
    if tw < 12 || th < 24 {
        return;
    }
    let strip_y = 6i64; // just inside the top border (border ~y3..5)
    let strip_h = 8i64;
    for dy in 6..th - 6 {
        let sy = strip_y + (dy - strip_y) % strip_h;
        for dx in 4..tw - 4 {
            let at = ((sy * tw + dx) * 4) as usize;
            if at + 4 <= px.len() {
                canvas.set(
                    r.x as i64 + dx,
                    r.y as i64 + dy,
                    [px[at], px[at + 1], px[at + 2], 255],
                );
            }
        }
    }
}

fn fill_rect(canvas: &mut Canvas, r: gmrt::settings::Rect, fill: [u8; 4]) {
    let (x0, y0) = (r.x as i64, r.y as i64);
    let (x1, y1) = (x0 + r.w as i64, y0 + r.h as i64);
    for y in y0..y1 {
        for x in x0..x1 {
            canvas.set(x, y, fill);
        }
    }
}

fn stroke_rect(canvas: &mut Canvas, r: gmrt::settings::Rect, edge: [u8; 4]) {
    let (x0, y0) = (r.x as i64, r.y as i64);
    let (x1, y1) = (x0 + r.w as i64 - 1, y0 + r.h as i64 - 1);
    for x in x0..=x1 {
        canvas.set(x, y0, edge);
        canvas.set(x, y1, edge);
    }
    for y in y0..=y1 {
        canvas.set(x0, y, edge);
        canvas.set(x1, y, edge);
    }
}

fn paint_centered(
    canvas: &mut Canvas,
    font: &Font,
    r: gmrt::settings::Rect,
    text: &str,
    colour: [u8; 4],
) {
    let tw = crate::text::text_width(font, text);
    let th = crate::text::line_height(font);
    let x = r.x + ((r.w - tw) / 2.0).max(0.0);
    let y = r.y + ((r.h - th) / 2.0).max(0.0);
    crate::text::draw_text(canvas, font, text, x, y, colour);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn test_font() -> Font {
        Font {
            name: "test".into(),
            face: "test".into(),
            size: 12,
            bold: 0,
            italic: 0,
            first_char: 32,
            last_char: 32,
            tables: vec![vec![0; 256]; 6],
            atlas: gmdata::sprite::Bitmap::raw(1, 1, std::sync::Arc::from([0u8].as_slice())),
        }
    }
    #[test]
    fn disabled_paints_nothing_enabled_paints_button() {
        let font = test_font();
        let mut canvas = Canvas::new(640, 480);
        paint_settings(&mut canvas, &font, &Settings::new(false, "1x"), None);
        assert!(canvas.pixels.iter().all(|&b| b == 0), "disabled: untouched");
        paint_settings(&mut canvas, &font, &Settings::new(true, "1x"), None);
        assert!(
            canvas.pixels.iter().any(|&b| b != 0),
            "enabled: button painted"
        );
        // The affordance is the title button's footprint (96x64).
        let r = button_rect(640.0, 480.0);
        assert_eq!((r.w, r.h), (96.0, 64.0));
    }

    #[test]
    fn open_paints_panel_with_blue_edge() {
        let font = test_font();
        let mut canvas = Canvas::new(640, 480);
        let mut s = Settings::new(true, "Dynamic");
        s.open();
        paint_settings(&mut canvas, &font, &s, None);
        let p = panel_rect(640.0, 480.0);
        let i = (((p.y as u32) * 640 + p.x as u32) * 4) as usize;
        assert_eq!(
            &canvas.pixels[i..i + 4],
            &BORDER,
            "panel edge is the title blue"
        );
    }

    #[test]
    fn title_sprite_erases_baked_word() {
        // A 96x64 sprite: green field, black "Play"-like block centre,
        // blue border. After painting, the centre must be green again.
        let (w, h) = (96u32, 64u32);
        let mut px = vec![0u8; (w * h * 4) as usize];
        for y in 0..h {
            for x in 0..w {
                let at = ((y * w + x) * 4) as usize;
                px[at..at + 4].copy_from_slice(&FALLBACK_FILL);
                if x < 5 || y < 4 || x >= w - 5 || y >= h - 4 {
                    px[at..at + 4].copy_from_slice(&BORDER);
                }
                if (30..66).contains(&x) && (26..38).contains(&y) {
                    px[at..at + 4].copy_from_slice(&BLACK);
                }
            }
        }
        let tex = crate::texture::Texture::raw(w, h, std::sync::Arc::from(px.as_slice()));
        let mut table = SpriteTable::new();
        table.insert(TITLE_BUTTON_SPRITE, vec![tex]);
        let font = test_font();
        let mut canvas = Canvas::new(640, 480);
        paint_settings(&mut canvas, &font, &Settings::new(true, "1x"), Some(&table));
        let r = button_rect(640.0, 480.0);
        let cx = (r.x + r.w / 2.0) as i64;
        let cy = (r.y + r.h / 2.0) as i64;
        assert_eq!(
            canvas.get(cx, cy),
            FALLBACK_FILL,
            "baked word erased with the sprite's own texture"
        );
    }
}
