//! Throwaway: time frames after game_start — something is catastrophically slow.
use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
use std::time::Instant;

#[test]
fn time_after_start() {
    let exe = std::env::var("MONKEYSTORY_EXE").unwrap();
    let (game, _) = mkboot::load(std::path::Path::new(&exe)).unwrap();
    let cage = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Cage")
        .unwrap()
        .clone();
    let mut w = mkboot::world(&game, &cage).unwrap();
    mkboot::start(&mut w, &cage).unwrap();
    mkboot::game_start(&mut w).unwrap();
    for f in 0..5 {
        let t0 = Instant::now();
        frame(&mut w, &mut Recording::default(), &Input::empty(), (1300, 550)).unwrap();
        eprintln!(
            "frame {}: {:.1} ms, instances: {}",
            f,
            t0.elapsed().as_secs_f32() * 1000.0,
            w.instances.len()
        );
    }
}
