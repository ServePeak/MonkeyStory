//! Settings panel paint (0.3.1), shared by the three shells.
//!
//! `gmrt::settings` owns state/geometry/actions (it cannot depend on
//! `gmgfx`); this module owns the pixels. Shells call
//! [`paint_settings`] after the sim frame, exactly like the message
//! box overlay — host paint, never sim ops, so a closed panel leaves
//! frames byte-identical.
//!
//! The panel is an **in-game message-style window** (user-directed
//! 2026-12-15; background corrected 2026-12-20): the generic
//! Load-save / NPC-chat scroll (`Dialoger`, slot 86) stretched to the
//! panel rect — the same stretch `draw_box`/`paint_box` apply to
//! `message_background` — with the label at the form's own 24/16
//! inset in the game's text font, and prompt-style buttons along the
//! bottom (`draw_box`'s button look: light face, dark edge, centred
//! caption). Fonts are picked the way the message host picks them —
//! by the style's face/size/bold against the game's font records — so
//! Settings text is the same text the Load/NPC prompt draws, not font
//! slot 0 by habit.
//!
//! The sim keeps running while the panel is open, so the game's
//! cursor object keeps following the mouse; shells re-blit it
//! ([`paint_cursor`]) *after* the panel so it stays on top (#6).

use crate::canvas::Canvas;
use crate::texture::{BackgroundTable, SpriteTable};
use gmdata::font::Font;
use gmrt::settings::{
    button_rect, panel_rect, rows, Rect, Settings, BUTTON_STRIP_H, PANEL_BACKGROUND, TEXT_PAD_X,
    TEXT_PAD_Y,
};

/// GM button face/edge (`draw_box`'s constants, as BGRA).
const BORDER: [u8; 4] = [0x20, 0x20, 0x20, 255];
const BUTTON_FACE: [u8; 4] = [0xD8, 0xD8, 0xD8, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];
/// Flat fallback panel fill when the shell has no background table
/// (unit tests without game data): the Load form's light ground.
const FALLBACK_PANEL: [u8; 4] = [0xF0, 0xF0, 0xF0, 255];

/// Pick the game font the style would use for `face` at `size` with
/// `bold`: face+size+bold, then face+size, then face+bold, then
/// face, then size, then smallest (the Load prompt's Arial 10
/// record is face+size with several Arial records present, so size
/// must outrank bare face). Mirrors the message host's intent
/// without depending on a shell's `Shared`.
pub fn pick_font<'a>(
    fonts: &'a std::collections::BTreeMap<i32, std::sync::Arc<Font>>,
    face: &str,
    size: u32,
    bold: bool,
) -> Option<&'a Font> {
    let face_lc = face.to_ascii_lowercase();
    let is_face = |f: &&std::sync::Arc<Font>| f.face.eq_ignore_ascii_case(&face_lc);
    let is_bold = |f: &&std::sync::Arc<Font>| (f.bold != 0) == bold;
    let fits = |f: &&std::sync::Arc<Font>| f.size == size || (size == 0 && f.size != 0);
    fonts
        .values()
        .find(|f| is_face(f) && is_bold(f) && fits(f))
        .or_else(|| fonts.values().find(|f| is_face(f) && fits(f)))
        .or_else(|| fonts.values().find(|f| is_face(f) && is_bold(f)))
        .or_else(|| fonts.values().find(|f| is_face(f)))
        .or_else(|| {
            fonts
                .values()
                .filter(|f| f.size == size)
                .min_by_key(|f| f.size)
        })
        .or_else(|| fonts.values().min_by_key(|f| f.size))
        .map(|f| &**f)
}

