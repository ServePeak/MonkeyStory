use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
use mkboot::load;
fn main() {
    let (game, _s) = load(std::path::Path::new(
        &std::env::var("MONKEYSTORY_EXE").unwrap(),
    ))
    .unwrap();
    let room = game.rooms[0].as_ref().unwrap();
    let mut world = mkboot::world(&game, room).expect("world");
    world.current_room = Some(0);
    mkboot::start(&mut world, room).expect("start");
    world.audio = Box::new(gmsnd::backend::NullBackend::new());
    let mut rec = Recording::default();
    let size = (world.room_width, world.room_height);
    frame(&mut world, &mut rec, &Input::empty(), size).expect("frame");
    // The ops in draw order: tiles and sprites interleaved by depth.
    let mut actual: Vec<char> = Vec::new();
    for op in &world.draw.ops {
        match op {
            gmrt::draw::Op::Tile { .. } => actual.push('t'),
            gmrt::draw::Op::Sprite { .. } => actual.push('s'),
            _ => {}
        }
    }
    // Expected: merge tiles (depth = t.0[7] signed) with instances (i.depth),
    // sort descending, tiles first at ties.
    let mut items: Vec<(f64, i32, char)> = world
        .live()
        .filter(|i| i.visible)
        .map(|i| (i.depth, i.id, 's'))
        .collect();
    for (i, t) in world.tiles.iter().enumerate() {
        items.push((t.7, -(i as i32) - 1, 't'));
    }
    items.sort_by(|a, b| {
        b.0.partial_cmp(&a.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.1.cmp(&b.1))
    });
    let expected: String = items.iter().map(|(_, _, k)| *k).collect();
    let actual_s: String = actual.into_iter().collect();
    println!("expected head: {}", &expected[..expected.len().min(60)]);
    println!("actual   head: {}", &actual_s[..actual_s.len().min(60)]);
    println!("match: {}", expected == actual_s);
    if expected != actual_s {
        for (i, (e, a)) in expected.chars().zip(actual_s.chars()).enumerate() {
            if e != a {
                println!("first divergence at op {i}: expected {e}, actual {a}");
                break;
            }
        }
        println!(
            "expected len {} actual len {}",
            expected.len(),
            actual_s.len()
        );
    }
}
