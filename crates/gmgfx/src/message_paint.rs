//! The game's message-box painter, shared by the web/mobile hosts
//! (the native host keeps its buffer-based twin in
//! `monkeystory::messages::draw_box`, which this mirrors pixel for
//! pixel: `message_background` stretched to the box, the label at
//! the form's 24/16 inset in the style's font, the edit control,
//! and prompt buttons along the bottom).
//!
//! This exists because the web/mobile overlays previously ignored
//! `Style` entirely — a flat navy box in font slot 0 — so the Load
//! prompt (background87 scroll, Arial 10) rendered as an invented
//! box. Both hosts now call [`paint_box`] with the style the game
//! set, exactly as the runner draws it.

use crate::canvas::Canvas;
use crate::texture::BackgroundTable;
use gmdata::font::Font;
use gmrt::message::{Message, Style};
use std::collections::BTreeMap;
use std::sync::Arc;

const BORDER: [u8; 4] = [0x20, 0x20, 0x20, 255];
const BUTTON_FACE: [u8; 4] = [0xD8, 0xD8, 0xD8, 255];
const GROUND: [u8; 4] = [0xF0, 0xF0, 0xF0, 255];
const TEXT_PAD_X: u32 = 24;
const TEXT_PAD_Y: u32 = 16;
const BUTTON_STRIP: u32 = 44;
const EDIT_HEIGHT: u32 = 22;
const EDIT_GAP: u32 = 12;

/// GM colour (0x00BBGGRR) → canvas BGRA.
fn colour(value: u32) -> [u8; 4] {
    let v = value & 0x00FF_FFFF;
    [(v >> 16) as u8, (v >> 8) as u8, v as u8, 255]
}