/// Paint the Settings panel when open. No-op when disabled or
/// closed — the parity/headless and in-game-menu cases.
///
/// `text_font` is the game's Arial-10 record (slot 3 in the shipped
/// data; shells pass their styled pick), `button_font` the same
/// record (the Load prompt sets one face for both). `backgrounds`
/// supplies the Dialoger message scroll ([`PANEL_BACKGROUND`]); `None`
/// fills the form's light ground.
pub fn paint_settings(
    canvas: &mut Canvas,
    text_font: &Font,
    button_font: &Font,
    settings: &Settings,
    backgrounds: Option<&BackgroundTable>,
) {
    if !settings.enabled || !settings.open {
        return;
    }
    let (w, h) = (canvas.width as f64, canvas.height as f64);
    let panel = panel_rect(w, h);
    paint_background(canvas, panel, backgrounds);
    // Label at the form inset, like the Load prompt's "Username:".
    let title = "Settings"; // panel title, form label position
    draw_text_at(
        canvas,
        text_font,
        title,
        panel.x + TEXT_PAD_X,
        panel.y + TEXT_PAD_Y,
        BLACK,
    );
    // Prompt buttons along the bottom strip, `draw_box`'s look.
    let all = rows(&settings.res_label);
    for (i, (label, _)) in all.iter().enumerate() {
        let r = button_rect(panel, i, all.len());
        paint_prompt_button(canvas, button_font, r, label);
    }
    let _ = BUTTON_STRIP_H; // strip height is layout-owned by gmrt
}

/// Re-blit the game's cursor sprite (`cursorobject`, sprite 96)
/// over the panel at its screen position, so the cursor stays the
/// topmost thing drawn (#6) while the sim keeps running (#3).
pub fn paint_cursor(
    canvas: &mut Canvas,
    textures: &SpriteTable,
    sprite: i32,
    frame: usize,
    origin: (f64, f64),
    sx: f64,
    sy: f64,
) {
    let Some(frames) = textures.get(&sprite) else {
        return;
    };
    let Some(tex) = frames.get(frame) else { return };
    if tex.width == 0 || tex.height == 0 {
        return;
    }
    crate::draw::blit(
        canvas,
        tex,
        sx - origin.0,
        sy - origin.1,
        1.0,
        1.0,
        crate::draw::Blend::Normal,
    );
}

/// Install the injected Settings menu entry's own relabeled button art.
///
/// The cloned `Keyconfiggg` Draw event draws the native blue menu buttons
/// (743 normal / 745 hover / 744 pressed) with "KEY CONFIG" baked into the
/// pixels; `gmrt` rewrites that Draw event to the custom ids
/// (`MENU_ENTRY_ART_MAP`). This generates those textures by copying the
/// native frames, repainting the label interior (the baked caption and the
/// small left icon are covered by a matched ground), and drawing "SETTINGS"
/// in the game font; the outer chrome and the normal/hover/pressed colour
/// states are preserved. Interactive shells call this once after building
/// their sprite
/// table + fonts; headless/parity shells never do, so their frames and
/// fingerprints stay byte-identical. No-op when the native sprites or the
/// Arial-10 font record are absent.
pub fn install_menu_entry_art(
    table: &mut SpriteTable,
    fonts: &std::collections::BTreeMap<i32, std::sync::Arc<Font>>,
) {
    let Some(font) = pick_font(fonts, "Arial", 10, false) else {
        return;
    };
    for &(native, custom) in gmrt::settings::MENU_ENTRY_ART_MAP {
        let Some(src) = table.get(&native).and_then(|f| f.first()).cloned() else {
            continue;
        };
        let tex = relabel_menu_button(&src, font);
        table.insert(custom, vec![tex]);
    }
}

