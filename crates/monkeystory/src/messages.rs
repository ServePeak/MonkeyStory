//! The window's message host: the game's `show_message` boxes, drawn and waited
//! on the way the runner's modal loop does.
//!
//! The runtime calls this from inside the builtin that asked, so the frame is
//! still in progress; the box is therefore drawn into the same buffer the frame
//! uses, presented through the same window, and the host waits for a click or
//! Enter before it returns the button. A headless run has no window: it answers
//! the first button, so a sweep keeps its place.

use crate::keys;
use gmrt::message::{Answer, Message, MessageHost};
use minifb::{Key, MouseButton, Window};
use parking_lot::Mutex;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Draw the game's box over whatever the frame last put in the buffer: the
/// panel it asked for (`message_background`), its text in the game's own font,
/// and one strip per button.
fn draw_box(
    buffer: &mut [u32],
    w: u32,
    h: u32,
    (x0, y0, box_w, box_h): (u32, u32, u32, u32),
    message: &Message,
    style: &gmrt::message::Style,
    shared: &Shared,
) {
    const BORDER: u32 = 0x0020_2020;
    let mut panel: Vec<u32> = vec![0x00F0_F0F0; (box_w * box_h) as usize];
    // The panel the game asked for, scaled to its own size when it named a
    // background it has.
    if let Some(slot) = style.background {
        if let Some(tex) = shared.backgrounds.get(&(slot as u32)) {
            for y in 0..box_h {
                for x in 0..box_w {
                    let tx = (x as f64 / box_w as f64 * tex.width as f64) as u32;
                    let ty = (y as f64 / box_h as f64 * tex.height as f64) as u32;
                    let p = tex.pixel(
                        tx.min(tex.width.saturating_sub(1)),
                        ty.min(tex.height.saturating_sub(1)),
                    );
                    panel[(y * box_w + x) as usize] =
                        ((p[2] as u32) << 16) | ((p[1] as u32) << 8) | p[0] as u32;
                }
            }
        }
    }
    // A border so the box reads against any map.
    for y in 0..box_h {
        for x in 0..box_w {
            let edge = x < 2 || y < 2 || x + 2 >= box_w || y + 2 >= box_h;
            if edge {
                panel[(y * box_w + x) as usize] = BORDER;
            }
        }
    }
    // The text, in the game's font: the styled one if it exists, else the first
    // the game has. A Windows font name ("Arial") has no glyphs in the data, so
    // the fallback is what a player sees.
    let font_slot = shared
        .fonts
        .keys()
        .copied()
        .find(|slot| {
            style
                .text_font
                .0
                .eq_ignore_ascii_case(&font_name(*slot, shared))
        })
        .or_else(|| shared.fonts.keys().copied().next());
    if let Some(slot) = font_slot {
        if let Some(font) = shared.fonts.get(&slot) {
            let mut canvas = gmgfx::canvas::Canvas::new(box_w, box_h);
            for (i, px) in panel.iter().enumerate() {
                let at = i * 4;
                canvas.pixels[at] = (*px & 0xFF) as u8;
                canvas.pixels[at + 1] = ((*px >> 8) & 0xFF) as u8;
                canvas.pixels[at + 2] = ((*px >> 16) & 0xFF) as u8;
                canvas.pixels[at + 3] = 255;
            }
            let ink = style.text_font.2 & 0x00FF_FFFF;
            let rgba = [(ink >> 16) as u8, (ink >> 8) as u8, ink as u8, 255];
            let mut y = 10.0;
            for line in message.text.lines() {
                gmgfx::text::draw_text(&mut canvas, font, line, 10.0, y, rgba);
                y += 14.0;
            }
            for (i, caption) in message.buttons.iter().enumerate() {
                let at = (box_h - 26) as f64;
                gmgfx::text::draw_text(
                    &mut canvas,
                    font,
                    caption,
                    30.0 + i as f64 * 100.0,
                    at,
                    rgba,
                );
            }
            for (i, px) in canvas.pixels.chunks_exact(4).enumerate() {
                panel[i] = ((px[2] as u32) << 16) | ((px[1] as u32) << 8) | px[0] as u32;
            }
        }
    }
    for y in 0..box_h.min(h - y0) {
        for x in 0..box_w.min(w - x0) {
            buffer[((y0 + y) * w + x0 + x) as usize] = panel[(y * box_w + x) as usize];
        }
    }
    // One strip per button, along the bottom, so a click's target is visible even
    // when the captions are not — and so a click can be answered with the button
    // it landed on rather than always the first.
    for (bx, by, bw, bh) in
        button_rects((x0, y0, box_w, box_h), message.buttons.len().max(1) as u32)
    {
        for y in by..(by + bh).min(y0 + box_h - 4) {
            for x in bx..(bx + bw).min(x0 + box_w - 4) {
                let edge = x < bx + 2 || y < by + 2 || x + 2 >= bx + bw || y + 2 >= by + bh;
                if edge {
                    buffer[(y * w + x) as usize] = BORDER;
                }
            }
        }
    }
}

