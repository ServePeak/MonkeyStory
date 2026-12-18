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

/// The form's own text inset. `FUN_004e2d60` positions the message label at
/// `(0x18, 0x10)` — 24px from the left and 16px from the top — and sizes it
/// `form_width - 0x30`. The old host used 10/10, which put dialogue over the
/// scroll's rolled edge and its banana icon.
const TEXT_PAD_X: u32 = 24;
const TEXT_PAD_Y: u32 = 16;
/// The label's bottom is kept above the button strip, and above the edit
/// control for a prompt.
const BUTTON_STRIP: u32 = 44;
const EDIT_HEIGHT: u32 = 22;
const EDIT_GAP: u32 = 12;

fn text_origin(rect: (u32, u32, u32, u32)) -> (f64, f64) {
    (
        rect.0 as f64 + TEXT_PAD_X as f64,
        rect.1 as f64 + TEXT_PAD_Y as f64,
    )
}

/// The input control of a `get_string`/`get_integer` form. The runner's layout
/// puts it above the button row, inset by the same left margin as the label.
fn edit_rect(rect: (u32, u32, u32, u32)) -> (u32, u32, u32, u32) {
    let (x0, y0, w, h) = rect;
    let top = y0 + h.saturating_sub(BUTTON_STRIP + EDIT_HEIGHT + EDIT_GAP);
    (
        x0 + TEXT_PAD_X,
        top,
        w.saturating_sub(TEXT_PAD_X * 2),
        EDIT_HEIGHT,
    )
}

/// The surface a box is composed on, kept between draws (D15). It is resized
/// and refilled in place, so a box that opens and then repaints on every
/// keystroke of a prompt allocates nothing after the first draw.
#[derive(Debug)]
pub(crate) struct Scratch {
    canvas: gmgfx::canvas::Canvas,
}

impl Scratch {
    pub(crate) fn new() -> Self {
        Scratch {
            canvas: gmgfx::canvas::Canvas::new(0, 0),
        }
    }
}

