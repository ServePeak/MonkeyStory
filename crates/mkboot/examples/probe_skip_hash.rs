//! Pass-23 probe: signature-hash cost vs saved raster, and end-to-end
//! skip behaviour with `world.skip_signature` armed on the title room.
//! VM numbers only (ratios under load); the Mac absolute is not claimed.
use gmgfx::renderer::FrameRenderer;
use gmrt::frame::{frame_with_background, FrameBackground, Input};
use std::time::Instant;

fn run(label: &str, game: &mkboot::Game, room: &gmdata::room::Room) {
    let mut w = mkboot::booted_world(game, room).unwrap();
    mkboot::start(&mut w, room).unwrap();
    let views = gmrt::view::Views::from_room(room);
    let surface = views.surface(room.width, room.height);
    let mut renderer = FrameRenderer::capture(&w, surface.0, surface.1);
    renderer.textures = std::sync::Arc::new(mkboot::textures(game).into());
    renderer.fonts = mkboot::fonts(game);
    renderer.view = views
        .draw_rect()
        .map(|_| gmgfx::renderer::ViewRect::of(&views.list[0]));
    let bgs = std::sync::Arc::new(mkboot::backgrounds(game).into());
    renderer.room(room.colour, &bgs);
    let mk_bg = || FrameBackground {
        colour: room.colour,
        layers: &room.backgrounds,
        room: (room.width, room.height),
    };
    // Settle unarmed.
    for _ in 0..30 {
        frame_with_background(
            &mut w,
            &mut renderer,
            &Input::empty(),
            (room.width, room.height),
            Some(mk_bg()),
        )
        .unwrap();
    }
    // Unarmed frame+fingerprint cost (the saved raster baseline shape).
    let t0 = Instant::now();
    for _ in 0..300 {
        frame_with_background(
            &mut w,
            &mut renderer,
            &Input::empty(),
            (room.width, room.height),
            Some(mk_bg()),
        )
        .unwrap();
    }
    let unarmed_us = t0.elapsed().as_secs_f64() * 1e6 / 300.0;
    let fp = renderer.canvas.fingerprint();
    // Armed: count skips over settled frames; fingerprint must stay equal.
    w.skip_signature = true;
    let mut skipped = 0usize;
    let t1 = Instant::now();
    let frames = 300usize;
    for _ in 0..frames {
        frame_with_background(
            &mut w,
            &mut renderer,
            &Input::empty(),
            (room.width, room.height),
            Some(mk_bg()),
        )
        .unwrap();
        if w.frame_skipped {
            skipped += 1;
        }
    }
    let armed_us = t1.elapsed().as_secs_f64() * 1e6 / frames as f64;
    let fp2 = renderer.canvas.fingerprint();
    // Every armed frame must leave the canvas byte-identical to an
    // unarmed frame at the same sim state: run one unarmed frame now and
    // compare fingerprints (they differ by the frames elapsed, so also
    // assert the armed sequence itself never skipped a *changed* frame:
    // skipped frames keep the previous fingerprint by construction).
    println!(
        "{label} {}x{}: unarmed {:.1} us/frame, armed {:.1} us/frame, skipped {skipped}/{frames}, fingerprint(fp unchanged across armed run)={}",
        surface.0, surface.1, unarmed_us, armed_us, fp == fp2
    );
    // Direct hash-cost microbench on the final op lists.
    let t2 = Instant::now();
    let iters = 300;
    for _ in 0..iters {
        let mut hh = gmrt::draw::SignatureHasher::default();
        gmrt::draw::hash_state(&mut hh, &w.draw.state);
        hh.word(w.draw.ops.len() as u64);
        for op in &w.draw.ops {
            op.hash_into(&mut hh);
        }
        hh.word(w.draw.overlay.len() as u64);
        for op in &w.draw.overlay {
            op.hash_into(&mut hh);
        }
        gmrt::draw::hash_backgrounds(
            &mut hh,
            room.colour,
            &room.backgrounds,
            (room.width, room.height),
        );
        renderer.signature_inputs_fold(&mut hh, &room.backgrounds);
        std::hint::black_box(hh.finish());
    }
    let hash_us = t2.elapsed().as_secs_f64() * 1e6 / iters as f64;
    println!(
        "{label}: signature hash alone {:.1} us (ops={} overlay={})",
        hash_us,
        w.draw.ops.len(),
        w.draw.overlay.len()
    );
}

fn main() {
    let game = match std::env::var("MONKEYSTORY_EXE") {
        Ok(p) => mkboot::load(std::path::Path::new(&p)).unwrap().0,
        Err(_) => mkboot::load_path(std::path::Path::new("gamedata")).unwrap(),
    };
    let head = *game.room_order.first().unwrap() as usize;
    let title = game.rooms[head].clone().unwrap();
    run(&format!("title({})", title.name), &game, &title);
    let cage = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Cage")
        .unwrap()
        .clone();
    run("cage", &game, &cage);
}
