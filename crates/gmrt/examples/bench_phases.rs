//! Phase breakdown of the real game's frame, with `MONKEYSTORY_FRAME_TIMING=1`.
//!
//! Same loop as `bench_frames` (the shipped Monkey Cage room, real boot state,
//! a recording renderer), then the per-phase table the frame spine accumulated.
use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
use gmrt::timing;

fn main() {
    // Pass-23 probe repoint: boot from the extracted tree (./gamedata) when
    // MONKEYSTORY_EXE is unset, so this harness runs on boxes without the
    // exe. The app's own load_path prefers the tree too.
    let game = match std::env::var("MONKEYSTORY_EXE") {
        Ok(p) => mkboot::load(std::path::Path::new(&p)).unwrap().0,
        Err(_) => mkboot::load_path(std::path::Path::new("gamedata")).unwrap(),
    };
    let cage = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Cage")
        .unwrap()
        .clone();
    let mut w = mkboot::booted_world(&game, &cage).unwrap();
    mkboot::start(&mut w, &cage).unwrap();
    eprintln!(
        "{} tiles, {} live instances, {} objects",
        w.tiles.len(),
        w.count(),
        w.objects.len()
    );
    let t0 = std::time::Instant::now();
    let mut frames = 0u64;
    while t0.elapsed().as_secs() < 12 {
        frame(
            &mut w,
            &mut Recording::default(),
            &Input::empty(),
            (1300, 550),
        )
        .unwrap();
        frames += 1;
    }
    eprintln!(
        "{frames} frames in 12s = {:.2} ms/frame",
        12000.0 / frames as f64
    );
    timing::report(frames);
}
