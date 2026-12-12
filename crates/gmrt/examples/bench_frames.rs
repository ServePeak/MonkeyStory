//! Throwaway perf bench: run the cage loop long enough to sample.
use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
fn main() {
    // Pass-23 probe repoint (same as bench_phases): boot from the extracted
    // tree (./gamedata) when MONKEYSTORY_EXE is unset.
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
    // Use the real boot state. `mkboot::world` leaves lives=0, which opens
    // the game's own anticheat gate and calls `game_save` every step; that
    // disk I/O (34% of sampled CPU) is a benchmark artifact, not gameplay.
    let mut w = mkboot::booted_world(&game, &cage).unwrap();
    mkboot::start(&mut w, &cage).unwrap();
    let t0 = std::time::Instant::now();
    let mut frames = 0u32;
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
        "{} frames in 12s = {:.1} ms/frame",
        frames,
        12000.0 / frames as f64
    );
}
