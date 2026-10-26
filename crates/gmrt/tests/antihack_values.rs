//! Probe: the antihack condition's three operands in the firing run.
#[test]
fn probe_condition_values() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    let room = game.rooms[0].as_ref().unwrap();
    let mut world = mkboot::world(&game, room).unwrap();
    mkboot::start(&mut world, room).unwrap();
    let mut renderer = gmrt::render::Recording::default();
    for _ in 0..8 {
        gmrt::frame::frame(&mut world, &mut renderer, &gmrt::frame::Input::empty(), (room.width, room.height)).unwrap();
    }
    for i in world.live() {
        let name = world.objects.get(i.object as usize).map(|o| o.name.clone()).unwrap_or_default();
        if name == "Monkey" {
            for v in ["magic", "basemagic", "Magicmod", "atk", "baseatt", "Atkmod"] {
                println!("Monkey.{} = {:?}", v, i.vars.get(v));
            }
        }
    }
}
