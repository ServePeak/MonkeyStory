#[test]
fn probe_title_prep() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    let room = game.rooms[1].as_ref().unwrap(); // title
    let mut world = mkboot::world(&game, room).unwrap();
    mkboot::start(&mut world, room).unwrap();
    mkboot::game_start(&mut world).unwrap();
    println!("title lives: {}", world.lives);
}
