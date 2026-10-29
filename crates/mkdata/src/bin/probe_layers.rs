fn main() {
    let exe = std::env::var("MONKEYSTORY_EXE").unwrap_or_else(|_| "/Users/jia/Downloads/MonkeyStoryv400.exe".into());
    let (game, _) = mkboot::load(std::path::Path::new(&exe)).expect("load");
    let slot = game.room_order[0];
    let room = game.rooms[slot as usize].as_ref().unwrap();
    for (i, b) in room.backgrounds.iter().enumerate() {
        println!("bg[{}] en={} fg={} idx={} x={} y={} th={} tv={} hs={} vs={} st={}",
            i, b.enabled, b.foreground, b.background, b.x, b.y,
            b.tile_h, b.tile_v, b.hspeed, b.vspeed, b.stretch);
    }
}