/// Draw the game's box over whatever the frame last put in the buffer: the
/// panel it asked for (`message_background`), its text in the game's own font,
/// and one strip per button.
pub(crate) fn draw_box(
    buffer: &mut [u32],
    w: u32,
    h: u32,
    (x0, y0, box_w, box_h): (u32, u32, u32, u32),
    message: &Message,
    style: &gmrt::message::Style,
    shared: &Shared,
    typed: Option<&str>,
    scratch: &mut Scratch,
) {
    const BORDER: u32 = 0x0020_2020;
    const BUTTON_FACE: u32 = 0x00D8_D8D8;
    // One surface for the panel, its text and its buttons, resized in place and
    // kept between draws. The old path allocated a `Vec<u32>` panel, converted
    // it into a box-sized canvas, converted back, then allocated a whole-window
    // canvas and round-tripped the entire frame buffer through it — about
    // 1.4 MB of transient allocation per keystroke of a prompt.
    let canvas = &mut scratch.canvas;
    canvas.resize(box_w, box_h);
    // With a background the game named, the box is that image over the
    // frame: seed the surface from the frame rect so transparent texels
    // keep the pixels beneath (background87's stored RGB under alpha 0
    // is junk). Only the no-background fallback gets invented ground.
    let tex = style.background.and_then(|slot| {
        shared
            .backgrounds
            .get(&(slot as u32))
            .filter(|t| t.width > 0 && t.height > 0)
    });
    let border = [
        (BORDER & 0xFF) as u8,
        ((BORDER >> 8) & 0xFF) as u8,
        ((BORDER >> 16) & 0xFF) as u8,
        255,
    ];
    match tex {
        Some(tex) => {
            let copy_w = box_w.min(w.saturating_sub(x0)) as usize;
            for y in 0..box_h as usize {
                let src_y = y0 as usize + y;
                if src_y >= h as usize {
                    break;
                }
                let row = src_y * w as usize + x0 as usize;
                let src = &buffer[row..row + copy_w];
                let dst =
                    &mut canvas.pixels[y * box_w as usize * 4..y * box_w as usize * 4 + copy_w * 4];
                for (d, s) in dst.chunks_exact_mut(4).zip(src.iter()) {
                    d[0] = (*s & 0xFF) as u8;
                    d[1] = ((*s >> 8) & 0xFF) as u8;
                    d[2] = ((*s >> 16) & 0xFF) as u8;
                    d[3] = 255;
                }
            }
            let stride = tex.width as usize * 4;
            let px = tex.pixels();
            if px.len() >= tex.height as usize * stride {
                let row_bytes = box_w as usize * 4;
                for y in 0..box_h as usize {
                    let ty = ((y as f64 / box_h as f64 * tex.height as f64) as u32)
                        .min(tex.height.saturating_sub(1)) as usize;
                    let src = &px[ty * stride..ty * stride + stride];
                    let dst = &mut canvas.pixels[y * row_bytes..(y + 1) * row_bytes];
                    for x in 0..box_w as usize {
                        let tx = ((x as f64 / box_w as f64 * tex.width as f64) as u32)
                            .min(tex.width.saturating_sub(1))
                            as usize;
                        let src_px = &src[tx * 4..tx * 4 + 4];
                        if src_px[3] != 0 {
                            dst[x * 4..x * 4 + 4].copy_from_slice(src_px);
                        }
                    }
                }
            }
        }
        None => {
            canvas.fill_gm_colour(0x00F0_F0F0);
            // A border so the fallback box reads against any map.
            for y in 0..box_h {
                for x in 0..box_w {
                    let edge = x < 2 || y < 2 || x + 2 >= box_w || y + 2 >= box_h;
                    if edge {
                        let at = ((y * box_w + x) * 4) as usize;
                        canvas.pixels[at..at + 4].copy_from_slice(&border);
                    }
                }
            }
        }
    }
    // The message label and the edit buffer are separate form controls. The
    // old host concatenated them and drew the result at 10,10, which put the
    // text over the scroll edge and made a typed default look like part of the
    // prompt (`Username:0`). Draw the label at the form's 24/16 inset and, for
    // a prompt, put the value in its own edit control above the buttons.
    if let Some(font) = select_font(shared, &style.text_font.0) {
        let rgba = colour(style.text_font.2);
        let (tx, ty) = text_origin((x0, y0, box_w, box_h));
        let line_h = gmgfx::text::line_height(font);
        let step = line_h.max(12.0) + 2.0;
        let edit = edit_rect((x0, y0, box_w, box_h));
        let text_bottom = if typed.is_some() {
            (edit.1 - y0) as f64 - 4.0
        } else {
            (box_h - BUTTON_STRIP) as f64
        };
        let mut y = ty - y0 as f64;
        for line in wrap_text(
            font,
            &message.text,
            box_w.saturating_sub(TEXT_PAD_X * 2) as f64,
        ) {
            if y + step > text_bottom {
                break;
            }
            gmgfx::text::draw_text(canvas, font, &line, tx - x0 as f64, y, rgba);
            y += step;
        }
        if let Some(value) = typed {
            // A real edit control: light field, dark one-pixel border, text
            // vertically centred. Its coordinates are relative to the panel.
            let (ex, ey, ew, eh) = edit;
            let (rx, ry) = (ex - x0, ey - y0);
            for py in 0..eh {
                for px in 0..ew {
                    let edge = px == 0 || py == 0 || px + 1 == ew || py + 1 == eh;
                    let at = ((ry + py) * box_w + rx + px) as usize * 4;
                    if at + 3 < canvas.pixels.len() {
                        let c: u32 = if edge { BORDER } else { 0x00FF_FFFF };
                        canvas.pixels[at] = (c & 0xFF) as u8;
                        canvas.pixels[at + 1] = ((c >> 8) & 0xFF) as u8;
                        canvas.pixels[at + 2] = ((c >> 16) & 0xFF) as u8;
                        canvas.pixels[at + 3] = 255;
                    }
                }
            }
            let ty = ry as f64 + (eh as f64 - line_h) / 2.0;
            gmgfx::text::draw_text(canvas, font, value, rx as f64 + 6.0, ty, rgba);
        }
    }

    // Buttons are real controls, not just hit-test outlines. A plain
    // show_message/get_string has one implicit OK; show_message_ext supplies
    // its own captions (with GM's `&` mnemonic marker removed). They are drawn
    // into the same surface as the panel, in box coordinates.
    let labels = button_labels(message);
    let rects = button_rects((x0, y0, box_w, box_h), labels.len() as u32);
    let font = select_font(shared, &style.button_font.0)
        .or_else(|| select_font(shared, &style.text_font.0));
    let ink = colour(style.button_font.2);
    let face = [
        (BUTTON_FACE & 0xFF) as u8,
        ((BUTTON_FACE >> 8) & 0xFF) as u8,
        ((BUTTON_FACE >> 16) & 0xFF) as u8,
        255,
    ];
    for ((bx, by, bw, bh), caption) in rects.iter().zip(labels.iter()) {
        // The rects are in surface coordinates; this canvas starts at the box.
        let (bx, by) = (bx.saturating_sub(x0), by.saturating_sub(y0));
        for y in by..(by + bh).min(box_h) {
            for x in bx..(bx + bw).min(box_w) {
                let edge = x < bx + 2 || y < by + 2 || x + 2 >= bx + bw || y + 2 >= by + bh;
                let at = ((y * box_w + x) * 4) as usize;
                let px = if edge { border } else { face };
                canvas.pixels[at..at + 4].copy_from_slice(&px);
            }
        }
        if let Some(font) = font {
            // The measure walk alone; drawing a caption into a throwaway
            // canvas just to read its width walked the same glyphs twice.
            let text_w = gmgfx::text::text_width(font, caption);
            let line_h = gmgfx::text::line_height(font);
            let tx = bx as f64 + (*bw as f64 - text_w) / 2.0;
            let ty = by as f64 + (*bh as f64 - line_h) / 2.0;
            gmgfx::text::draw_text(canvas, font, caption, tx, ty, ink);
        }
    }
    // Only the box rectangle reaches the window buffer; the rest of the frame
    // is untouched, as it was when the whole buffer was round-tripped.
    for y in 0..box_h.min(h - y0) {
        let src_start = (y * box_w * 4) as usize;
        let src_end = src_start + (box_w.min(w - x0) * 4) as usize;
        let dst_start = ((y0 + y) * w + x0) as usize;
        for (i, px) in canvas.pixels[src_start..src_end]
            .chunks_exact(4)
            .enumerate()
        {
            buffer[dst_start + i] = ((px[2] as u32) << 16) | ((px[1] as u32) << 8) | px[0] as u32;
        }
    }
}

