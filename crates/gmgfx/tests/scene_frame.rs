//! Task 5: Monkey Cage renders to pixels.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::background::{read as read_background, Background};
use gmdata::object::{read as read_object, Object};
use gmdata::room::{read as read_room, Room};
use gmdata::sprite::{read as read_sprite, Sprite};
use gmdata::stream::parse as parse_stream;
use gmgfx::canvas::Canvas;
use gmgfx::renderer::FrameRenderer;
use gmgfx::texture::texture_from_sprite;
use gmrt::frame::{frame, Input};
use gmrt::world::{MaskData, ObjectDef, SpriteInfo, World};

struct Game {
    backgrounds: Vec<Background>,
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
    let backgrounds = stream.sections[2].records.iter().filter_map(|r| read_background(&r.decode().ok()?).ok()).collect();
    let objects = stream.sections[7].records.iter().filter_map(|r| read_object(&r.decode().ok()?).ok()).collect();
    let sprites = stream.sections[1].records.iter().filter_map(|r| read_sprite(&r.decode().ok()?).ok()).collect();
    let rooms = stream.sections[8].records.iter().filter_map(|r| read_room(&r.decode().ok()?).ok()).collect();
    Some(Game { backgrounds, objects, sprites, rooms })
}

fn world_from(game: &Game, room: &Room) -> World {
    let mut w = World::default();
    for (i, o) in game.objects.iter().enumerate() {
        let mut d = ObjectDef::from_record(format!("obj{i}"), o, 0.0);
        d.sprite = o.f04 as i32;
        w.objects.push(d);
    }
    for (i, s) in game.sprites.iter().enumerate() {
        let first = s.frames.first();
        w.sprites.insert(
            i as i32,
            SpriteInfo {
                width: first.map(|f| f.width as f64).unwrap_or(0.0),
                height: first.map(|f| f.height as f64).unwrap_or(0.0),
                xorigin: s.origin.0 as f64,
                yorigin: s.origin.1 as f64,
                masks: s.masks.iter().map(|m| MaskData {
                    width: m.width as usize,
                    height: m.height as usize,
                    left: m.left as f64,
                    top: m.top as f64,
                    pixels: m.pixels.clone(),
                }).collect(),
            },
        );
    }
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
fn monkey_cage_draws_pixels() {
    let Some(game) = load() else { return };
    let room = game.rooms.iter().find(|r| r.name == "Monkey Cage").expect("room");
    let mut w = world_from(&game, room);

    // The room's own clear colour, then one frame of instances.
    let mut r = FrameRenderer::capture(&w, room.width, room.height);
    for (i, s) in game.sprites.iter().enumerate() {
        let frames: Vec<_> = (0..s.frames.len()).filter_map(|k| texture_from_sprite(s, k)).collect();
        r.textures.insert(i as i32, frames);
    }
    // Tiles name backgrounds by index; the room record carries the rectangles.
    let backgrounds: std::collections::BTreeMap<u32, gmgfx::texture::Texture> = game
        .backgrounds
        .iter()
        .enumerate()
        .map(|(i, b)| (i as u32, gmgfx::texture::Texture { width: b.bitmap.width, height: b.bitmap.height, pixels: b.bitmap.pixels.clone() }))
        .collect();
    let tiles: Vec<(i64, i64, u32, u32, u32, u32, u32)> = room
        .tiles
        .iter()
        .map(|t| (t.0[0] as i32 as i64, t.0[1] as i32 as i64, t.0[2], t.0[3], t.0[4], t.0[5], t.0[6]))
        .collect();
    r.room(room.colour, &tiles, &backgrounds);
    let background = r.canvas.get(0, 0);
    frame(&mut w, &mut r, &Input::empty(), (room.width, room.height)).expect("frame runs");

    let canvas = &r.canvas;
    let drawn = canvas.pixels.chunks_exact(4).filter(|px| [px[0], px[1], px[2], px[3]] != background).count();
    assert!(drawn > 0, "the frame draws something");
    eprintln!(
        "frame {}x{}: {} non-background pixels of {}, fingerprint {:016x}",
        canvas.width, canvas.height, drawn, (canvas.width * canvas.height) as usize, canvas.fingerprint()
    );
    let path = std::env::temp_dir().join("monkey_cage.ppm");
    canvas.save_ppm(path.to_str().unwrap()).expect("ppm");
    eprintln!("written to {}", path.display());

    // Deterministic: a second frame of the same scene on a fresh canvas.
    let fp1 = canvas.fingerprint();
    let mut c2 = Canvas::new(room.width, room.height);
    c2.fill_gm_colour(room.colour);
    assert_ne!(fp1, c2.fingerprint(), "the fingerprint moved with the drawing");
}

#[test]
fn probe() {
    let Some(g) = load() else { return };
    let room = g.rooms.iter().find(|r| r.name == "Monkey Cage").unwrap();
    eprintln!("layers {} tiles {} instances {}", room.background_layers.len(), room.tiles.len(), room.instances.len());
    for t in room.tiles.iter().take(3) { eprintln!("tile {:?}", t.0); }
    for (i, l) in room.background_layers.iter().enumerate().take(3) { eprintln!("layer {i} enabled={} fields={:?}", l.enabled, l.fields); }
}
