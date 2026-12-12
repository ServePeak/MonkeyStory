//! A2/A4 sizing: how much of a real frame's surface actually changes between
//! two presents, and what converting only the changed rows would cost.
//!
//! The desktop and mobile shells convert the whole BGRA canvas into the
//! surface's 0RGB words on every present (`bench_present`: 231–300 µs for
//! 640×480). A2 (dirty-rectangle upload) and A4's first option (convert only
//! the damaged rows) both rest on the same assumption — that most rows are
//! unchanged from the previous frame. This runs the shipped Monkey Cage through
//! the real rasteriser and counts it.
//!
//! Both sides are measured on the same frames: the existing byte-wise
//! conversion over all rows, and the same loop over only the rows that differ
//! from the previous canvas. The row comparison itself (`memcmp` of each row
//! against the previous canvas) is timed too, and is charged to the dirty path.
//!
//! `MONKEYSTORY_EXE` must be set.

use gmgfx::renderer::{FrameRenderer, ViewRect};
use gmrt::frame::{frame, Input};
use std::time::Instant;

fn main() {
    let path = std::env::var("MONKEYSTORY_EXE").expect("MONKEYSTORY_EXE");
    let (game, _) = mkboot::load(std::path::Path::new(&path)).expect("the game");
    let room = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Cage")
        .expect("Monkey Cage")
        .clone();
    let mut w = mkboot::booted_world(&game, &room).expect("a world");
    let views = gmrt::view::Views::from_room(&room);
    let (sw, sh) = views.surface(room.width, room.height);
    let mut r = FrameRenderer::capture(&w, sw, sh);
    r.textures = std::sync::Arc::new(mkboot::textures(&game).into());
    r.view = views.draw_rect().map(|_| ViewRect::of(&views.list[0]));
    let backgrounds = std::sync::Arc::new(mkboot::backgrounds(&game).into());
    r.room(room.colour, &backgrounds);
    r.layers(
        true,
        &room.backgrounds,
        &backgrounds,
        (room.width, room.height),
    );

    const FRAMES: u32 = 300;
    let (cw, ch) = (r.canvas.width, r.canvas.height);
    let stride = cw as usize * 4;
    let mut prev = r.canvas.pixels.clone();
    let mut buffer = vec![0u32; (cw * ch) as usize];
    let mut rows_changed = 0u64;
    let mut row_index: Vec<usize> = Vec::with_capacity(ch as usize);

    // Whole-surface conversion, as both shells do it today.
    let mut full_ns = 0f64;
    // Row comparison + conversion of only the changed rows.
    let mut dirty_ns = 0f64;

    for _ in 0..FRAMES {
        frame(&mut w, &mut r, &Input::empty(), (room.width, room.height)).expect("frame runs");
        let cur = &r.canvas.pixels;

        // A2's damage list, row granularity.
        let start = Instant::now();
        row_index.clear();
        for y in 0..ch as usize {
            let a = &cur[y * stride..(y + 1) * stride];
            let b = &prev[y * stride..(y + 1) * stride];
            if a != b {
                row_index.push(y);
            }
        }
        let scan = start.elapsed().as_nanos() as f64;
        rows_changed += row_index.len() as u64;

        // Today's present: convert every row.
        let start = Instant::now();
        for (slot, px) in buffer.iter_mut().zip(cur.chunks_exact(4)) {
            let b = px[0] as u32;
            let g = px[1] as u32;
            let r_ = px[2] as u32;
            *slot = (r_ << 16) | (g << 8) | b;
        }
        full_ns += start.elapsed().as_nanos() as f64;

        // The dirty variant: the rows the scan found, and nothing else.
        let start = Instant::now();
        for &y in &row_index {
            let from = y * cw as usize;
            let to = from + cw as usize;
            let src = &cur[y * stride..(y + 1) * stride];
            for (slot, px) in buffer[from..to].iter_mut().zip(src.chunks_exact(4)) {
                let b = px[0] as u32;
                let g = px[1] as u32;
                let r_ = px[2] as u32;
                *slot = (r_ << 16) | (g << 8) | b;
            }
        }
        dirty_ns += (start.elapsed().as_nanos() as f64) + scan;

        prev.copy_from_slice(cur);
    }
    std::hint::black_box(&buffer);

    let per = |ns: f64| ns / FRAMES as f64 / 1000.0;
    let mean_rows = rows_changed as f64 / FRAMES as f64;
    println!(
        "Monkey Cage {cw}×{ch}: {:.1} of {} rows change per frame ({:.1}%)",
        mean_rows,
        ch,
        mean_rows / ch as f64 * 100.0
    );
    println!(
        "convert all rows: {:.1} µs/frame; scan + convert changed rows: {:.1} µs/frame ({:+.1}%)",
        per(full_ns),
        per(dirty_ns),
        (dirty_ns / full_ns - 1.0) * 100.0
    );
    println!(
        "surface traffic per present: {:.0} B (all rows) vs {:.0} B (changed rows)",
        (cw * ch * 4) as f64,
        mean_rows * cw as f64 * 4.0
    );
}
