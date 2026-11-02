#[test]
fn probe_lives_cage() {
    let path = std::env::var("MONKEYSTORY_EXE").expect("fixture present (G1: no vacuous skips)");
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    // Straight to the cage, fresh boot (game_start runs):
    let room = game.rooms[0].as_ref().unwrap();
    let mut world = mkboot::world(&game, room).unwrap();
    mkboot::start(&mut world, room).unwrap();
    mkboot::game_start(&mut world).unwrap();
    let mut renderer = gmrt::render::Recording::default();
    for _ in 0..5 {
        gmrt::frame::frame(&mut world, &mut renderer, &gmrt::frame::Input::empty(), (room.width, room.height)).unwrap();
    }
    println!("cage lives: {}", world.lives);
    let mut n = 0;
    for i in world.live() {
        let name = world.objects.get(i.object as usize).map(|o| o.name.clone()).unwrap_or_default();
        if name == "Antihackr" { n += 1; }
    }
    println!("antihackr count: {}", n);
}
