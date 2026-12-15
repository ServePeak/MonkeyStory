//! Settings panel paint (0.3.1), shared by the three shells.
//!
//! `gmrt::settings` owns state/geometry/actions (it cannot depend on
//! `gmgfx`); this module owns the pixels. Shells call
//! [`paint_settings`] after the sim frame, exactly like the message
//! box overlay — host paint, never sim ops, so a closed panel leaves
//! frames byte-identical.

use crate::canvas::Canvas;
use gmdata::font::Font;
use gmrt::settings::{button_rect, panel_rect, row_rect, Settings, BUTTON_H, BUTTON_W};

const FILL: [u8; 4] = [24, 24, 48, 255];
const ROW_FILL: [u8; 4] = [30, 30, 48, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];

/// Paint the affordance button (closed) or the panel (open).
/// No-op when disabled — the parity/headless case.
pub fn paint_settings(canvas: &mut Canvas, font: &Font, settings: &Settings) {
    if !settings.enabled {
        return;
    }
    let (w, h) = (canvas.width as f64, canvas.height as f64);
    if settings.open {
        paint_panel(canvas, font, settings, w, h);
    } else {
        let r = button_rect(w, h);
        paint_box(canvas, r, FILL);
        paint_centered(canvas, font, r, "Settings", WHITE);
    }
}

fn paint_panel(canvas: &mut Canvas, font: &Font, settings: &Settings, w: f64, h: f64) {
    let panel = panel_rect(w, h);
    paint_box(canvas, panel, FILL);
    let title = gmrt::settings::Rect { h: 24.0, ..panel };
    paint_centered(canvas, font, title, "Settings", WHITE);
    for (i, (label, _)) in gmrt::settings::rows(&settings.res_label).iter().enumerate() {
        let row = row_rect(panel, i);
        let label_rect = gmrt::settings::Rect {
            x: panel.x + 10.0,
            y: row.y,
            w: panel.w - BUTTON_W - 30.0,
            h: BUTTON_H,
        };
        paint_left(canvas, font, label_rect, label, WHITE);
        paint_box(canvas, row, ROW_FILL);
        paint_centered(canvas, font, row, ">", WHITE);
    }
}

fn paint_box(canvas: &mut Canvas, r: gmrt::settings::Rect, fill: [u8; 4]) {
    let (x0, y0) = (r.x as i64, r.y as i64);
    let (x1, y1) = (x0 + r.w as i64, y0 + r.h as i64);
    for y in y0..y1 {
        for x in x0..x1 {
            canvas.set(x, y, fill);
        }
    }
    for x in x0..x1 {
        canvas.set(x, y0, WHITE);
        canvas.set(x, y1 - 1, WHITE);
    }
    for y in y0..y1 {
        canvas.set(x0, y, WHITE);
        canvas.set(x1 - 1, y, WHITE);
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

fn paint_left(
    canvas: &mut Canvas,
    font: &Font,
    r: gmrt::settings::Rect,
    text: &str,
    colour: [u8; 4],
) {
    let th = crate::text::line_height(font);
    let y = r.y + ((r.h - th) / 2.0).max(0.0);
    crate::text::draw_text(canvas, font, text, r.x, y, colour);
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
        paint_settings(&mut canvas, &font, &Settings::new(false, "1x"));
        assert!(canvas.pixels.iter().all(|&b| b == 0), "disabled: untouched");
        paint_settings(&mut canvas, &font, &Settings::new(true, "1x"));
        assert!(
            canvas.pixels.iter().any(|&b| b != 0),
            "enabled: button painted"
        );
    }

    #[test]
    fn open_paints_panel() {
        let font = test_font();
        let mut canvas = Canvas::new(640, 480);
        let mut s = Settings::new(true, "Dynamic");
        s.open();
        paint_settings(&mut canvas, &font, &s);
        // Panel border corners are white.
        let p = panel_rect(640.0, 480.0);
        let i = (((p.y as u32) * 640 + p.x as u32) * 4) as usize;
        assert_eq!(&canvas.pixels[i..i + 4], &WHITE);
    }
}
