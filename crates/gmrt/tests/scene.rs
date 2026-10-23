//! Task 8: a headless scene from the real room data.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::inventory::build;
use gmdata::object::{read as read_object, Object};
use gmdata::room::{read as read_room, Room};
use gmdata::sprite::{read as read_sprite, Sprite};
use gmdata::stream::parse as parse_stream;
use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
use gmrt::world::{MaskData, ObjectDef, SpriteInfo, World};

struct Game {
    objects: Vec<Object>,
    sprites: Vec<Sprite>,
    rooms: Vec<Room>,
}

fn load() -> Option<Game> {
    let bytes = std::fs::read(executable()?).ok()?;
    let header = find_header(&bytes).expect("header");
    let preamble = find_preamble(&bytes, header).expect("preamble");
    let data = bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let stream = parse_stream(&unshuffle(&preamble, data).expect("key")).expect("stream");
    let _ = build(&stream).expect("inventory");

    let objects: Vec<Object> = stream.sections[7]
        .records
        .iter()
        .filter_map(|r| read_object(&r.decode().ok()?).ok())
        .collect();
    let sprites: Vec<Sprite> = stream.sections[1]
        .records
        .iter()
        .filter_map(|r| read_sprite(&r.decode().ok()?).ok())
        .collect();
    let rooms: Vec<Room> = stream.sections[8]
        .records
        .iter()
        .filter_map(|r| read_room(&r.decode().ok()?).ok())
        .collect();
    Some(Game { objects, sprites, rooms })
}

fn world_from(game: &Game, room: &Room) -> World {
    let mut w = World::default();
    // Objects by index, in the order the data file carries them.
    for name in &[] {
        let _: &String = name;
    }
    for (i, o) in game.objects.iter().enumerate() {
        let mut d = ObjectDef::from_record(format!("obj{i}"), o, 0.0);
        // The sprite the record names is an index into the sprite section.
        d.sprite = o.f04 as i32;
        w.objects.push(d);
    }
    for (i, s) in game.sprites.iter().enumerate() {
        let masks = s
            .masks
            .iter()
            .map(|m| MaskData {
                width: m.width as usize,
                height: m.height as usize,
                left: m.left as f64,
                top: m.top as f64,
                pixels: m.pixels.clone(),
            })
            .collect();
        let first = s.frames.first();
        w.sprites.insert(
            i as i32,
            SpriteInfo {
                width: first.map(|f| f.width as f64).unwrap_or(0.0),
                height: first.map(|f| f.height as f64).unwrap_or(0.0),
                xorigin: s.origin.0 as f64,
                yorigin: s.origin.1 as f64,
                masks,
            },
        );
    }
    // Instances from the room record: four fields each, object index third.
    for inst in &room.instances {
        let obj = inst.fields[2] as usize;
        if obj >= w.objects.len() {
            continue;
        }
        let id = w.create(obj);
        let entry = w.get(id).unwrap();
        entry.x = inst.fields[0] as f64;
        entry.y = inst.fields[1] as f64;
    }
    w
}

#[test]
fn monkey_cage_builds_a_world_and_runs_ten_frames_deterministically() {
    let Some(game) = load() else { return };
    let room = game.rooms.iter().find(|r| r.name == "Monkey Cage").expect("Monkey Cage");
    assert!(!room.instances.is_empty(), "the room carries instances");
    assert!(game.objects.len() == 878, "objects loaded: {}", game.objects.len());

    // The scene runs the game's own event trees, so it walks into builtins the
    // runtime has not implemented yet. Those are recorded, not hidden: the
    // assertion is determinism and the exact set of gaps, and each missing name
    // is a to-do with evidence rather than a silent zero.
    let run = || {
        let mut w = world_from(&game, room);
        let created = w.count();
        let mut r = Recording::default();
        let mut missing = std::collections::BTreeSet::new();
        for _ in 0..10 {
            match frame(&mut w, &mut r, &Input::empty(), (room.width, room.height)) {
                Ok(()) => {}
                Err(gmvm::error::Error::Message(m)) if m.contains("is not implemented") => {
                    missing.insert(m.to_string());
                }
                Err(e) => panic!("unexpected frame error: {e}"),
            }
        }
        let dump: Vec<(i32, f64, f64, f64, f64)> = w
            .live()
            .map(|i| (i.id, i.x, i.y, i.hspeed, i.image_index))
            .collect();
        (created, dump, r.instances.clone(), w.clock, missing)
    };
    let (created, dump, order, clock, missing) = run();
    assert!(created > 0, "the scene has instances");
    // The frames stop at the first unimplemented builtin, so the scene's job
    // here is to name that gap rather than to pretend it ran.
    assert!(missing.is_empty(), "gaps remain: {missing:?}");
    assert_eq!(clock, 10, "ten full frames ran");
    let (created2, dump2, order2, clock2, missing2) = run();
    assert_eq!((created, &dump, &order, clock, &missing), (created2, &dump2, &order2, clock2, &missing2));
    eprintln!("scene: {} instances, {} frames, {} missing builtins: {:?}", created, clock, missing.len(), missing.iter().take(6).collect::<Vec<_>>());
}