/// Copy one native 83×27 menu button and repaint its label area as a clean
/// "SETTINGS" button. The baked "KEY CONFIG" caption and left icon are
/// removed by filling the interior with the button's own dominant face
/// blue (a robust median of the non-glyph, non-outline pixels), keeping the
/// native rounded border, gloss edges and the normal/hover/pressed colour
/// states while guaranteeing no ghost text or stripe artifacts. The new
/// caption is centred in the full interior with a small dark shadow.
fn relabel_menu_button(src: &crate::texture::Texture, font: &Font) -> crate::texture::Texture {
    let (w, h) = (src.width, src.height);
    let px = src.pixels();
    let mut canvas = Canvas {
        width: w,
        height: h,
        pixels: px.to_vec(),
    };

    // Interior inside the ~3px rounded border / top gloss / bottom strip.
    let x0 = 4u32;
    let x1 = w.saturating_sub(4);
    let y0 = 5u32;
    let y1 = h.saturating_sub(5);

    // Dominant face/plate colour: median of interior pixels that are neither
    // the bright glyph/icon/highlight nor the dark navy outline/border.
    let (mut bv, mut gv, mut rv) = (Vec::new(), Vec::new(), Vec::new());
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * w + x) * 4) as usize;
            let (b, g, r, a) = (px[i], px[i + 1], px[i + 2], px[i + 3]);
            if a < 200 {
                continue;
            }
            let bright = r > 165 && g > 165 && b > 165;
            let dark = r < 90 && g < 90 && b < 110;
            if !bright && !dark {
                bv.push(b);
                gv.push(g);
                rv.push(r);
            }
        }
    }
    bv.sort_unstable();
    gv.sort_unstable();
    rv.sort_unstable();
    // BGRA of the v400 menu face blue (~RGB 46,155,232), only a fallback.
    let (mb, mg, mr) = if bv.is_empty() {
        (0xE8u8, 0x9Bu8, 0x2Eu8)
    } else {
        let n = bv.len();
        (bv[n / 2], gv[n / 2], rv[n / 2])
    };

    // Opaque uniform label ground over the whole interior: erases the old
    // caption, its outline and the icon without touching the outer chrome.
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * w + x) * 4) as usize;
            canvas.pixels[i] = mb;
            canvas.pixels[i + 1] = mg;
            canvas.pixels[i + 2] = mr;
            canvas.pixels[i + 3] = 255;
        }
    }

    // Centred caption with a 1px dark shadow for the native outline feel.
    let tw = crate::text::text_width(font, "SETTINGS");
    let th = crate::text::line_height(font);
    let (ix, iy, iw, ih) = (x0 as f64, y0 as f64, (x1 - x0) as f64, (y1 - y0) as f64);
    let tx = ix + ((iw - tw) / 2.0).max(0.0);
    let ty = iy + ((ih - th) / 2.0).max(0.0);
    crate::text::draw_text(
        &mut canvas,
        font,
        "SETTINGS",
        tx + 1.0,
        ty + 1.0,
        [0x5A, 0x28, 0x14, 255],
    );
    crate::text::draw_text(
        &mut canvas,
        font,
        "SETTINGS",
        tx,
        ty,
        [0xFF, 0xFF, 0xFF, 255],
    );

    crate::texture::Texture::raw(w, h, std::sync::Arc::from(canvas.pixels.into_boxed_slice()))
}

fn paint_background(canvas: &mut Canvas, panel: Rect, backgrounds: Option<&BackgroundTable>) {
    let tex = backgrounds
        .and_then(|t| t.get(&PANEL_BACKGROUND))
        .filter(|t| t.width > 0 && t.height > 0);
    let Some(tex) = tex else {
        fill_rect(canvas, panel, FALLBACK_PANEL);
        stroke_rect(canvas, panel, BORDER);
        return;
    };
    // Like the message box: the named background over the frame, no
    // invented ground or border — transparent texels keep the game.
    let px = tex.pixels();
    let (tw, th) = (tex.width as f64, tex.height as f64);
    let (x0, y0) = (panel.x as i64, panel.y as i64);
    let (x1, y1) = (x0 + panel.w as i64, y0 + panel.h as i64);
    for y in y0..y1 {
        let ty = (((y - y0) as f64 / panel.h.max(1.0)) * th) as i64;
        let ty = ty.clamp(0, tex.height as i64 - 1);
        let row = (ty as usize) * tex.width as usize * 4;
        for x in x0..x1 {
            let tx = (((x - x0) as f64 / panel.w.max(1.0)) * tw) as i64;
            let tx = tx.clamp(0, tex.width as i64 - 1);
            let at = row + tx as usize * 4;
            if at + 4 <= px.len() && px[at + 3] != 0 {
                canvas.set(x, y, [px[at], px[at + 1], px[at + 2], 255]);
            }
        }
    }
}

