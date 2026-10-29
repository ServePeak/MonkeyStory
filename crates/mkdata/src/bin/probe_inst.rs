fn main() {
    let exe = std::env::var("MONKEYSTORY_EXE").unwrap_or_else(|_| "/Users/jia/Downloads/MonkeyStoryv400.exe".into());
    let (game, _) = mkboot::load(std::path::Path::new(&exe)).expect("load");
    let slot = game.room_order[0];
    let room = game.rooms[slot as usize].as_ref().unwrap();
    for (i, inst) in room.instances.iter().enumerate() {
        let oid = inst.fields[2] as usize;
        let obj = game.objects.get(oid).and_then(|o| o.as_ref()).map(|o| o.name.clone()).unwrap_or_default();
        println!("inst[{}] object {} ({:?}) at {},{}", i, oid, obj, inst.fields[0], inst.fields[1]);
    }
}
