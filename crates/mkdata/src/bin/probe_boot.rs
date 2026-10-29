fn main() {
    let exe = std::env::var("MONKEYSTORY_EXE").unwrap_or_else(|_| "/Users/jia/Downloads/MonkeyStoryv400.exe".into());
    let (game, _) = mkboot::load(std::path::Path::new(&exe)).expect("load");
    for (i, r) in game.rooms.iter().enumerate() {
        if let Some(r) = r {
            println!("room[{}] {:?}", i, r.name);
        }
    }
    println!("room_order: {:?}", game.room_order);
    let slot = game.room_order[0];
    let room = game.rooms[slot as usize].as_ref().unwrap();
    println!("boot room: slot {} name {:?}", slot, room.name);
    println!("size {}x{} colour {:08x}", room.width, room.height, room.colour);
    for (i, b) in room.backgrounds.iter().enumerate() {
        println!("  bg[{}] enabled {} fg {} index {}", i, b.enabled, b.foreground, b.background);
    }
    println!("instances: {}", room.instances.len());
    for (i, v) in room.views.iter().enumerate() {
        println!("view[{}] vis={} xv={} yv={} wv={} hv={} xp={} yp={} wp={} hp={}",
            i, v.visible, v.xview, v.yview, v.wview, v.hview, v.xport, v.yport, v.wport, v.hport);
    }
}
