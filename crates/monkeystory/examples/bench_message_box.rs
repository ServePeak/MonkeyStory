//! D15 harness: the message host's box draw.
//!
//! `messages::draw_box` used to build three surfaces per draw — a `Vec<u32>`
//! panel, a box-sized `Canvas` to draw text into, and a whole-window `Canvas`
//! for the buttons — and converted between them, twice over the full frame
//! buffer. It runs when a box opens and again on every keystroke of a prompt.
//!
//! This example keeps the old path beside the new one, asserts the bytes they
//! write are identical, and reports the allocation and time difference.

#[path = "../src/keys.rs"]
mod keys;
#[path = "../src/messages.rs"]
mod messages;

use gmrt::message::{Input, Message, Style};
use messages::Shared;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

struct Counting;
static ALLOCATED: AtomicUsize = AtomicUsize::new(0);

unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        ALLOCATED.fetch_add(layout.size(), Ordering::Relaxed);
        unsafe { std::alloc::System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        unsafe { std::alloc::System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: std::alloc::Layout, new_size: usize) -> *mut u8 {
        if new_size > layout.size() {
            ALLOCATED.fetch_add(new_size - layout.size(), Ordering::Relaxed);
        }
        unsafe { std::alloc::System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOC: Counting = Counting;

/// `messages.rs` calls this after presenting the window; a bench has none.
fn metal_view_draw(_win: &minifb::Window) {}

/// The modal loop's Windows cursor helpers (`main.rs`); off Windows these
/// are the non-Windows definitions — no window exists in this harness.
fn windows_cursor_client_pos(_win: &minifb::Window) -> Option<(f32, f32)> {
    None
}

fn set_os_cursor_visible(_win: &mut minifb::Window, _visible: bool) {}

const WIDTH: u32 = 640;
const HEIGHT: u32 = 480;

fn font() -> gmdata::font::Font {
    gmdata::font::Font {
        name: "Arial".into(),
        face: "Arial".into(),
        size: 10,
        bold: 0,
        italic: 0,
        first_char: 32,
        last_char: 127,
        tables: vec![
            vec![0; 256],
            vec![0; 256],
            vec![6; 256],
            vec![10; 256],
            vec![0; 256],
            vec![7; 256],
        ],
        atlas: gmdata::sprite::Bitmap::raw(32, 32, vec![255; 32 * 32].into()),
    }
}

fn panel_texture() -> gmgfx::texture::Texture {
    let mut pixels = Vec::with_capacity(16 * 16 * 4);
    for y in 0..16u32 {
        for x in 0..16u32 {
            pixels.extend_from_slice(&[(x * 16) as u8, (y * 16) as u8, 0x40, 0xFF]);
        }
    }
    gmgfx::texture::Texture::raw(16, 16, pixels.into())
}

fn shared() -> Shared {
    let fonts: std::collections::BTreeMap<i32, Arc<gmdata::font::Font>> =
        std::collections::BTreeMap::from([(0, Arc::new(font()))]);
    let backgrounds: gmgfx::texture::BackgroundTable =
        std::collections::BTreeMap::from([(85u32, panel_texture())]).into();
    Shared {
        window: Arc::new(Mutex::new(None)),
        buffer: Arc::new(Mutex::new(vec![0u32; (WIDTH * HEIGHT) as usize])),
        size: Arc::new(Mutex::new((WIDTH, HEIGHT))),
        shot: Arc::new(Mutex::new(None)),
        fonts: Arc::new(fonts),
        backgrounds: Arc::new(backgrounds),
        textures: Arc::new(gmgfx::texture::SpriteTable::new()),
        cursor: Arc::new(Mutex::new(None)),
        style: Arc::new(Mutex::new(Style::default())),
    }
}

fn style() -> Style {
    Style {
        background: Some(85),
        width: 356,
        height: 217,
        text_font: ("Arial".into(), 10, c_black(), 0),
        button_font: ("Arial".into(), 10, c_black(), 0),
        alpha: 1.0,
    }
}

fn c_black() -> u32 {
    0
}

fn message() -> Message {
    let mut message = Message::input(
        "A fairly long message that wraps across several lines of the box, so the \
         wrapping loop does real work on every draw.\nSecond line of the box.",
        "PlayerOne",
        Input::Text,
    );
    message.buttons = vec!["&Yes".into(), "&No".into()];
    message
}

/// The pre-D15 draw, kept here so the before/after are measured side by side.
fn old_draw_box(
    buffer: &mut [u32],
    w: u32,
    h: u32,
    (x0, y0, box_w, box_h): (u32, u32, u32, u32),
    message: &Message,
    style: &Style,
    shared: &Shared,
    typed: Option<&str>,
) {
    const BORDER: u32 = 0x0020_2020;
    const BUTTON_FACE: u32 = 0x00D8_D8D8;
    let mut panel: Vec<u32> = vec![0x00F0_F0F0; (box_w * box_h) as usize];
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
    for y in 0..box_h {
        for x in 0..box_w {
            let edge = x < 2 || y < 2 || x + 2 >= box_w || y + 2 >= box_h;
            if edge {
                panel[(y * box_w + x) as usize] = BORDER;
            }
        }
    }
    if let Some(font) = messages::select_font(shared, &style.text_font.0) {
        let mut canvas = gmgfx::canvas::Canvas::new(box_w, box_h);
        for (i, px) in panel.iter().enumerate() {
            let at = i * 4;
            canvas.pixels[at] = (*px & 0xFF) as u8;
            canvas.pixels[at + 1] = ((*px >> 8) & 0xFF) as u8;
            canvas.pixels[at + 2] = ((*px >> 16) & 0xFF) as u8;
            canvas.pixels[at + 3] = 255;
        }
        let rgba = [
            (style.text_font.2 >> 16) as u8,
            (style.text_font.2 >> 8) as u8,
            style.text_font.2 as u8,
            255,
        ];
        let (tx, ty) = (x0 as f64 + 24.0, y0 as f64 + 16.0);
        let line_h = gmgfx::text::line_height(font);
        let step = line_h.max(12.0) + 2.0;
        let text_bottom = (box_h - 44) as f64;
        let mut y = ty - y0 as f64;
        for line in messages::wrap_text(font, &message.text, box_w.saturating_sub(48) as f64) {
            if y + step > text_bottom {
                break;
            }
            gmgfx::text::draw_text(&mut canvas, font, &line, tx - x0 as f64, y, rgba);
            y += step;
        }
        if let Some(value) = typed {
            // The edit control: field, border, then the value.
            let (rx, ry) = (24u32, box_h - 44 - 22 - 12);
            let (ew, eh) = (box_w.saturating_sub(48), 22);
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
            gmgfx::text::draw_text(&mut canvas, font, value, rx as f64 + 6.0, ty, rgba);
        }
        for (i, px) in canvas.pixels.chunks_exact(4).enumerate() {
            panel[i] = ((px[2] as u32) << 16) | ((px[1] as u32) << 8) | px[0] as u32;
        }
    }
    for y in 0..box_h.min(h - y0) {
        for x in 0..box_w.min(w - x0) {
            buffer[((y0 + y) * w + x0 + x) as usize] = panel[(y * box_w + x) as usize];
        }
    }
    let labels = vec!["Yes".to_string(), "No".to_string()];
    let rects = messages::button_rects((x0, y0, box_w, box_h), labels.len() as u32);
    let mut canvas = gmgfx::canvas::Canvas::new(w, h);
    for (i, px) in buffer.iter().enumerate() {
        let at = i * 4;
        canvas.pixels[at] = (*px & 0xFF) as u8;
        canvas.pixels[at + 1] = ((*px >> 8) & 0xFF) as u8;
        canvas.pixels[at + 2] = ((*px >> 16) & 0xFF) as u8;
        canvas.pixels[at + 3] = 255;
    }
    let font = messages::select_font(shared, &style.button_font.0)
        .or_else(|| messages::select_font(shared, &style.text_font.0));
    for ((bx, by, bw, bh), caption) in rects.iter().zip(labels.iter()) {
        for y in *by..(*by + *bh).min(h) {
            for x in *bx..(*bx + *bw).min(w) {
                let edge = x < bx + 2 || y < by + 2 || x + 2 >= bx + bw || y + 2 >= by + bh;
                let at = (y * w + x) as usize * 4;
                let colour = if edge { BORDER } else { BUTTON_FACE };
                canvas.pixels[at] = (colour & 0xFF) as u8;
                canvas.pixels[at + 1] = ((colour >> 8) & 0xFF) as u8;
                canvas.pixels[at + 2] = ((colour >> 16) & 0xFF) as u8;
                canvas.pixels[at + 3] = 255;
            }
        }
        if let Some(font) = font {
            let text_w = gmgfx::text::draw_text_opt(
                &mut canvas,
                font,
                caption,
                0.0,
                0.0,
                [0, 0, 0, 0],
                false,
            );
            let line_h = gmgfx::text::line_height(font);
            let tx = *bx as f64 + (*bw as f64 - text_w) / 2.0;
            let ty = *by as f64 + (*bh as f64 - line_h) / 2.0;
            gmgfx::text::draw_text(&mut canvas, font, caption, tx, ty, [0, 0, 0, 255]);
        }
    }
    for (i, px) in canvas.pixels.chunks_exact(4).enumerate() {
        buffer[i] = ((px[2] as u32) << 16) | ((px[1] as u32) << 8) | px[0] as u32;
    }
}

fn main() {
    let box_w = 356u32;
    let box_h = 217u32;
    let x0 = WIDTH.saturating_sub(box_w) / 2;
    let y0 = HEIGHT.saturating_sub(box_h) / 2;
    let rect = (x0, y0, box_w, box_h);
    let shared = shared();
    let style = style();
    let message = message();
    let seed: Vec<u32> = (0..WIDTH * HEIGHT)
        .map(|i| 0x0011_0000 | (i & 0xFFFF))
        .collect();

    // The frame the box is drawn over, byte-identical for both paths: the
    // model is that the box only replaces its own rectangle.
    let mut old_buffer = seed.clone();
    let mut new_buffer = seed.clone();
    old_draw_box(
        &mut old_buffer,
        WIDTH,
        HEIGHT,
        rect,
        &message,
        &style,
        &shared,
        Some("PlayerOne"),
    );
    let mut scratch = messages::Scratch::new();
    messages::draw_box(
        &mut new_buffer,
        WIDTH,
        HEIGHT,
        rect,
        &message,
        &style,
        &shared,
        Some("PlayerOne"),
        &mut scratch,
    );
    assert_eq!(old_buffer, new_buffer, "the box's pixels are unchanged");
    println!(
        "parity: {}x{} box at ({x0},{y0}) byte-identical",
        box_w, box_h
    );

    const RUNS: usize = 200;

    ALLOCATED.store(0, Ordering::Relaxed);
    let start = std::time::Instant::now();
    for _ in 0..RUNS {
        old_draw_box(
            &mut old_buffer,
            WIDTH,
            HEIGHT,
            rect,
            &message,
            &style,
            &shared,
            Some("PlayerOne"),
        );
    }
    let old_time = start.elapsed();
    let old_bytes = ALLOCATED.load(Ordering::Relaxed) / RUNS;

    // Warm the scratch so the first draw's one-off growth is not charged.
    messages::draw_box(
        &mut new_buffer,
        WIDTH,
        HEIGHT,
        rect,
        &message,
        &style,
        &shared,
        Some("PlayerOne"),
        &mut scratch,
    );
    ALLOCATED.store(0, Ordering::Relaxed);
    let start = std::time::Instant::now();
    for _ in 0..RUNS {
        messages::draw_box(
            &mut new_buffer,
            WIDTH,
            HEIGHT,
            rect,
            &message,
            &style,
            &shared,
            Some("PlayerOne"),
            &mut scratch,
        );
    }
    let new_time = start.elapsed();
    let new_bytes = ALLOCATED.load(Ordering::Relaxed) / RUNS;

    println!(
        "old: {:>8} B / draw, {:>7.1} us/draw",
        old_bytes,
        old_time.as_secs_f64() * 1e6 / RUNS as f64
    );
    println!(
        "new: {:>8} B / draw, {:>7.1} us/draw",
        new_bytes,
        new_time.as_secs_f64() * 1e6 / RUNS as f64
    );
    println!(
        "saving: {} B/draw ({:.1}% fewer bytes), {:.1}% of the old time",
        old_bytes.saturating_sub(new_bytes),
        if old_bytes > 0 {
            100.0 * (1.0 - new_bytes as f64 / old_bytes as f64)
        } else {
            0.0
        },
        100.0 * new_time.as_secs_f64() / old_time.as_secs_f64()
    );
}