/// The rectangle of each button, in the order they are shown. The host hit-tests
/// a click against these, so the layout is not duplicated between drawing and
/// answering.
fn button_rects(box_rect: (u32, u32, u32, u32), count: u32) -> Vec<(u32, u32, u32, u32)> {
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

/// Which button a click at `(x, y)` picks: 1-based, or 1 when it lands on the box
/// but not on a button, which is what a click anywhere on a message does.
fn button_at(box_rect: (u32, u32, u32, u32), count: u32, x: f64, y: f64) -> i32 {
    for (i, (bx, by, bw, bh)) in button_rects(box_rect, count).into_iter().enumerate() {
        let inside =
            x >= bx as f64 && x < (bx + bw) as f64 && y >= by as f64 && y < (by + bh) as f64;
        if inside {
            return i as i32 + 1;
        }
    }
    1
}

/// The name the game's font table gives a slot, for matching `message_text_font`.
fn font_name(slot: i32, shared: &Shared) -> String {
    shared
        .fonts
        .get(&slot)
        .map(|f| f.name.clone())
        .unwrap_or_default()
}

/// Write the buffer out as a PNG, which is `gmgfx`'s writer: the box may have to
/// be looked at by a person, and a PPM would need converting first.
fn write_shot(buffer: &[u32], w: u32, h: u32, path: &str) {
    let mut canvas = gmgfx::canvas::Canvas::new(w, h);
    for (i, px) in buffer.iter().enumerate() {
        let at = i * 4;
        if at + 3 < canvas.pixels.len() {
            // The buffer is 0RGB; the canvas is BGRA.
            canvas.pixels[at] = (*px & 0xFF) as u8;
            canvas.pixels[at + 1] = ((*px >> 8) & 0xFF) as u8;
            canvas.pixels[at + 2] = ((*px >> 16) & 0xFF) as u8;
            canvas.pixels[at + 3] = 255;
        }
    }
    let _ = canvas.save_png(path, 1);
}

/// What the host needs from the running binary: the window, the frame buffer it
/// presents, and how big that buffer is.
#[derive(Clone)]
pub struct Shared {
    pub window: Arc<Mutex<Option<Window>>>,
    pub buffer: Arc<Mutex<Vec<u32>>>,
    pub size: Arc<Mutex<(u32, u32)>>,
    /// Where to write the box the first time one is drawn, for looking at. This
    /// is how the drawing is verified without a player to click.
    pub shot: Arc<Mutex<Option<String>>>,
    /// The game's fonts, so the message's own text is drawn with real glyphs.
    pub fonts: Arc<std::collections::BTreeMap<i32, gmdata::font::Font>>,
    /// The game's backgrounds, for the panel the game asked for
    /// (`message_background(Dialoger)`).
    pub backgrounds: Arc<std::collections::BTreeMap<u32, gmgfx::texture::Texture>>,
    /// The panel and the fonts the game set, as `message_background`,
    /// `message_size` and `message_text_font` last left them.
    pub style: Arc<Mutex<gmrt::message::Style>>,
}

#[derive(Debug)]
pub struct WindowHost {
    shared: Shared,
    /// The messages shown so far, for a run that wants to say what was asked.
    pub seen: Vec<String>,
}

impl WindowHost {
    pub fn new(shared: Shared) -> Self {
        WindowHost {
            shared,
            seen: Vec::new(),
        }
    }

    /// Draw the box and take the button the player picks. `None` when there is no
    /// window (headless), which is the caller's cue to answer itself.
    fn run(&mut self, message: &Message) -> Option<Answer> {
        // The box is drawn whether or not there is a window: a headless run with
        // `--message-shot` writes it out, which is how the drawing is checked.
        let mut window = self.shared.window.lock();
        let (w, h) = *self.shared.size.lock();
        // The game says how big its box is and what to draw it with.
        let style = self.shared.style.lock().clone();
        let box_w = style.width.min(w.saturating_sub(20)).max(40);
        let box_h = style.height.min(h).max(40);
        let x0 = (w - box_w) / 2;
        let y0 = (h - box_h) / 2;
        {
            let mut buffer = self.shared.buffer.lock();
            if buffer.len() != (w * h) as usize {
                buffer.resize((w * h) as usize, 0);
            }
            draw_box(
                &mut buffer,
                w,
                h,
                (x0, y0, box_w, box_h),
                message,
                &style,
                &self.shared,
            );
        }
        if let Some(path) = self.shared.shot.lock().take() {
            write_shot(&self.shared.buffer.lock(), w, h, &path);
        }

        let window = window.as_mut()?;
        let _ = window.update_with_buffer(&self.shared.buffer.lock(), w as usize, h as usize);

        // Wait for the player, as the runner's modal loop does: a click answers
        // the button it landed on, and a prompt takes what is typed.
        let started = Instant::now();
        let box_rect = (x0, y0, box_w, box_h);
        let count = message.buttons.len().max(1) as u32;
        let mut typed = message.default.clone();
        loop {
            if !window.is_open() {
                return Some(Answer::button(0));
            }
            let keys = window.get_keys_pressed(minifb::KeyRepeat::No);
            let clicked = window.get_mouse_down(MouseButton::Left);
            let enter = keys
                .iter()
                .any(|k| matches!(k, Key::Enter | Key::NumPadEnter));
            let escape = keys.iter().any(|k| matches!(k, Key::Escape));
            if message.input.is_some() {
                // A prompt: digits, letters, backspace, then Enter. Shift
                // decides the letter's case, as WM_CHAR does in the runner.
                let shift = window.is_key_down(Key::LeftShift) || window.is_key_down(Key::RightShift);
                for key in &keys {
                    if *key == Key::Backspace {
                        typed.pop();
                    } else if let Some(ch) = keys::typed_char(*key, shift) {
                        if message.input == Some(gmrt::message::Input::Number)
                            && !ch.is_ascii_digit()
                            && ch != '-'
                        {
                            continue;
                        }
                        typed.push(ch);
                    }
                }
                if enter {
                    return Some(Answer {
                        button: 1,
                        text: typed,
                    });
                }
                if !keys.is_empty() {
                    // Show what has been typed, so the player can see it.
                    let mut buffer = self.shared.buffer.lock();
                    let line = format!("{}{}", message.text, typed);
                    if let Some(font) = self.shared.fonts.values().next() {
                        let mut canvas = gmgfx::canvas::Canvas::new(w, h);
                        for (i, px) in buffer.iter().enumerate() {
                            let at = i * 4;
                            canvas.pixels[at] = (*px & 0xFF) as u8;
                            canvas.pixels[at + 1] = ((*px >> 8) & 0xFF) as u8;
                            canvas.pixels[at + 2] = ((*px >> 16) & 0xFF) as u8;
                            canvas.pixels[at + 3] = 255;
                        }
                        gmgfx::text::draw_text(
                            &mut canvas,
                            font,
                            &line,
                            x0 as f64 + 10.0,
                            y0 as f64 + 30.0,
                            [0, 0, 0, 255],
                        );
                        for (i, px) in canvas.pixels.chunks_exact(4).enumerate() {
                            buffer[i] =
                                ((px[2] as u32) << 16) | ((px[1] as u32) << 8) | px[0] as u32;
                        }
                    }
                    let _ = window.update_with_buffer(&buffer, w as usize, h as usize);
                }
            } else if clicked {
                let (mx, my) = window
                    .get_mouse_pos(minifb::MouseMode::Discard)
                    .unwrap_or((0.0, 0.0));
                return Some(Answer {
                    button: button_at(box_rect, count, mx as f64, my as f64),
                    text: message.default.clone(),
                });
            } else if enter || keys.iter().any(|k| *k == Key::Space) {
                return Some(Answer::button(1));
            }
            if escape {
                return Some(Answer::button(0));
            }
            // Nobody has answered in half a minute: the window is up but the
            // player is not there, so the box gives its first button rather than
            // holding the game for ever.
            if started.elapsed() > Duration::from_secs(30) {
                return Some(Answer::button(1));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

impl MessageHost for WindowHost {
    fn ask(&mut self, message: &Message) -> Answer {
        self.seen.push(message.text.clone());
        match self.run(message) {
            Some(answer) => answer,
            // No window: the first button, or the game's own default for a
            // prompt, so a headless run behaves like the auto host.
            None => Answer {
                button: 1,
                text: message.default.clone(),
            },
        }
    }
}

impl std::fmt::Debug for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Shared")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A click picks the button it landed on, which is what an extended message
    /// needs: `show_message_ext` returns 1, 2 or 3.
    #[test]
    fn a_click_picks_the_button_under_it() {
        let box_rect = (100, 100, 300, 120);
        let rects = button_rects(box_rect, 3);
        assert_eq!(rects.len(), 3, "one rectangle per button");
        for (i, (bx, by, bw, bh)) in rects.iter().enumerate() {
            let centre = (*bx as f64 + *bw as f64 / 2.0, *by as f64 + *bh as f64 / 2.0);
            assert_eq!(
                button_at(box_rect, 3, centre.0, centre.1),
                i as i32 + 1,
                "button {}",
                i + 1
            );
        }
        // A click that misses every button, and a box with no buttons at all,
        // both answer the first.
        assert_eq!(button_at(box_rect, 3, 5.0, 5.0), 1);
        assert_eq!(button_at(box_rect, 1, 5.0, 5.0), 1);
    }

    /// The buttons sit inside the box and do not overlap.
    #[test]
    fn the_buttons_stay_inside_the_box() {
        let box_rect = (100, 100, 300, 120);
        let (x0, y0, w, h) = box_rect;
        let mut last_end = x0;
        for (bx, by, bw, bh) in button_rects(box_rect, 4) {
            assert!(bx >= x0 && bw > 0, "inside the box horizontally");
            assert!(by >= y0 && by + bh <= y0 + h, "inside the box vertically");
            assert!(bx >= last_end, "no overlap");
            last_end = bx + bw;
        }
        assert!(last_end <= x0 + w, "and the last one ends inside");
    }
}
