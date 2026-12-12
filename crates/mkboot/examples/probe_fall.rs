use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
use mkboot::load;

fn main() {
    let path = std::env::var("MONKEYSTORY_EXE").unwrap();
    let (game, _s) = load(std::path::Path::new(&path)).unwrap();
    let wall_slot = game
        .objects
        .iter()
        .position(|o| o.as_ref().map(|o| o.name == "Wall").unwrap_or(false))
        .unwrap();
    let Some((ri, room)) = game
        .rooms
        .iter()
        .enumerate()
        .find(|(_i, r)| {
            r.as_ref()
                .map(|r| {
                    r.instances
                        .iter()
                        .any(|inst| inst.fields[2] as usize == wall_slot)
                })
                .unwrap_or(false)
        })
        .map(|(i, r)| (i, r.as_ref().unwrap()))
    else {
        println!("no room with Wall");
        return;
    };
    println!(
        "level room #{} '{}' {}x{} inst={} tiles={}",
        ri,
        room.name,
        room.width,
        room.height,
        room.instances.len(),
        room.tiles.len()
    );
    let mut world = mkboot::world(&game, room).expect("world");
    world.current_room = Some(ri as i32);
    mkboot::start(&mut world, room).expect("start");
    world.audio = Box::new(gmsnd::backend::NullBackend::new());
    println!("live after start: {}", world.live().count());
    let player = world.live().find(|i| i.object == 0).map(|i| i.id);
    let Some(player) = player else {
        println!("NO PLAYER (object 0)");
        return;
    };
    {
        let p = world.get_ref(player).unwrap();
        println!(
            "player bbox={:?} sprite={} solid={}",
            world.bbox_of(player),
            p.sprite_index,
            p.solid
        );
        // walls near the player's x
        let mut n = 0;
        for i in world.live() {
            if !i.solid {
                continue;
            }
            if let Some(b) = world.bbox_of(i.id) {
                if b.left <= p.x && p.x <= b.right && i.id != player {
                    println!(
                        "wall id={} obj={} bbox_top={:.0} bottom={:.0}",
                        i.id, i.object, b.top, b.bottom
                    );
                    n += 1;
                    if n >= 4 {
                        break;
                    }
                }
            }
        }
        if n == 0 {
            println!("NO wall bbox under player x={:.1}", p.x);
        }
        let py = world.get_ref(player).unwrap().y;
        println!(
            "collides_at(x, y+1, solid-only)={}",
            world.collides_at(player, p.x, py + 1.0, false)
        );
    }
    for f in 0..120u32 {
        let input = Input::empty();
        let mut rec = Recording::default();
        let size = (world.room_width, world.room_height);
        frame(&mut world, &mut rec, &input, size).expect("frame");
        if f % 20 == 0 || f == 119 {
            let (py, vs, gr, solids) = match world.get_ref(player) {
                Some(p) => (
                    p.y,
                    p.vspeed,
                    p.gravity,
                    world.live().filter(|i| i.solid).count(),
                ),
                None => {
                    println!("frame {f}: player DESTROYED");
                    break;
                }
            };
            println!("frame {f}: y={py:.1} vspeed={vs:.1} gravity={gr:.2} solids_live={solids}");
        }
    }
}