/// Paint `message`'s box centred in `canvas` at the style's size:
/// background stretched, text at the form inset in the style's
/// font, edit control when `typed` is set, prompt buttons.
/// `fonts` is the game's font table by slot.
pub fn paint_box(
    canvas: &mut Canvas,
    message: &Message,
    style: &Style,
    fonts: &BTreeMap<i32, Arc<Font>>,
    backgrounds: Option<&BackgroundTable>,
    typed: Option<&str>,
) {
    let (w, h) = (canvas.width, canvas.height);
    let bw = style.width.max(40).min(w.saturating_sub(20)).max(1);
    let bh = style.height.max(40).min(h.saturating_sub(10)).max(1);
    let (x0, y0) = (w.saturating_sub(bw) / 2, h.saturating_sub(bh) / 2);

    // With a background the game named, the box is that image over the
    // frame: transparent texels keep what is beneath (the runner
    // alpha-blends the same way; background87's surround is transparent
    // there too, and its stored RGB under alpha 0 is junk). Only the
    // no-background fallback gets the invented ground and border.
    let tex = style
        .background
        .and_then(|slot| backgrounds.and_then(|t| t.get(&(slot as u32))))
        .filter(|t| t.width > 0 && t.height > 0);
    match tex {
        Some(tex) => {
            let px = tex.pixels();
            for y in y0..y0 + bh {
                let ty = (((y - y0) as f64 / bh as f64) * tex.height as f64) as u32;
                let ty = ty.min(tex.height.saturating_sub(1)) as usize;
                let row = ty * tex.width as usize * 4;
                for x in x0..x0 + bw {
                    let tx = (((x - x0) as f64 / bw as f64) * tex.width as f64) as u32;
                    let tx = tx.min(tex.width.saturating_sub(1)) as usize;
                    let at = row + tx * 4;
                    if at + 4 <= px.len() && px[at + 3] != 0 {
                        canvas.set(x as i64, y as i64, [px[at], px[at + 1], px[at + 2], 255]);
                    }
                }
            }
        }
        None => {
            for y in y0..y0 + bh {
                for x in x0..x0 + bw {
                    canvas.set(x as i64, y as i64, GROUND);
                }
            }
            // Border so the fallback box reads against any map.
            for y in y0..y0 + bh {
                for x in x0..x0 + bw {
                    if x < x0 + 2 || y < y0 + 2 || x + 2 >= x0 + bw || y + 2 >= y0 + bh {
                        canvas.set(x as i64, y as i64, BORDER);
                    }
                }
            }
        }
    }

    // Font pick mirrors the native host exactly (record name, else
    // first font) so web/mobile boxes match native pixels.
    let text_font = select_font(fonts, &style.text_font.0);
    if let Some(font) = text_font {
        let ink = colour(style.text_font.2);
        let line_h = crate::text::line_height(font);
        let step = line_h.max(12.0) + 2.0;
        let edit_top = y0 + bh - BUTTON_STRIP - EDIT_HEIGHT - EDIT_GAP;
        let text_bottom = if typed.is_some() {
            (edit_top - y0) as f64 - 4.0
        } else {
            (bh - BUTTON_STRIP) as f64
        };
        let mut y = TEXT_PAD_Y as f64;
        for line in wrap_text(
            font,
            &message.text,
            bw.saturating_sub(TEXT_PAD_X * 2) as f64,
        ) {
            if y + step > text_bottom {
                break;
            }
            crate::text::draw_text(
                canvas,
                font,
                &line,
                (x0 + TEXT_PAD_X) as f64,
                y0 as f64 + y,
                ink,
            );
            y += step;
        }
        if let Some(value) = typed {
            let (rx, ry) = (x0 + TEXT_PAD_X, edit_top);
            let ew = bw.saturating_sub(TEXT_PAD_X * 2);
            for py in 0..EDIT_HEIGHT {
                for px in 0..ew {
                    let edge = px == 0 || py == 0 || px + 1 == ew || py + 1 == EDIT_HEIGHT;
                    canvas.set(
                        (rx + px) as i64,
                        (ry + py) as i64,
                        if edge { BORDER } else { [255, 255, 255, 255] },
                    );
                }
            }
            let ty = ry as f64 + (EDIT_HEIGHT as f64 - line_h) / 2.0;
            crate::text::draw_text(canvas, font, value, (rx + 6) as f64, ty, ink);
        }
    }

    // Prompt buttons: light face, dark edge, centred caption.
    let labels = button_labels(message);
    let rects = button_rects((x0, y0, bw, bh), labels.len() as u32);
    let button_font =
        select_font(fonts, &style.button_font.0).or_else(|| select_font(fonts, &style.text_font.0));
    let ink = colour(style.button_font.2);
    for ((bx, by, bw2, bh2), caption) in rects.iter().zip(labels.iter()) {
        for y in *by..(*by + *bh2).min(y0 + bh) {
            for x in *bx..(*bx + *bw2).min(x0 + bw) {
                let edge = x < *bx + 2 || y < *by + 2 || x + 2 >= *bx + *bw2 || y + 2 >= *by + *bh2;
                canvas.set(x as i64, y as i64, if edge { BORDER } else { BUTTON_FACE });
            }
        }
        if let Some(font) = button_font {
            let tw = crate::text::text_width(font, caption);
            let th = crate::text::line_height(font);
            let tx = *bx as f64 + (*bw2 as f64 - tw) / 2.0;
            let ty = *by as f64 + (*bh2 as f64 - th) / 2.0;
            crate::text::draw_text(canvas, font, caption, tx, ty, ink);
        }
    }
}

/// Pick the font the style names by record name, or the first font
/// (mirrors native `messages::select_font` exactly).
fn select_font<'a>(fonts: &'a BTreeMap<i32, Arc<Font>>, wanted: &str) -> Option<&'a Font> {
    fonts
        .values()
        .find(|font| wanted.eq_ignore_ascii_case(&font.name))
        .or_else(|| fonts.values().next())
        .map(|font| &**font)
}

/// The captions the message shows (mirrors the native host).
fn button_labels(message: &Message) -> Vec<String> {
    if message.buttons.is_empty() {
        vec!["OK".into()]
    } else {
        message
            .buttons
            .iter()
            .map(|b| b.trim_start_matches('&').to_string())
            .collect()
    }
}

/// Button rects in surface coords (mirrors the native host).
pub fn button_rects(box_rect: (u32, u32, u32, u32), count: u32) -> Vec<(u32, u32, u32, u32)> {
    let (x0, y0, box_w, box_h) = box_rect;
    let strip = 90u32.min(box_w / (count + 1)).max(24);
    let total = count * strip + count.saturating_sub(1) * 10;
    let left = x0 + (box_w.saturating_sub(total)) / 2;
    (0..count)
        .map(|i| {
            let bx = left + i * (strip + 10);
            let by = y0 + box_h - 32;
            (bx, by, strip, 22)
        })
        .collect()
}

