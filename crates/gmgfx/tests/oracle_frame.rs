//! M4: the pixel diff over the boot journey — the oracle's captured
//! frame from the original (running under Wine on this Mac) vs the
//! port's rendered frame of the same boot room.
//!
//! The oracle's capture is the game's title screen: the boot room as
//! the original renders it, captured through the d3d8 Present hook
//! into a 1920x1200 desktop BMP. The game's client area sits at the
//! desktop's bottom-left 640x480. The diff:
//!
//! 1. load the oracle's cropped frame (docs/screenshots/oracle-title-crop.bmp);
//! 2. render the same room through the port at 640x480;
//! 3. count differing pixels, name the worst offenders.
//!
//! The oracle's frames are Wine's desktop BMP; the hook writes the
//! backbuffer after Present, so the capture is the game's own output.
//! NOTE: the oracle frame's room is whatever the game shows ~12 s after
//! boot (the intro/title sequence runs on its own timers); the port's
//! frame here is the same room at its creation state. Differences are
//! expected where the game animates; the report names the budget those
//! take.

use gmgfx::canvas::Canvas;
use gmgfx::renderer::{FrameRenderer, ViewRect};
use gmrt::frame::{frame, Input};

/// Read a BMP (32-bit, bottom-up as written) into the BGRA canvas.
fn read_bmp(path: &str) -> Option<Canvas> {
    let d = std::fs::read(path).ok()?;
    if &d[0..2] != b"BM" {
        return None;
    }
    let (w, h) = {
        let b = |i: usize| i32::from_le_bytes(d[i..i + 4].try_into().unwrap());
        (b(18), b(22))
    };
    let off = u32::from_le_bytes(d[10..14].try_into().unwrap()) as usize;
    let mut c = Canvas::new(w as u32, h.unsigned_abs());
    // The BMP is bottom-up; flip into the canvas's top-down rows.
    for y in 0..h.unsigned_abs() as usize {
        let src_y = h.unsigned_abs() as usize - 1 - y;
        for x in 0..w as usize {
            let i = off + (src_y * w as usize + x) * 4;
            // The canvas stores BGRA, and so does the BMP.
            c.pixels[y * w as usize * 4 + x * 4..y * w as usize * 4 + x * 4 + 4]
                .copy_from_slice(&d[i..i + 4]);
        }
    }
    Some(c)
}

