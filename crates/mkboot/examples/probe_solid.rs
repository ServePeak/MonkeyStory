use mkboot::load;
fn main() {
    let path = std::env::var("MONKEYSTORY_EXE").unwrap();
    let (game, _) = load(std::path::Path::new(&path)).unwrap();
    let n = game.objects.iter().filter(|o| o.is_some()).count();
    let solid = game
        .objects
        .iter()
        .filter(|o| o.as_ref().map(|d| d.f08).unwrap_or(false))
        .count();
    let visible = game
        .objects
        .iter()
        .filter(|o| o.as_ref().map(|d| d.f09).unwrap_or(false))
        .count();
    println!("objects: {n}, solid: {solid}, visible: {visible}");
    // platform-ish objects: names containing Plat/Wall/Solid/Ground
    for o in game.objects.iter().flatten() {
        let nl = o.name.to_lowercase();
        if nl.contains("plat")
            || nl.contains("wall")
            || nl.contains("ground")
            || nl.contains("solid")
        {
            println!(
                "{}: sprite={} solid={} visible={} depth={}",
                o.name, o.f04, o.f08, o.f09, o.f0c
            );
        }
    }
}
