//! The whole game data, counted and named — the view a reader wants first and
//! the one the independent reader (`tools/unshuffle_inventory.py`) is compared
//! against.
//!
//! Section order, established by slot counts and by records decoding under the
//! matching record reader: sounds, sprites, backgrounds, paths, scripts, fonts,
//! timelines, objects, rooms.

use crate::container::Error;
use crate::stream::{Stream, VERSION_CODES};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Counts {
    pub sounds: usize,
    pub sprites: usize,
    pub backgrounds: usize,
    pub paths: usize,
    pub scripts: usize,
    pub fonts: usize,
    pub timelines: usize,
    pub objects: usize,
    pub rooms: usize,
    /// Records that are index slots rather than resources.
    pub empty_slots: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inventory {
    pub sounds: Vec<String>,
    pub sprites: Vec<String>,
    pub backgrounds: Vec<String>,
    pub scripts: Vec<String>,
    pub fonts: Vec<String>,
    pub objects: Vec<String>,
    pub rooms: Vec<String>,
    pub counts: Counts,
    /// The versions each section declares, in section order.
    pub section_versions: Vec<u32>,
}

fn names(stream: &Stream, section: usize) -> Vec<String> {
    stream
        .sections
        .get(section)
        .map(|s| {
            s.records
                .iter()
                .filter_map(|r| r.decode().ok()?.name)
                .map(|n| crate::stream::latin1(&n))
                .collect()
        })
        .unwrap_or_default()
}

/// Build the inventory from a decoded stream.
pub fn build(stream: &Stream) -> Result<Inventory, Error> {
    if stream.sections.len() != 9 {
        return Err(Error::Length(stream.sections.len(), 9));
    }
    let sounds = names(stream, 0);
    let sprites = names(stream, 1);
    let backgrounds = names(stream, 2);
    let paths = names(stream, 3);
    let scripts = names(stream, 4);
    let fonts = names(stream, 5);
    let timelines = names(stream, 6);
    let objects = names(stream, 7);
    let rooms = names(stream, 8);
    let total: usize = stream.sections.iter().map(|s| s.records.len()).sum();
    let counts = Counts {
        sounds: sounds.len(),
        sprites: sprites.len(),
        backgrounds: backgrounds.len(),
        paths: paths.len(),
        scripts: scripts.len(),
        fonts: fonts.len(),
        timelines: timelines.len(),
        objects: objects.len(),
        rooms: rooms.len(),
        empty_slots: total
            - sounds.len()
            - sprites.len()
            - backgrounds.len()
            - paths.len()
            - scripts.len()
            - fonts.len()
            - timelines.len()
            - objects.len()
            - rooms.len(),
    };
    let section_versions = stream.sections.iter().map(|s| s.version).collect();
    Ok(Inventory {
        sounds,
        sprites,
        backgrounds,
        scripts,
        fonts,
        objects,
        rooms,
        counts,
        section_versions,
    })
}

/// A stable text rendering, used by the CLI and by its determinism test.
pub fn render(inv: &Inventory) -> String {
    let c = &inv.counts;
    let mut out = String::new();
    out.push_str(&format!(
        "sounds {} sprites {} backgrounds {} paths {} scripts {} fonts {} timelines {} objects {} rooms {} empty-slots {}\n",
        c.sounds, c.sprites, c.backgrounds, c.paths, c.scripts, c.fonts, c.timelines, c.objects, c.rooms, c.empty_slots
    ));
    for (name, list) in [
        ("sounds", &inv.sounds),
        ("sprites", &inv.sprites),
        ("backgrounds", &inv.backgrounds),
        ("scripts", &inv.scripts),
        ("fonts", &inv.fonts),
        ("objects", &inv.objects),
        ("rooms", &inv.rooms),
    ] {
        for item in list {
            out.push_str(&format!("{name}\t{item}\n"));
        }
    }
    out
}

/// The version dwords accepted for a section header, re-exported for the CLI.
pub fn version_codes() -> [u32; 3] {
    VERSION_CODES
}
