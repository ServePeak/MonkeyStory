//! Throwaway perf bench: run the cage loop long enough to sample.
use gmrt::frame::{frame, Input};
use gmrt::render::Recording;

fn main() {
    let path = std::env::var("MONKEYSTORY_EXE").unwrap();
    let (game, _) = mkboot::load(std::path::Path::new(&path)).unwrap();
    let cage = game.rooms.iter().flatten().find(|r| r.name == "Monkey Cage").unwrap().clone();
    let mut w = mkboot::world(&game, &cage).unwrap();
    mkboot::start(&mut w, &cage).unwrap();
    let t0 = std::time::Instant::now();
    let mut frames = 0u32;
    while t0.elapsed().as_secs() < 12 {
        frame(&mut w, &mut Recording::default(), &Input::empty(), (1300, 550)).unwrap();
        frames += 1;
    }
    eprintln!("{} frames in 12s = {:.1} ms/frame", frames, 12000.0 / frames as f64);
}