/// The box rect `paint_box` draws, in surface coords: the style's size
/// clamped to the surface, centred. Shells hit-test clicks against this
/// exact rect so the painted OK button and the clickable one agree.
pub fn box_rect(surface_w: u32, surface_h: u32, style: &Style) -> (u32, u32, u32, u32) {
    let bw = style.width.max(40).min(surface_w.saturating_sub(20)).max(1);
    let bh = style
        .height
        .max(40)
        .min(surface_h.saturating_sub(10))
        .max(1);
    (
        surface_w.saturating_sub(bw) / 2,
        surface_h.saturating_sub(bh) / 2,
        bw,
        bh,
    )
}

/// Which button a click at surface `(x, y)` picks for `message`, or
/// `None` when the click must not dismiss: a prompt submits only from
/// its buttons (clicking the edit field focuses it; submitting the
/// default there took Load straight to its error box). A plain message
/// has nothing typed to lose, so any click dismisses (native parity).
pub fn click_button(
    message: &Message,
    style: &Style,
    surface_w: u32,
    surface_h: u32,
    x: f64,
    y: f64,
) -> Option<i32> {
    let rect = box_rect(surface_w, surface_h, style);
    let labels = button_labels(message);
    let rects = button_rects(rect, labels.len() as u32);
    let hit = rects.iter().position(|&(bx, by, bw, bh)| {
        x >= bx as f64 && x < (bx + bw) as f64 && y >= by as f64 && y < (by + bh) as f64
    });
    if message.input.is_some() {
        hit.map(|i| i as i32 + 1)
    } else {
        Some(hit.map(|i| i as i32 + 1).unwrap_or(1))
    }
}

/// Ignore pointer presses until the press that opened the dialog has
/// been released (mirrors the native host's gate): the Load button's
/// own click, still held when the prompt appears, must not answer the
/// prompt it just opened.
#[derive(Debug)]
pub struct ClickGate {
    armed: bool,
}

impl ClickGate {
    /// `held` is whether any dialog-dismissing button is down right now.
    pub fn new(held: bool) -> Self {
        ClickGate { armed: !held }
    }
    pub fn accepts_press(&self) -> bool {
        self.armed
    }
    pub fn release(&mut self) {
        self.armed = true;
    }
}

/// The edit-control rect `paint_box` draws, in surface coords (same
/// constants, so hit-testing and painting cannot drift).
pub fn edit_rect(box_rect: (u32, u32, u32, u32)) -> (u32, u32, u32, u32) {
    let (x0, y0, bw, bh) = box_rect;
    (
        x0 + TEXT_PAD_X,
        y0 + bh - BUTTON_STRIP - EDIT_HEIGHT - EDIT_GAP,
        bw.saturating_sub(TEXT_PAD_X * 2),
        EDIT_HEIGHT,
    )
}

/// Is surface point `(x, y)` inside the open prompt's edit field?
/// Only edit-field taps mean "type here": the web page uses this to
/// re-raise its hidden input (and thus the soft keyboard) solely for
/// those taps — taps elsewhere leave focus and popup alone, as the
/// runner's modal form ignores clicks outside its edit control.
pub fn edit_contains(
    message: &Message,
    style: &Style,
    surface_w: u32,
    surface_h: u32,
    x: f64,
    y: f64,
) -> bool {
    if message.input.is_none() {
        return false;
    }
    let (ex, ey, ew, eh) = edit_rect(box_rect(surface_w, surface_h, style));
    x >= ex as f64 && x < (ex + ew) as f64 && y >= ey as f64 && y < (ey + eh) as f64
}

