#[test]
fn probe_rickroll_drawers() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    let room = game.rooms[0].as_ref().unwrap();
    let mut world = mkboot::world(&game, room).unwrap();
    mkboot::start(&mut world, room).unwrap();
    if carried_is_empty() {}
    let _ = carried_is_empty;
    // Which objects have sprite 876 (or draw it)?
    for (i, o) in game.objects.iter().enumerate() {
        let Some(o) = o else { continue };
        if o.f04 == 876 {
            println!("object {} ({}) has sprite 876", i, o.name);
        }
        for e in &o.events {
            for a in &e.actions {
                if a.str_params.first().map(|p| p == "876").unwrap_or(false) {
                    println!("object {} ({}) event {}/{} draws sprite 876 via {}", i, o.name, e.group, e.kind, a.name);
                }
            }
        }
    }
    // Room instances of those objects:
    for inst in &room.instances {
        let obj = inst.fields[2] as usize;
        if let Some(Some(o)) = game.objects.get(obj) {
            if o.f04 == 876 {
                println!("room instance of {} at {},{}", o.name, inst.fields[0], inst.fields[1]);
            }
        }
    }
}
fn carried_is_empty() -> bool { true }