/// One `draw_box` prompt button at `r` with its centred caption.
fn paint_prompt_button(canvas: &mut Canvas, font: &Font, r: Rect, label: &str) {
    let (x0, y0) = (r.x as i64, r.y as i64);
    let (x1, y1) = (x0 + r.w as i64, y0 + r.h as i64);
    for y in y0..y1 {
        for x in x0..x1 {
            let edge = x < x0 + 2 || y < y0 + 2 || x + 2 >= x1 || y + 2 >= y1;
            canvas.set(x, y, if edge { BORDER } else { BUTTON_FACE });
        }
    }
    paint_centered(canvas, font, r, label, BLACK);
}

fn fill_rect(canvas: &mut Canvas, r: Rect, fill: [u8; 4]) {
    let (x0, y0) = (r.x as i64, r.y as i64);
    let (x1, y1) = (x0 + r.w as i64, y0 + r.h as i64);
    for y in y0..y1 {
        for x in x0..x1 {
            canvas.set(x, y, fill);
        }
    }
}

fn stroke_rect(canvas: &mut Canvas, r: Rect, edge: [u8; 4]) {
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

fn draw_text_at(canvas: &mut Canvas, font: &Font, text: &str, x: f64, y: f64, colour: [u8; 4]) {
    crate::text::draw_text(canvas, font, text, x, y, colour);
}

fn paint_centered(canvas: &mut Canvas, font: &Font, r: Rect, text: &str, colour: [u8; 4]) {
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
    fn disabled_or_closed_paints_nothing() {
        let font = test_font();
        let mut canvas = Canvas::new(640, 480);
        paint_settings(&mut canvas, &font, &font, &Settings::new(false, "1x"), None);
        assert!(canvas.pixels.iter().all(|&b| b == 0), "disabled: untouched");
        paint_settings(&mut canvas, &font, &font, &Settings::new(true, "1x"), None);
        assert!(
            canvas.pixels.iter().all(|&b| b == 0),
            "closed: untouched (no floating button)"
        );
        let mut s = Settings::new(true, "Dynamic");
        s.open();
        paint_settings(&mut canvas, &font, &font, &s, None);
        assert!(canvas.pixels.iter().any(|&b| b != 0), "open: panel painted");
    }

    #[test]
    fn open_panel_has_load_ground_and_border() {
        let font = test_font();
        let mut canvas = Canvas::new(640, 480);
        let mut s = Settings::new(true, "Dynamic");
        s.open();
        paint_settings(&mut canvas, &font, &font, &s, None);
        let p = panel_rect(640.0, 480.0);
        assert_eq!((p.w, p.h), (356.0, 300.0));
        let corner = canvas.get(p.x as i64, p.y as i64);
        assert_eq!(corner, BORDER, "panel border is the form edge");
        let inside = canvas.get(p.x as i64 + 30, p.y as i64 + 30);
        assert_eq!(
            inside, FALLBACK_PANEL,
            "fallback ground matches the form fill"
        );
    }

    #[test]
    fn pick_font_prefers_face_and_bold() {
        use std::collections::BTreeMap;
        use std::sync::Arc;
        let mut regular = test_font();
        regular.face = "Arial".into();
        regular.size = 12;
        let mut bold = test_font();
        bold.face = "Arial".into();
        bold.size = 14;
        bold.bold = 1;
        let mut small = test_font();
        small.face = "Arial".into();
        small.size = 10;
        let fonts: BTreeMap<i32, Arc<Font>> = BTreeMap::from([
            (0, Arc::new(regular)),
            (2, Arc::new(bold)),
            (3, Arc::new(small)),
        ]);
        // Arial 10 regular (the Load prompt's record) -> slot 3.
        let got = pick_font(&fonts, "Arial", 10, false).unwrap();
        assert_eq!(got.size, 10);
        // Arial bold -> slot 2.
        let got = pick_font(&fonts, "Arial", 14, true).unwrap();
        assert_eq!(got.bold, 1);
    }
}