/// Word-wrap in the game's font (mirrors the native host's walk).
pub fn wrap_text(font: &Font, text: &str, max_width: f64) -> Vec<String> {
    let space = crate::text::text_width(font, " ");
    let mut out = Vec::new();
    for paragraph in text.split('\n') {
        if paragraph.is_empty() {
            out.push(String::new());
            continue;
        }
        let mut line = String::new();
        let mut width = 0.0;
        for word in paragraph.split(' ') {
            let ww = crate::text::text_width(font, word);
            let candidate = if line.is_empty() {
                ww
            } else {
                width + space + ww
            };
            if line.is_empty() || candidate <= max_width {
                if !line.is_empty() {
                    line.push(' ');
                }
                line.push_str(word);
                width = candidate;
            } else {
                out.push(std::mem::take(&mut line));
                line.push_str(word);
                width = ww;
            }
        }
        out.push(line);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn font_with(face: &str, size: u32, bold: u32) -> Font {
        Font {
            name: face.to_string(),
            face: face.to_string(),
            size,
            bold,
            italic: 0,
            first_char: 32,
            last_char: 32,
            tables: vec![vec![0; 256]; 6],
            atlas: gmdata::sprite::Bitmap::raw(1, 1, std::sync::Arc::from([0u8].as_slice())),
        }
    }
    #[test]
    fn box_without_background_keeps_ground_and_border() {
        let fonts: BTreeMap<i32, Arc<Font>> =
            BTreeMap::from([(3, Arc::new(font_with("Arial", 10, 0)))]);
        let style = Style {
            background: Some(87),
            width: 356,
            height: 217,
            text_font: ("Arial".into(), 10, 0, 0),
            button_font: ("Arial".into(), 10, 0, 0),
            alpha: 1.0,
        };
        let msg = Message::input("Username:", "0", gmrt::message::Input::Text);
        let mut canvas = Canvas::new(640, 480);
        paint_box(&mut canvas, &msg, &style, &fonts, None, Some("0"));
        // Box centred: (640-356)/2=142, (480-217)/2=131 (int div).
        assert_eq!(canvas.get(142, 131), BORDER, "corner is the form border");
        assert_eq!(canvas.get(200, 200), GROUND, "fallback ground inside");
    }
    /// Kills: transparent texels showing an invented white ground with a
    /// black border. With a background the game named, the box is that
    /// image alpha-composited over the frame: transparent texels keep
    /// whatever the canvas already held (background87's stored RGB under
    /// alpha 0 is junk bright green [29,230,168], and its surround is
    /// genuinely transparent in the runner too).
    #[test]
    fn transparent_texels_keep_what_is_beneath() {
        use crate::texture::Texture;
        let mut px = Vec::with_capacity(4 * 4 * 4);
        for _y in 0..4 {
            for x in 0..4 {
                if x < 2 {
                    px.extend_from_slice(&[29, 230, 168, 0]);
                } else {
                    px.extend_from_slice(&[10, 20, 30, 255]);
                }
            }
        }
        let tex = Texture::raw(4, 4, std::sync::Arc::from(px.into_boxed_slice()));
        let backgrounds: crate::texture::BackgroundTable =
            std::collections::BTreeMap::from([(87u32, tex)]).into();
        let fonts: BTreeMap<i32, Arc<Font>> =
            BTreeMap::from([(3, Arc::new(font_with("Arial", 10, 0)))]);
        let style = Style {
            background: Some(87),
            width: 356,
            height: 217,
            text_font: ("Arial".into(), 10, 0, 0),
            button_font: ("Arial".into(), 10, 0, 0),
            alpha: 1.0,
        };
        let msg = Message::input("Username:", "", gmrt::message::Input::Text);
        const BENEATH: [u8; 4] = [200, 0, 200, 255];
        let mut canvas = Canvas::new(640, 480);
        for p in canvas.pixels.chunks_exact_mut(4) {
            p.copy_from_slice(&BENEATH);
        }
        paint_box(
            &mut canvas,
            &msg,
            &style,
            &fonts,
            Some(&backgrounds),
            Some(""),
        );
        // Box at (142,131) 356x217: left half samples transparent texels
        // (canvas beneath kept, no ground, no border), right half opaque.
        assert_eq!(
            canvas.get(200, 200),
            BENEATH,
            "transparent texels keep the frame beneath"
        );
        assert_eq!(
            canvas.get(142, 131),
            BENEATH,
            "no invented border at corner"
        );
        assert_eq!(
            canvas.get(400, 200),
            [10, 20, 30, 255],
            "opaque texel painted"
        );
        let junk = canvas
            .pixels
            .chunks_exact(4)
            .filter(|p| *p == [29, 230, 168, 255] || *p == GROUND)
            .count();
        assert_eq!(junk, 0, "no junk green and no invented ground");
    }
    fn load_style() -> Style {
        Style {
            background: Some(87),
            width: 356,
            height: 217,
            text_font: ("Arial".into(), 10, 0, 0),
            button_font: ("Arial".into(), 10, 0, 0),
            alpha: 1.0,
        }
    }
    /// Kills: clicking a prompt to focus its edit field submitting the
    /// default at once (Load went straight to "not a registered ID").
    /// A prompt submits only from its buttons; a click anywhere else —
    /// edit field, box body, outside — is focus, not dismissal.
    #[test]
    fn prompt_clicks_submit_only_on_buttons() {
        let style = load_style();
        let prompt = Message::input("Username:", "", gmrt::message::Input::Text);
        let (x0, y0, bw, bh) = box_rect(640, 480, &style);
        let ok = button_rects((x0, y0, bw, bh), 1)[0];
        let on_ok = (ok.0 + ok.2 / 2) as f64;
        let on_ok_y = (ok.1 + ok.3 / 2) as f64;
        assert_eq!(
            click_button(&prompt, &style, 640, 480, on_ok, on_ok_y),
            Some(1),
            "OK button submits the prompt"
        );
        // Edit field sits above the button strip, inset 24: clicks there
        // (and on the label/outside) must not dismiss.
        assert_eq!(
            click_button(
                &prompt,
                &style,
                640,
                480,
                (x0 + 100) as f64,
                (y0 + 100) as f64
            ),
            None,
            "clicking the prompt body focuses, never submits"
        );
        assert_eq!(
            click_button(&prompt, &style, 640, 480, 5.0, 5.0),
            None,
            "clicking outside a prompt never submits"
        );
    }
    /// Plain messages carry no typed text to lose, so any click dismisses:
    /// the hit button when on one, else button 1 (native modal parity).
    #[test]
    fn plain_message_clicks_dismiss_anywhere() {
        let style = load_style();
        let note = Message::message("hello");
        assert_eq!(
            click_button(&note, &style, 640, 480, 5.0, 5.0),
            Some(1),
            "outside click dismisses a plain message"
        );
        let ext = Message::extended("sure?", vec!["Yes".into(), "No".into()]);
        let (x0, y0, bw, bh) = box_rect(640, 480, &style);
        let second = button_rects((x0, y0, bw, bh), 2)[1];
        assert_eq!(
            click_button(
                &ext,
                &style,
                640,
                480,
                (second.0 + 1) as f64,
                (second.1 + 1) as f64
            ),
            Some(2),
            "second button picks button 2"
        );
    }
    /// Kills: the click that opened a dialog (Load button press still
    /// held, or its event landing after the box appeared) answering its
    /// own prompt with the default.
    #[test]
    fn click_gate_ignores_the_opening_press() {
        let mut gate = ClickGate::new(true);
        assert!(!gate.accepts_press(), "opening press held: not armed");
        gate.release();
        assert!(gate.accepts_press(), "release arms the gate");
        let mut idle = ClickGate::new(false);
        assert!(idle.accepts_press(), "opened with nothing held: armed");
    }
    /// Kills: tapping outside the prompt box re-raising the soft
    /// keyboard (the web page blur+focuses its hidden input on any
    /// canvas tap while a prompt is open). Only edit-field taps are
    /// "put me in the text box"; everything else must leave focus —
    /// and the popup — alone, as the runner's modal form does.
    #[test]
    fn edit_contains_only_the_edit_field_of_a_prompt() {
        let style = load_style();
        let prompt = Message::input("Username:", "", gmrt::message::Input::Text);
        let (x0, y0, bw, bh) = box_rect(640, 480, &style);
        let (ex, ey, ew, _eh) = edit_rect((x0, y0, bw, bh));
        assert!(
            edit_contains(&prompt, &style, 640, 480, (ex + 2) as f64, (ey + 2) as f64),
            "inside the edit field"
        );
        assert!(
            !edit_contains(
                &prompt,
                &style,
                640,
                480,
                (ex + ew + 5) as f64,
                (ey + 2) as f64
            ),
            "right of the edit field is outside"
        );
        let ok = button_rects((x0, y0, bw, bh), 1)[0];
        assert!(
            !edit_contains(&prompt, &style, 640, 480, ok.0 as f64, ok.1 as f64),
            "the OK button is not the edit field"
        );
        assert!(
            !edit_contains(&prompt, &style, 640, 480, 5.0, 5.0),
            "outside the box is not the edit field"
        );
        let note = Message::message("hello");
        assert!(
            !edit_contains(&note, &style, 640, 480, (ex + 2) as f64, (ey + 2) as f64),
            "a plain message has no edit field"
        );
    }
}
