#[test]
fn dump_title_instances() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).unwrap();
    let room = game.rooms[1].as_ref().unwrap();
    println!(
        "title room: {}x{} speed={} colour={:x} instances={}",
        room.width, room.height, room.speed, room.colour, room.instances.len()
    );
}
