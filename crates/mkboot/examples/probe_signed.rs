use mkboot::load;
fn main() {
    let (game, _s) = load(std::path::Path::new(
        &std::env::var("MONKEYSTORY_EXE").unwrap(),
    ))
    .unwrap();
    let mut total = 0u32;
    let mut displaced = 0u32;
    let mut rooms_affected = 0u32;
    for r in game.rooms.iter().flatten() {
        let mut here = 0u32;
        for inst in &r.instances {
            total += 1;
            let (x, y) = (inst.fields[0] as i32, inst.fields[1] as i32);
            if x < 0 || y < 0 {
                displaced += 1;
                here += 1;
            }
        }
        if here > 0 {
            rooms_affected += 1;
        }
    }
    println!("room instances: {total}, with negative x/y (displaced as u32): {displaced} across {rooms_affected} rooms");
    // object depths: negative-depth objects decoded as huge positives
    let neg_depth = game
        .objects
        .iter()
        .flatten()
        .filter(|o| (o.f0c as i32) < 0)
        .count();
    println!("objects authored with negative depth: {neg_depth}");
    for o in game
        .objects
        .iter()
        .flatten()
        .filter(|o| (o.f0c as i32) < 0)
        .take(6)
    {
        println!("  {} depth={} (decoded as {})", o.name, o.f0c as i32, o.f0c);
    }
}
