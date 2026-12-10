//! E5: the title room's Game Start, re-run for every room (the sweep's old
//! shape) against running it once and reusing the state.
use std::time::Instant;

fn main() {
    let path = std::env::var("MONKEYSTORY_EXE").expect("MONKEYSTORY_EXE");
    let (game, _) = mkboot::load(std::path::Path::new(&path)).unwrap();
    let rooms: Vec<_> = game.rooms.iter().flatten().cloned().collect();
    let n = rooms.len();

    let start = Instant::now();
    for room in &rooms {
        let _ = mkboot::booted_world(&game, room).unwrap();
    }
    let per_room = start.elapsed();

    let start = Instant::now();
    let boot = mkboot::boot_once(&game).unwrap();
    let once = start.elapsed();
    let start = Instant::now();
    for room in &rooms {
        let _ = mkboot::booted_world_with(&game, room, &boot).unwrap();
    }
    let reused = start.elapsed();

    println!("{n} rooms");
    println!(
        "title boot per room:  {:.1} ms total, {:.2} ms/room",
        per_room.as_secs_f64() * 1e3,
        per_room.as_secs_f64() * 1e3 / n as f64
    );
    println!("title boot once:      {:.2} ms", once.as_secs_f64() * 1e3);
    println!(
        "title boot reused:    {:.1} ms total, {:.2} ms/room",
        reused.as_secs_f64() * 1e3,
        reused.as_secs_f64() * 1e3 / n as f64
    );
    println!(
        "boot work removed:    {:.1} ms ({:.1}%)",
        (per_room.as_secs_f64() - reused.as_secs_f64() - once.as_secs_f64()) * 1e3,
        100.0 * (per_room.as_secs_f64() - reused.as_secs_f64() - once.as_secs_f64())
            / per_room.as_secs_f64()
    );
}
