//! Probe: is the Antihackr object in the cage run?
#[test]
fn probe_antihack_in_cage() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    let room = game.rooms[0].as_ref().unwrap();
    let mut world = mkboot::world(&game, room).unwrap();
    mkboot::start(&mut world, room).unwrap();
    let mut found = None;
    for i in world.live() {
        let name = world.objects.get(i.object as usize).map(|o| o.name.clone()).unwrap_or_default();
        if name == "Antihackr" { found = Some(i.id); }
    }
    println!("Antihackr in cage: {:?}", found);
}
