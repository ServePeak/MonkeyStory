//! Throwaway: the cage's view settings.
#[test]
fn cage_views() {
    let exe = std::env::var("MONKEYSTORY_EXE").unwrap();
    let (game, _) = mkboot::load(std::path::Path::new(&exe)).expect("loads");
    let cage = game.rooms.iter().flatten().find(|r| r.name == "Monkey Cage").unwrap();
    println!("room {}x{} colour={:#x}", cage.width, cage.height, cage.colour);
    for (i, v) in cage.views.iter().enumerate() {
        println!("view {}: vis={} xview={} yview={} wview={} hview={} port=({},{},{},{}) obj={}",
            i, v.visible, v.xview, v.yview, v.wview, v.hview, v.xport, v.yport, v.wport, v.hport, v.object);
    }
}
