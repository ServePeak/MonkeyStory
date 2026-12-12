//! Pass-21 probe for A3 (skip unchanged presents): how often is a real
//! room's composed canvas byte-identical to the previous frame's, with no
//! input? Reports title (first room in room_order) and Monkey Cage, 300
//! frames each after a 30-frame settle, plus the fingerprint cost at each
//! surface size. VM numbers only; the Mac upload cost it would save is
//! not measured here.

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
    // backgrounds: renderer.room installs the table once; give it the same
    // map the shell builds so behind layers tile identically.
    let bgs = std::sync::Arc::new(mkboot::backgrounds(game).into());
    renderer.room(room.colour, &bgs);
    let mk_bg = || FrameBackground {
        colour: room.colour,
        layers: &room.backgrounds,
        room: (room.width, room.height),
    };
    // Settle: let Create/anim states reach steady state.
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
    let mut prev: Option<u64> = None;
    let mut unchanged = 0usize;
    let frames = 300usize;
    let t0 = Instant::now();
    for _ in 0..frames {
        frame_with_background(
            &mut w,
            &mut renderer,
            &Input::empty(),
            (room.width, room.height),
            Some(mk_bg()),
        )
        .unwrap();
        let fp = renderer.canvas.fingerprint();
        if prev == Some(fp) {
            unchanged += 1;
        }
        prev = Some(fp);
    }
    let total = t0.elapsed().as_secs_f64() * 1e6;
    // Fingerprint cost alone at this size.
    let t1 = Instant::now();
    let mut acc = 0u64;
    for _ in 0..300 {
        acc ^= renderer.canvas.fingerprint();
    }
    let fp_us = t1.elapsed().as_secs_f64() * 1e6 / 300.0;
    std::hint::black_box(acc);
    println!(
        "{label} {}x{}: unchanged {unchanged}/{frames} ({:.1}%), frame+fingerprint {:.1} us/frame (VM), fingerprint alone {:.1} us",
        surface.0, surface.1, unchanged as f64 * 100.0 / frames as f64, total / frames as f64, fp_us
    );
}

fn main() {
    // Pass-23 probe repoint: tree fallback when MONKEYSTORY_EXE is unset.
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
