#[test]
fn probe_tiles() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    println!("bg 143: {:?}", game.backgrounds.get(143).as_ref().and_then(|b| b.as_ref()).map(|b| b.name.clone()));
    println!("bg count: {}", game.backgrounds.len());
}
