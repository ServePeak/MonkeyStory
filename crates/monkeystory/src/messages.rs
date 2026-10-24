//! The window's message host: the game's `show_message` boxes, drawn and waited
//! on the way the runner's modal loop does.
//!
//! The runtime calls this from inside the builtin that asked, so the frame is
//! still in progress; the box is therefore drawn into the same buffer the frame
//! uses, presented through the same window, and the host waits for a click or
//! Enter before it returns the button. A headless run has no window: it answers
//! the first button, so a sweep keeps its place.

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
                    let p = tex.pixel(tx.min(tex.width.saturating_sub(1)), ty.min(tex.height.saturating_sub(1)));
                    panel[(y * box_w + x) as usize] = ((p[2] as u32) << 16) | ((p[1] as u32) << 8) | p[0] as u32;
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
        .find(|slot| style.text_font.0.eq_ignore_ascii_case(&font_name(*slot, shared)))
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
                gmgfx::text::draw_text(&mut canvas, font, caption, 30.0 + i as f64 * 100.0, at, rgba);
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
    // One button strip per button, along the bottom, so a click's target is
    // visible even when the captions are not.
    let count = message.buttons.len().max(1) as u32;
    let strip = 90u32.min(box_w / (count + 1)).max(24);
    for i in 0..count {
        let total = count * strip + (count - 1) * 10;
        let bx = x0 + (box_w - total) / 2 + i * (strip + 10);
        let by = y0 + box_h - 32;
        for y in by..(by + 22).min(y0 + box_h - 4) {
            for x in bx..(bx + strip).min(x0 + box_w - 4) {
                let edge = x < bx + 2 || y < by + 2 || x + 2 >= bx + strip || y + 2 >= by + 22;
                if edge {
                    buffer[(y * w + x) as usize] = BORDER;
                }
            }
        }
    }
}

/// The name the game's font table gives a slot, for matching `message_text_font`.
fn font_name(slot: i32, shared: &Shared) -> String {
    shared.fonts.get(&slot).map(|f| f.name.clone()).unwrap_or_default()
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
    /// How long a headless run shows a box before it answers itself.
    pub headless_frames: Arc<Mutex<Option<u32>>>,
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
        WindowHost { shared, seen: Vec::new() }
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
            draw_box(&mut buffer, w, h, (x0, y0, box_w, box_h), message, &style, &self.shared);
        }
        if let Some(path) = self.shared.shot.lock().take() {
            write_shot(&self.shared.buffer.lock(), w, h, &path);
        }

        let window = window.as_mut()?;
        let _ = window.update_with_buffer(&self.shared.buffer.lock(), w as usize, h as usize);

        // Wait for the player, as the runner's modal loop does.
        let started = Instant::now();
        loop {
            if !window.is_open() {
                return Some(Answer::button(0));
            }
            let keys = window.get_keys_pressed(minifb::KeyRepeat::No);
            let clicked = window.get_mouse_down(MouseButton::Left);
            let enter = keys.iter().any(|k| matches!(k, Key::Enter | Key::Space | Key::NumPadEnter));
            let escape = keys.iter().any(|k| matches!(k, Key::Escape));
            if clicked || enter {
                return Some(Answer::button(1));
            }
            if escape {
                return Some(Answer::button(0));
            }
            // A headless run has no player; the caller says how long to wait.
            if let Some(frames) = *self.shared.headless_frames.lock() {
                if frames == 0 {
                    return Some(Answer::button(1));
                }
            }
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
            None => Answer { button: 1, text: message.default.clone() },
        }
    }
}

impl std::fmt::Debug for Shared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Shared")
    }
}
