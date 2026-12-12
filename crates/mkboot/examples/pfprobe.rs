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
    let players: Vec<i32> = world
        .live()
        .filter(|i| i.object == 0)
        .map(|i| i.id)
        .collect();
    eprintln!("object-0 instances: {:?}", players);
    for f in 0..6u32 {
        let mut rec = Recording::default();
        let size = (world.room_width, world.room_height);
        frame(&mut world, &mut rec, &Input::empty(), size).expect("frame");
        for pid in &players {
            if let Some(p) = world.get_ref(*pid) {
                eprintln!(
                    "frame {f}: id={pid} obj={} y={:.1} x={:.1} vs={:.1} sprite={}",
                    p.object, p.y, p.x, p.vspeed, p.sprite_index
                );
            } else {
                eprintln!("frame {f}: id={pid} DESTROYED");
            }
        }
    }
}