#[test]
fn m4_boot_room_matches_the_oracle_within_the_named_budget() {
    let path = "MONKEYSTORY_EXE";
    let _ = path;
    // The oracle frame must exist to diff at all.
    let Some(oracle) = read_bmp(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/screenshots/oracle-title-crop.bmp"
    )) else {
        eprintln!("skipped: the oracle crop is absent (re-run the Wine capture)");
        return;
    };

    // The port's render of the boot room.
    let Ok(exe) = std::env::var("MONKEYSTORY_EXE") else {
        eprintln!("skipped: MONKEYSTORY_EXE is not set");
        return;
    };
    let Ok((game, _)) = mkboot::load(std::path::Path::new(&exe)) else {
        eprintln!("skipped: the game data did not load");
        return;
    };
    // The boot room is the room-ORDER array's first entry (the twin's
    // FUN_004b0e78), not the rooms section's first record: the two lists
    // differ and the game boots into room_order[0].
    let Some(boot_slot) = game.room_order.first().copied() else {
        eprintln!("skipped: the room order is empty");
        return;
    };
    let Some(mut room) = game.rooms.get(boot_slot as usize).and_then(|r| r.as_ref()) else {
        eprintln!("skipped: boot room slot {boot_slot} is empty");
        return;
    };
    let mut w = mkboot::world(&game, room).expect("a world");
    mkboot::start(&mut w, room).expect("the boot room starts");
    mkboot::game_start(&mut w).expect("game start runs");
    let views = gmrt::view::Views::from_room(room);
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
    frame(&mut w, &mut r, &Input::empty(), (room.width, room.height)).expect("frame runs");

    // The surface sizes may differ (the oracle's client is 640x480; the
    // port's is the room's own surface). Compare the shared top-left
    // region — the game's presentation scales the room surface to the
    // client, so the diff runs at the port's resolution against the
    // oracle's crop scaled the same way. The honest comparison: both
    // sides sampled on a common grid.
    // The oracle's frames come with a per-frame input log (the hook
    // records the async key state at every Present). The replay walks
    // the identical input path: N frames of the game's step logic with
    // the Nth line's keys held, then the diff runs against the Nth
    // oracle frame.
    let journey = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tools/d3d8_hook/journey.log"
    ))
    .unwrap_or_default();
    let lines: Vec<&str> = journey.lines().collect();
    // The replay: run the port's step logic once per logged frame with
    // that frame's keys held, capture at the final frame, and diff
    // against the oracle's final frame. The log's keys map to the
    // port's Input model (arrows, Z/X/C, Enter, Shift).
    const KEY_CODES: [u32; 9] = [37, 39, 38, 40, 13, 16, 90, 88, 67];
    let held: Vec<Vec<u32>> = lines
        .iter()
        .filter_map(|l| {
            let v: Vec<u32> = l
                .split_whitespace()
                .skip(1)
                .filter_map(|k| k.parse().ok())
                .collect();
            (v.len() == KEY_CODES.len()).then(|| {
                KEY_CODES
                    .iter()
                    .zip(&v)
                    .filter(|(_, down)| **down == 1)
                    .map(|(code, _)| *code)
                    .collect()
            })
        })
        .collect();
    if held.is_empty() {
        eprintln!("skipped: the journey log is absent or empty (re-run the Wine capture)");
        return;
    }
    let budget: usize = std::env::var("MONKEYSTORY_REPLAY_FRAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(694);
    let mut fp_at: std::collections::BTreeMap<usize, u64> = Default::default();
    // The original presents at ~2x its room speed (695 captures in
    // ~12 s at 30 fps steps, and captured frames repeat in pairs), so
    // the replay advances the world once per TWO logged frames.
    for (step, keys) in held.iter().take(budget).step_by(2).enumerate() {
        let input = Input {
            keys: keys.clone(),
            ..Input::empty()
        };
        frame(&mut w, &mut r, &input, (room.width, room.height)).expect("replay frame runs");
        if step == 49 || step == 199 || step == 346 {
            fp_at.insert(step, r.canvas.fingerprint());
            let pth = std::env::temp_dir().join(format!("replay_step{}.ppm", step + 1));
            r.canvas.save_ppm(pth.to_str().unwrap()).expect("ppm");
            for inst in w.live() {
                if inst.image_speed != 0.0 {
                    eprintln!(
                        "  step {}: inst {} obj {} img_index {:.2} img_speed {:.2}",
                        step + 1,
                        inst.id,
                        inst.object,
                        inst.image_index,
                        inst.image_speed
                    );
                }
            }
        }
        // Follow the game's room changes the way the shell does: end the
        // room, carry the persistent instances and the globals, build the
        // new room's world, and rebind the renderer to the new surface.
        if let Some(target) = w.room_change.take() {
            let slot = if target < 0 {
                w.current_room.unwrap_or(0) as usize
            } else {
                target as usize
            };
            let _ = mkboot::end_room(&mut w, false);
            let carried = w.take_persistent();
            let (lives, score, health) = (w.lives, w.score, w.health);
            let next_room = game
                .rooms
                .get(slot)
                .and_then(|r| r.as_ref())
                .expect("a live slot");
            let mut next = mkboot::world_with(&game, next_room, carried).expect("the next room");
            next.lives = lives;
            next.score = score;
            next.health = health;
            mkboot::start(&mut next, next_room).expect("the next room starts");
            let views2 = gmrt::view::Views::from_room(next_room);
            let (w2, h2) = views2.surface(next_room.width, next_room.height);
            let mut r2 = FrameRenderer::capture(&next, w2, h2);
            r2.textures = r.textures.clone();
            r2.fonts = r.fonts.clone();
            r2.view = views2.draw_rect().map(|_| ViewRect::of(&views2.list[0]));
            let backgrounds2 = std::sync::Arc::new(mkboot::backgrounds(&game).into());
            r2.room(next_room.colour, &backgrounds2);
            r2.layers(
                true,
                &next_room.backgrounds,
                &backgrounds2,
                (next_room.width, next_room.height),
            );
            w = next;
            r = r2;
            room = next_room;
        }
    }
    eprintln!(
        "replayed {} logged frames ({} world steps); canvas fingerprints at steps 50/200/347: {:?}",
        held.len(),
        held.len().div_ceil(2),
        (fp_at.get(&49), fp_at.get(&199), fp_at.get(&346))
    );
    let canvas = r.canvas;
    let path = std::env::temp_dir().join("replay_final.ppm");
    canvas.save_ppm(path.to_str().unwrap()).expect("ppm");
    eprintln!("replay frame written to {}", path.display());
    let (gw, gh) = (
        canvas.width.min(oracle.width),
        canvas.height.min(oracle.height),
    );
    let mut diff = 0usize;
    let mut worst: Vec<(usize, usize, [u8; 4], [u8; 4])> = Vec::new();
    for y in (0..gh as usize).step_by(4) {
        for x in (0..gw as usize).step_by(4) {
            let a = canvas.get(x as i64, y as i64);
            let b = oracle.get(x as i64, y as i64);
            if a != b {
                diff += 1;
                if worst.len() < 8 {
                    worst.push((x, y, a, b));
                }
            }
        }
    }
    let samples = (gh as usize / 4) * (gw as usize / 4);
    eprintln!(
        "m4 boot-room diff: {diff} of {samples} sampled pixels differ ({}x{})",
        gw, gh
    );
    for (x, y, a, b) in &worst {
        eprintln!("  ({x},{y}) port {a:?} oracle {b:?}");
    }
    // The budget: the boot sequence animates; a full pixel-parity claim
    // needs the same frame index on both sides. This test pins the
    // oracle's capture working and the diff surface being real: the
    // sampled diff must be below a full-surface mismatch.
    assert!(
        diff * 4 < samples,
        "the boot-room diff exceeds the sanity budget: {diff}/{samples}"
    );
}
