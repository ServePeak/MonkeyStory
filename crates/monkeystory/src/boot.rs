//! Boot: read the executable, build a world from one of its rooms.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::background::{read as read_background, Background};
use gmdata::object::{read as read_object, Object};
use gmdata::room::{read as read_room, Room};
use gmdata::script::{read as read_script, Script};
use gmdata::sound::{read as read_sound, Sound};
use gmdata::sprite::{read as read_sprite, Sprite};
use gmdata::stream::{parse as parse_stream, Stream};
use gmgfx::texture::{texture_from_sprite, Texture};
use gmrt::world::{MaskData, ObjectDef, SpriteInfo, World};
use std::collections::BTreeMap;

pub struct Game {
    pub backgrounds: Vec<Background>,
    pub objects: Vec<Object>,
    pub sprites: Vec<Sprite>,
    pub rooms: Vec<Room>,
    pub scripts: Vec<Script>,
    pub sounds: Vec<Sound>,
}

/// Read every section the port needs, from the executable at `path`.
pub fn load(path: &std::path::Path) -> Result<(Game, Stream), Box<dyn std::error::Error>> {
    let bytes = std::fs::read(path)?;
    let header = find_header(&bytes)?;
    let preamble = find_preamble(&bytes, header)?;
    let payload = bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let stream = parse_stream(&unshuffle(&preamble, payload)?)?;
    let game = Game {
        backgrounds: stream.sections[2].records.iter().filter_map(|r| read_background(&r.decode().ok()?).ok()).collect(),
        sounds: stream.sections[0].records.iter().filter_map(|r| read_sound(&r.decode().ok()?).ok()).collect(),
        sprites: stream.sections[1].records.iter().filter_map(|r| read_sprite(&r.decode().ok()?).ok()).collect(),
        scripts: stream.sections[4].records.iter().filter_map(|r| read_script(&r.decode().ok()?).ok()).collect(),
        objects: stream.sections[7].records.iter().filter_map(|r| read_object(&r.decode().ok()?).ok()).collect(),
        rooms: stream.sections[8].records.iter().filter_map(|r| read_room(&r.decode().ok()?).ok()).collect(),
    };
    Ok((game, stream))
}

/// Build a world: objects by index, sprites by index, the room's instances.
pub fn world(game: &Game, room: &Room) -> World {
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
        if let Ok(entry) = w.get(id) {
            entry.x = inst.fields[0] as f64;
            entry.y = inst.fields[1] as f64;
        }
    }
    w.sounds = gmsnd::table::Table::from_sounds(&game.sounds);
    w
}

/// Sprite textures by sprite index, every sub-image.
pub fn textures(game: &Game) -> BTreeMap<i32, Vec<Texture>> {
    let mut out = BTreeMap::new();
    for (i, s) in game.sprites.iter().enumerate() {
        let frames: Vec<Texture> = (0..s.frames.len()).filter_map(|k| texture_from_sprite(s, k)).collect();
        out.insert(i as i32, frames);
    }
    out
}

/// Room tiles as the renderer wants them: x, y, background, sx, sy, w, h.
pub fn tiles(room: &Room) -> Vec<(i64, i64, u32, u32, u32, u32, u32)> {
    room.tiles
        .iter()
        .map(|t| (t.0[0] as i32 as i64, t.0[1] as i32 as i64, t.0[2], t.0[3], t.0[4], t.0[5], t.0[6]))
        .collect()
}
