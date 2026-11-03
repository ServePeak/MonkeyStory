//! Throwaway: what sprite is MPbarfull, and what do its pixels look like?
#[test]
fn mpbarfull_sprite() {
    let exe = std::env::var("MONKEYSTORY_EXE").unwrap();
    let (game, _) = mkboot::load(std::path::Path::new(&exe)).unwrap();
    let idx = game.resources.get("MPbarfull").copied().unwrap_or(-1.0) as i32;
    println!("MPbarfull index = {idx}");
    // the world's sprite table
    let cage = game.rooms.iter().flatten().find(|r| r.name == "Monkey Cage").unwrap().clone();
    let w = mkboot::world(&game, &cage).unwrap();
    match w.sprites.get(&idx) {
        Some(s) => {
            println!("world sprite: {}x{} origin ({},{}) masks {}", s.width, s.height, s.xorigin, s.yorigin, s.masks.len());
            if let Some(m) = s.masks.first() {
                let nonzero = m.pixels.iter().filter(|p| **p != 0).count();
                println!("mask0 {}x{} opaque {}/{}", m.width, m.height, nonzero, m.pixels.len());
            }
        }
        None => println!("world.sprites MISSING index {idx} (table has {} entries)", w.sprites.len()),
    }
    // the textures the renderer would use
    let tex = mkboot::textures(&game);
    println!("textures: {} entries; has {idx}: {}", tex.len(), tex.contains_key(&idx));
}
