//! Throwaway: where does the room place the spawners?
#[test]
fn dump_room_instances() {
    let path = gmdata::fixtures::executable().expect("MONKEYSTORY_EXE");
    let (game, _) = mkboot::load(std::path::Path::new(&path)).expect("loads");
    let cage = game.rooms.iter().flatten().find(|r| r.name == "Monkey Cage").expect("cage");
    println!("cage {}x{}, {} instances", cage.width, cage.height, cage.instances.len());
    for i in cage.instances.iter() {
        let (x, y, obj) = (i.fields[0], i.fields[1], i.fields[2]);
        if matches!(obj, 0 | 11 | 37 | 7 | 35 | 39 | 69) {
            let name = game.objects.get(obj as usize).and_then(|o| o.as_ref()).map(|o| o.name.clone()).unwrap_or_default();
            println!("  obj {} ({}) at ({}, {}) id={}", obj, name, x, y, i.fields[3]);
        }
    }
}
