#[test]
fn probe_font3() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    for (i, f) in game.fonts.iter().enumerate() {
        if let Some(f) = f {
            println!("font {}: {} '{}' size {} chars {}..{}", i, f.name, f.face, f.size, f.first_char, f.last_char);
        }
    }
}
