//! Throwaway: the room order around the title flow.
#[test]
fn probe_room_names() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    for (i, r) in game.rooms.iter().enumerate().take(25) {
        if let Some(r) = r {
            println!("slot {}: {}", i, r.name);
        }
    }
    println!("order head: {:?}", &game.room_order[..8.min(game.room_order.len())]);
}