/// The captions the message actually shows. A plain message has one implicit
/// button even though `Message.buttons` is empty.
fn button_labels(message: &Message) -> Vec<String> {
    if message.buttons.is_empty() {
        vec!["OK".to_string()]
    } else {
        message
            .buttons
            .iter()
            .map(|caption| caption.trim_start_matches('&').to_string())
            .collect()
    }
}

/// Pick the font the style names, or the first font the game has when the name
/// is a Windows face that has no glyphs in the data.
pub(crate) fn select_font<'a>(shared: &'a Shared, wanted: &str) -> Option<&'a gmdata::font::Font> {
    // Compare against the borrowed name; the old lookup cloned every font's
    // name `String` once per candidate on each box draw.
    shared
        .fonts
        .values()
        .find(|font| wanted.eq_ignore_ascii_case(&font.name))
        .or_else(|| shared.fonts.values().next())
        .map(|font| &**font)
}

/// GM stores colours as 0x00BBGGRR; the canvas is BGRA.
fn colour(value: u32) -> [u8; 4] {
    let value = value & 0x00FF_FFFF;
    [(value >> 16) as u8, (value >> 8) as u8, value as u8, 255]
}

/// The rectangle of each button, in the order they are shown. The host hit-tests
/// a click against these, so the layout is not duplicated between drawing and
/// answering.
pub(crate) fn button_rects(
    box_rect: (u32, u32, u32, u32),
    count: u32,
) -> Vec<(u32, u32, u32, u32)> {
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

/// Break a message into lines that fit `max_width` in the game's font,
/// preserving the game's explicit line breaks and words. The measure pass is
/// the same glyph-advance walk `draw_text` uses, so the wrap and the ink agree.
pub(crate) fn wrap_text(font: &gmdata::font::Font, text: &str, max_width: f64) -> Vec<String> {
    // Glyph advances are additive, so a candidate measures as the line plus a
    // space plus the word: no formatted `String` per word, and no canvas.
    let space = gmgfx::text::text_width(font, " ");
    let mut out = Vec::new();
    for paragraph in text.split('\n') {
        if paragraph.is_empty() {
            out.push(String::new());
            continue;
        }
        let mut line = String::new();
        let mut width = 0.0;
        for word in paragraph.split(' ') {
            let word_width = gmgfx::text::text_width(font, word);
            let candidate = if line.is_empty() {
                word_width
            } else {
                width + space + word_width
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
                width = word_width;
            }
        }
        out.push(line);
    }
    out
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
    pub window: Arc<Mutex<Option<Box<Window>>>>,
    pub buffer: Arc<Mutex<Vec<u32>>>,
    pub size: Arc<Mutex<(u32, u32)>>,
    /// Where to write the box the first time one is drawn, for looking at. This
    /// is how the drawing is verified without a player to click.
    pub shot: Arc<Mutex<Option<String>>>,
    /// The game's fonts, so the message's own text is drawn with real glyphs.
    pub fonts: Arc<std::collections::BTreeMap<i32, std::sync::Arc<gmdata::font::Font>>>,
    /// The game's backgrounds, for the panel the game asked for
    /// (`message_background(Dialoger)`).
    pub backgrounds: Arc<gmgfx::texture::BackgroundTable>,
    /// The game's sprite textures, for the cursor blit over the box: the
    /// sim is suspended inside `ask`, so cursorobject's Step never moves
    /// it and the OS pointer is hidden inside the client area.
    pub textures: Arc<gmgfx::texture::SpriteTable>,
    /// The cursor to blit: (sprite, frame, origin), refreshed by the main
    /// loop each frame from the live cursorobject (sprite 96 default).
    pub cursor: Arc<Mutex<Option<(i32, usize, (f64, f64))>>>,
    /// The panel and the fonts the game set, as `message_background`,
    /// `message_size` and `message_text_font` last left them.
    pub style: Arc<Mutex<gmrt::message::Style>>,
}

/// Accept a click only after the button that opened a message has been
/// released. `get_mouse_down` is level-triggered, not an edge, so the NPC click
/// that called `show_message` would otherwise answer its own box on the first
/// poll and the chat/death notice would never be seen.
#[derive(Debug)]
struct ClickGate {
    armed: bool,
}

impl ClickGate {
    fn new(opening_down: bool) -> Self {
        ClickGate {
            armed: !opening_down,
        }
    }

    /// Feed the current button state; true only for a fresh click after the
    /// opening press has come back up.
    fn update(&mut self, down: bool) -> bool {
        if !self.armed {
            if !down {
                self.armed = true;
            }
            return false;
        }
        down
    }
}

#[derive(Debug)]
pub struct WindowHost {
    shared: Shared,
    /// The messages shown so far, for a run that wants to say what was asked.
    pub seen: Vec<String>,
    /// The surface the last box was composed on, reused by the next draw.
    scratch: Scratch,
}

impl WindowHost {
    /// A window host over the given shared front-end state.
    pub fn new(shared: Shared) -> Self {
        WindowHost {
            shared,
            seen: Vec::new(),
            scratch: Scratch::new(),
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
        // Clamp to the surface after the minimum, or a tiny window makes
        // `w - box_w` underflow (and `draw_box` indexes past the buffer).
        let box_w = style.width.max(40).min(w.saturating_sub(20)).max(1);
        let box_h = style.height.max(40).min(h).max(1);
        let x0 = w.saturating_sub(box_w) / 2;
        let y0 = h.saturating_sub(box_h) / 2;
        let mut typed = message.default.clone();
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
                message.input.map(|_| typed.as_str()),
                &mut self.scratch,
            );
        }
        if let Some(path) = self.shared.shot.lock().take() {
            write_shot(&self.shared.buffer.lock(), w, h, &path);
        }

        let window = window.as_mut()?;
        let _ = window.update_with_buffer(&self.shared.buffer.lock(), w as usize, h as usize);
        crate::metal_view_draw(window);

        // Wait for the player, as the runner's modal loop does: a click answers
        // the button it landed on, and a prompt takes what is typed.
        let box_rect = (x0, y0, box_w, box_h);
        let count = button_labels(message).len() as u32;
        // The click that opened this box is still physically down when the
        // modal loop starts. Without this gate the host treated it as the
        // answer to its own message, so NPC chat/death notices flashed and
        // vanished. Do not accept a click until the opening button is released.
        let mut click_gate = ClickGate::new(window.get_mouse_down(MouseButton::Left));
        // Bug 2 (modal loop): MouseMode::Discard is None off-window, which
        // used to read (0,0). Keep the last in-window position and reuse it
        // while off-window, exactly like the main loop.
        let mut last_mouse: Option<(f32, f32)> = None;
        // Bug 3 (modal loop): hide the OS cursor only inside the client
        // area; show it over the title bar / outside. State-tracked: Windows
        // ShowCursor is a counter and must not be called every poll.
        let mut cursor_visible: Option<bool> = None;
        // The box as composed, so the cursor blit can be undone each move
        // (blitting onto the presented buffer in place would trail).
        let mut pristine: Option<(u32, u32, u32, u32, Vec<u32>)> = None;
        let mut last_cursor: Option<(f32, f32)> = None;
        loop {
            if !window.is_open() {
                return Some(Answer::button(0));
            }
            // minifb only processes X11/Win32/Cocoa events inside update; the
            // old loop polled keys without pumping, so a prompt (Load's
            // username, get_string) never saw a keystroke at all.
            {
                // Pump events only. `update` runs the platform's input pump
                // without handing the window a buffer, so nothing is
                // re-uploaded and nothing is redrawn: the box on screen is
                // already this loop's picture. `update_with_buffer` here (the
                // obvious call) restaged the whole surface on every pass of a
                // loop that spins thousands of times a second.
                window.update();
                // Yield the CPU between polls. The box only changes on a
                // keystroke or a click, both of which arrive on their own
                // schedule; without the sleep this loop is a hard spin.
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            let keys = window.get_keys_pressed(minifb::KeyRepeat::No);
            let clicked = click_gate.update(window.get_mouse_down(MouseButton::Left));
            let enter = keys
                .iter()
                .any(|k| matches!(k, Key::Enter | Key::NumPadEnter));
            let escape = keys.iter().any(|k| matches!(k, Key::Escape));
            if message.input.is_some() {
                // A prompt: digits, letters, backspace, then Enter. Shift
                // decides the letter's case, as WM_CHAR does in the runner.
                let shift =
                    window.is_key_down(Key::LeftShift) || window.is_key_down(Key::RightShift);
                let mut edited = false;
                for key in &keys {
                    if *key == Key::Backspace {
                        typed.pop();
                        edited = true;
                    } else if let Some(ch) = keys::typed_char(*key, shift) {
                        if message.input == Some(gmrt::message::Input::Number)
                            && !ch.is_ascii_digit()
                            && ch != '-'
                        {
                            continue;
                        }
                        typed.push(ch);
                        edited = true;
                    }
                }
                if enter {
                    return Some(Answer {
                        button: 1,
                        text: typed,
                    });
                }
                if edited {
                    // Repaint the whole box, not just the new line. Drawing the
                    // shorter buffer over the old one left the deleted glyphs on
                    // screen, so Backspace looked broken even though the string
                    // had changed.
                    let mut buffer = self.shared.buffer.lock();
                    draw_box(
                        &mut buffer,
                        w,
                        h,
                        box_rect,
                        message,
                        &style,
                        &self.shared,
                        Some(&typed),
                        &mut self.scratch,
                    );
                    let _ = window.update_with_buffer(&buffer, w as usize, h as usize);
                    crate::metal_view_draw(window);
                }
                if edited {
                    // The buffer changed: the saved pristine box is stale.
                    pristine = None;
                    last_cursor = None;
                }
                if clicked {
                    let (mx, my) = modal_mouse(window, &mut last_mouse, &mut cursor_visible);
                    // The OK control is a real target now; clicking the box
                    // outside it still accepts, as a GM message form does.
                    if mx >= x0 as f32
                        && mx < (x0 + box_w) as f32
                        && my >= y0 as f32
                        && my < (y0 + box_h) as f32
                    {
                        return Some(Answer {
                            button: button_at(box_rect, count, mx as f64, my as f64),
                            text: typed,
                        });
                    }
                }
            } else if clicked {
                let (mx, my) = modal_mouse(window, &mut last_mouse, &mut cursor_visible);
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
            // Cursor over the box: the sim is suspended in `ask`, so
            // cursorobject never steps and the OS pointer is hidden
            // inside the client area. Composite the sprite at the live
            // mouse position over the pristine box, once per move.
            let (mx, my) = modal_mouse(window, &mut last_mouse, &mut cursor_visible);
            if last_mouse.is_some() && last_cursor != Some((mx, my)) {
                last_cursor = Some((mx, my));
                let mut buffer = self.shared.buffer.lock();
                if pristine.is_none() {
                    let (x0u, y0u, bw, bh) = box_rect;
                    let (cw, ch) = (bw.min(w - x0u), bh.min(h - y0u));
                    let mut copy = Vec::with_capacity((cw * ch) as usize);
                    for y in y0u..(y0u + ch) {
                        let row = (y * w + x0u) as usize;
                        copy.extend_from_slice(&buffer[row..row + cw as usize]);
                    }
                    pristine = Some((x0u, y0u, cw, ch, copy));
                }
                if let Some((px0, py0, pw, ph, base)) = &pristine {
                    for y in 0..*ph {
                        let row = ((py0 + y) * w + px0) as usize;
                        let src = (y * pw) as usize;
                        buffer[row..row + *pw as usize]
                            .copy_from_slice(&base[src..src + *pw as usize]);
                    }
                    let cursor = *self.shared.cursor.lock();
                    if let Some((sprite, frame, origin)) = cursor {
                        if let Some(tex) = self
                            .shared
                            .textures
                            .get(&sprite)
                            .and_then(|frames| frames.get(frame))
                        {
                            blit_cursor_0rgb(&mut buffer, w, h, tex, origin, mx, my);
                        }
                    }
                }
                let _ = window.update_with_buffer(&buffer, w as usize, h as usize);
                crate::metal_view_draw(window);
            }
            // The runner's message pump waits for the player; it has no
            // timeout. A death notice that answered itself after 30 seconds
            // respawned the player without the click the game requires.
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

/// Blit a sprite texture (BGRA with alpha) onto the 0RGB window buffer at
/// `(mx, my)` minus the sprite origin, alpha-blending like the canvas's
/// normal draw. The modal loop's cursor composite: the game's cursorobject
/// cannot step while the sim is suspended in `ask`.
fn blit_cursor_0rgb(
    buffer: &mut [u32],
    w: u32,
    h: u32,
    tex: &gmgfx::texture::Texture,
    origin: (f64, f64),
    mx: f32,
    my: f32,
) {
    let (tw, th) = (tex.width as i64, tex.height as i64);
    if tw == 0 || th == 0 {
        return;
    }
    let px = tex.pixels();
    let x0 = (mx as f64 - origin.0).round() as i64;
    let y0 = (my as f64 - origin.1).round() as i64;
    for ty in 0..th {
        let y = y0 + ty;
        if y < 0 || y >= h as i64 {
            continue;
        }
        for tx in 0..tw {
            let x = x0 + tx;
            if x < 0 || x >= w as i64 {
                continue;
            }
            let at = ((ty * tw + tx) * 4) as usize;
            let a = px[at + 3] as u32;
            if a == 0 {
                continue;
            }
            let dst = &mut buffer[(y as u32 * w + x as u32) as usize];
            let (b, g, r) = (px[at] as u32, px[at + 1] as u32, px[at + 2] as u32);
            let blend = |src: u32, dst: u32| ((src * a + dst * (255 - a)) / 255) & 0xFF;
            let out = *dst;
            let (ob, og, or) = (out & 0xFF, (out >> 8) & 0xFF, (out >> 16) & 0xFF);
            *dst = blend(b, ob) | (blend(g, og) << 8) | (blend(r, or) << 16);
        }
    }
}

/// The modal loop's mouse position (bugs 2+3): raw coordinates via
/// `MouseMode::Pass`; the last in-window position is kept while the cursor
/// is outside, and OS-cursor visibility is driven only on change.
fn modal_mouse(
    window: &mut minifb::Window,
    last_mouse: &mut Option<(f32, f32)>,
    cursor_visible: &mut Option<bool>,
) -> (f32, f32) {
    // Prefer the live OS cursor on Windows (main-loop follow-up): minifb's
    // cached sample only refreshes inside update(), which this loop does
    // pump — but a direct GetCursorPos read cannot go stale over the
    // title bar (negative client y there).
    let raw = crate::windows_cursor_client_pos(window)
        .or_else(|| window.get_mouse_pos(minifb::MouseMode::Pass));
    let (w, h) = window.get_size();
    let inside =
        matches!(raw, Some((x, y)) if x >= 0.0 && y >= 0.0 && x < w as f32 && y < h as f32);
    let want_visible = !inside;
    if *cursor_visible != Some(want_visible) {
        crate::set_os_cursor_visible(window, want_visible);
        *cursor_visible = Some(want_visible);
    }
    if inside {
        if let Some(p) = raw {
            *last_mouse = Some(p);
        }
    }
    last_mouse.unwrap_or((0.0, 0.0))
}

impl MessageHost for WindowHost {
    fn set_style(&mut self, style: &gmrt::message::Style) {
        *self.shared.style.lock() = style.clone();
    }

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

    /// Kills: treating the level-triggered button that opened the box as its
    /// answer. That made NPC chat and the death notice disappear instantly.
    #[test]
    fn the_click_that_opens_a_message_does_not_answer_it() {
        let mut gate = ClickGate::new(true);
        assert!(!gate.update(true), "the opening press is ignored");
        assert!(!gate.update(false), "release only arms the gate");
        assert!(gate.update(true), "a later click answers");
    }

    /// Kills: a zero-button box producing a phantom rect (the strip math
    /// divides by `count + 1`), and a single OK button sitting off-centre.
    #[test]
    fn button_layout_edges() {
        assert!(
            button_rects((100, 100, 300, 120), 0).is_empty(),
            "no buttons, no rects"
        );
        let one = button_rects((100, 100, 300, 120), 1);
        assert_eq!(one.len(), 1);
        let (bx, _, bw, _) = one[0];
        assert_eq!(bx + bw / 2, 100 + 150, "a lone button is centred");
        // Bottom-anchored strip: height 22, top 32px above the box bottom.
        assert_eq!(one[0].1, 100 + 120 - 32);
        assert_eq!(one[0].3, 22);
    }

    #[test]
    fn a_message_opened_with_the_button_up_accepts_the_next_click() {
        let mut gate = ClickGate::new(false);
        assert!(gate.update(true));
    }
}

#[cfg(test)]
mod button_label_tests {
    use super::*;

    /// Kills: drawing only the black button strip. A plain message and an input
    /// prompt have one implicit OK; `show_message_ext` carries the captions,
    /// with GM's `&` mnemonic marker removed.
    #[test]
    fn every_message_has_a_visible_button_caption() {
        assert_eq!(button_labels(&Message::message("hello")), vec!["OK"]);
        assert_eq!(
            button_labels(&Message::input("Username:", "", gmrt::message::Input::Text)),
            vec!["OK"]
        );
        assert_eq!(
            button_labels(&Message::extended("?", vec!["&Yes".into(), "&No".into()])),
            vec!["Yes", "No"]
        );
    }
}

#[cfg(test)]
mod layout_tests {
    use super::{edit_rect, text_origin, BUTTON_STRIP, TEXT_PAD_X, TEXT_PAD_Y};

    /// Kills: drawing dialogue at the box's top-left (`10,10` in the old
    /// host). The runner's message form (`FUN_004e2d60`) places the label at
    /// 24,16 and sizes it `width - 48`; the scroll's rolled edge and icon need
    /// that inset.
    #[test]
    fn the_message_label_uses_the_forms_inset() {
        let rect = (100, 50, 308, 121);
        assert_eq!(text_origin(rect), (100.0 + 24.0, 50.0 + 16.0));
        assert_eq!((TEXT_PAD_X, TEXT_PAD_Y), (24, 16));
    }

    /// The prompt's value is a separate edit control, not text appended to
    /// the label. It stays inside the panel and above the button strip.
    #[test]
    fn a_prompt_gets_a_separate_edit_control_above_the_buttons() {
        let rect = (100, 50, 308, 121);
        let edit = edit_rect(rect);
        assert_eq!(edit.0, rect.0 + TEXT_PAD_X);
        assert_eq!(edit.2, rect.2 - TEXT_PAD_X * 2);
        assert!(edit.1 > rect.1 + TEXT_PAD_Y);
        assert!(edit.1 + edit.3 <= rect.1 + rect.3 - BUTTON_STRIP + 1);
    }
}

#[cfg(test)]
mod cursor_blit_tests {
    use super::blit_cursor_0rgb;
    use gmgfx::texture::Texture;
    use std::sync::Arc;

    /// Kills: the modal cursor blit drawing at the wrong offset or with
    /// the alpha ignored. A 2x2 sprite with one opaque red texel and
    /// three transparent ones, origin (1,1), blitted at (5,5): the
    /// opaque texel lands at (4,4) and nothing else changes.
    #[test]
    fn the_cursor_lands_at_the_mouse_minus_origin() {
        // BGRA: opaque red at (0,0); the rest transparent.
        let tex = Texture::raw(
            2,
            2,
            Arc::from([
                0u8, 0, 255, 255, // (0,0) red, opaque
                9, 9, 9, 0, // (1,0) transparent
                9, 9, 9, 0, // (0,1)
                9, 9, 9, 0, // (1,1)
            ]),
        );
        let mut buf = vec![0x0012_3456u32; 8 * 8];
        blit_cursor_0rgb(&mut buf, 8, 8, &tex, (1.0, 1.0), 5.0, 5.0);
        assert_eq!(buf[4 * 8 + 4], 0x00FF_0000, "red at mouse - origin");
        let changed = buf.iter().filter(|p| **p != 0x0012_3456).count();
        assert_eq!(changed, 1, "transparent texels never touch the frame");
    }

    /// Kills: an off-surface blit panicking or wrapping on the clipped edges.
    #[test]
    fn the_cursor_clips_at_the_surface_edges() {
        let tex = Texture::raw(
            2,
            2,
            Arc::from([
                255u8, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255, 255, 0, 0, 255,
            ]),
        );
        let mut buf = vec![0u32; 4 * 4];
        // Origin (0,0) at (-1,-1): only the bottom-right texel lands, at (0,0).
        blit_cursor_0rgb(&mut buf, 4, 4, &tex, (0.0, 0.0), -1.0, -1.0);
        assert_eq!(buf[0], 0x0000_00FF, "BGRA blue texel at the clipped corner");
        // Entirely off-surface (rounds to 4,4 on a 4x4): nothing changes.
        let before = buf.clone();
        blit_cursor_0rgb(&mut buf, 4, 4, &tex, (0.0, 0.0), 3.5, 3.5);
        assert_eq!(buf, before, "an off-surface cursor is a no-op");
    }
}
