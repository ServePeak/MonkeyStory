use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
use gmvm::value::Value;
use mkboot::load;
fn main() {
    let (game, _s) = load(std::path::Path::new(
        &std::env::var("MONKEYSTORY_EXE").unwrap(),
    ))
    .unwrap();
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .unwrap();
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::world(&game, room).expect("world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("start");
    let player = world
        .live()
        .find(|i| i.object == 0)
        .map(|i| i.id)
        .expect("player");
    world.self_id = player;
    let (sx, stop) = {
        let solid = world.live().filter(|i| i.solid).next().expect("solid");
        (
            solid.x,
            world.bbox_of(solid.id).map(|b| b.top).unwrap_or(0.0),
        )
    };
    if let Ok(mut inst) = world.get(player) {
        inst.x = sx;
        inst.y = stop - 40.0;
        inst.vspeed = 0.0;
    }
    let size = (world.room_width, world.room_height);
    let mut rec = Recording::default();
    for _ in 0..30 {
        frame(&mut world, &mut rec, &Input::empty(), size).expect("frame");
    }
    let before: Vec<String> = world
        .get_ref(player)
        .unwrap()
        .vars
        .iter()
        .filter(|(_, v)| matches!(v, Value::Real(n) if n.is_nan()))
        .map(|(k, _)| k.clone())
        .collect();
    println!("NaN vars before jump: {:?}", before);
    if let Some(v) = world.get_ref(player).unwrap().vars.get("spdb") {
        println!("spdb={:?}", v);
    }
    if let Some(v) = world.get_ref(player).unwrap().vars.get("onrope") {
        println!("onrope={:?}", v);
    }
    frame(
        &mut world,
        &mut rec,
        &Input {
            pressed: vec![18],
            ..Input::empty()
        },
        size,
    )
    .expect("jump frame");
    let p = world.get_ref(player).unwrap();
    println!(
        "after jump: vspeed={:?} spdb={:?} haste={:?}",
        p.vspeed,
        p.vars.get("spdb"),
        p.vars.get("haste")
    );
}
