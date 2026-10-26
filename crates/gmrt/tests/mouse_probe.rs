//! Throwaway: dump the first room's instances and their positions.
#[test]
fn probe_room0() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    let slot = *game.room_order.first().unwrap_or(&0) as usize;
    let room = game.rooms[slot].as_ref().unwrap();
    println!("room {} {}x{} (slot {})", room.name, room.width, room.height, slot);
    for inst in &room.instances {
        let x = inst.fields[0] as i32;
        let y = inst.fields[1] as i32;
        let obj = inst.fields[2] as usize;
        let name = game.objects.get(obj).and_then(|o| o.as_ref()).map(|o| o.name.clone()).unwrap_or_default();
        println!("  {} at {},{}", name, x, y);
    }
}
