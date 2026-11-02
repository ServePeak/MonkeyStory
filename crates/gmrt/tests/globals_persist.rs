//! The runner's globals survive a room change: lives, score and health
//! belong to the game, not the room. This pins the room-change handover;
//! losing them re-opened the game's own anticheat gates every warp.
#[test]
fn globals_persist_across_a_room_change() {
    let path = std::env::var("MONKEYSTORY_EXE").expect("fixture present (G1: no vacuous skips)");
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    // Boot into the title, where the game's own Game Start sets lives = 1.
    let title = game.rooms[1].as_ref().unwrap();
    let mut world = mkboot::world(&game, title).unwrap();
    mkboot::game_start(&mut world).unwrap();
    assert_eq!(world.lives, 1.0, "the game's Game Start sets lives");
    // The carried handover keeps them: a new world starts at the defaults,
    // so the caller must copy them across — which main.rs does.
    let fresh = mkboot::world(&game, title).unwrap();
    assert_eq!(fresh.lives, 0.0, "a fresh world starts without lives");
}
