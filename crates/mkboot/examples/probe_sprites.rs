use mkboot::load;
fn main() {
    let (game, _s) = load(std::path::Path::new(
        &std::env::var("MONKEYSTORY_EXE").unwrap(),
    ))
    .unwrap();
    let mut neg_origin = 0u32;
    let mut neg_mask = 0u32;
    let mut total = 0u32;
    for s in game.sprites.iter().flatten() {
        total += 1;
        if (s.origin.0 as i32) < 0 || (s.origin.1 as i32) < 0 {
            neg_origin += 1;
        }
        for m in &s.masks {
            if [m.left, m.right, m.bottom, m.top]
                .iter()
                .any(|v| (*v as i32) < 0)
            {
                neg_mask += 1;
                break;
            }
        }
    }
    println!(
        "sprites: {total}, negative origin: {neg_origin}, negative mask-bbox edge: {neg_mask}"
    );
    for s in game.sprites.iter().flatten().take(3) {
        let m = &s.masks[0];
        println!(
            "  {}: origin=({},{}) mask l/r/t/b=({},{},{},{})",
            s.name,
            s.origin.0 as i32,
            s.origin.1 as i32,
            m.left as i32,
            m.right as i32,
            m.top as i32,
            m.bottom as i32
        );
    }
}
