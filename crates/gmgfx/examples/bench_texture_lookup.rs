//! B5 harness: sprite and background texture lookup.
//!
//! The renderer looks a texture up once per draw op — a room's tiles are 1,800
//! ops and the instances add a few hundred — and the tables used to be
//! `BTreeMap`s keyed by a dense small integer. This compares the tree walk with
//! the slot-indexed `Vec<Option<..>>` and checks both answer every slot
//! identically.

use gmgfx::texture::{BackgroundTable, SpriteTable, Texture};
use std::collections::BTreeMap;
use std::time::Instant;

fn tex() -> Texture {
    Texture::raw(1, 1, vec![1, 2, 3, 255].into())
}

fn main() {
    // The shipped data has 3,274 sprite slots and a few hundred backgrounds.
    const SPRITE_SLOTS: i32 = 3_274;
    const BACKGROUND_SLOTS: u32 = 300;
    const LOOKUPS: usize = 2_000_000;

    let mut sprites = BTreeMap::new();
    for slot in 0..SPRITE_SLOTS {
        // Every other slot is populated, as the data's sparse slots are.
        if slot % 2 == 0 {
            sprites.insert(slot, vec![tex()]);
        }
    }
    let mut backgrounds = BTreeMap::new();
    for slot in 0..BACKGROUND_SLOTS {
        backgrounds.insert(slot, tex());
    }
    let sprite_table: SpriteTable = sprites.clone().into();
    let background_table: BackgroundTable = backgrounds.clone().into();

    // Parity: every slot answers the same presence and the same frame count.
    assert_eq!(sprite_table.len(), sprites.len());
    assert_eq!(background_table.len(), backgrounds.len());
    for slot in -4..SPRITE_SLOTS + 4 {
        assert_eq!(
            sprite_table.get(&slot).map(|f| f.len()),
            sprites.get(&slot).map(|f| f.len()),
            "sprite {slot}"
        );
    }
    for slot in 0..BACKGROUND_SLOTS + 4 {
        assert!(
            background_table.get(&slot).is_some() == backgrounds.get(&slot).is_some(),
            "background {slot}"
        );
    }

    let queries: Vec<i32> = (0..LOOKUPS)
        .map(|i| ((i * 7_919) % SPRITE_SLOTS as usize) as i32)
        .collect();
    let background_queries: Vec<u32> = (0..LOOKUPS)
        .map(|i| ((i * 7_919) % (BACKGROUND_SLOTS as usize + 2)) as u32)
        .collect();

    let mut found = 0usize;
    let start = Instant::now();
    for slot in &queries {
        if sprites.get(slot).is_some() {
            found += 1;
        }
        if backgrounds
            .get(&(*slot as u32 % (BACKGROUND_SLOTS + 2)))
            .is_some()
        {
            found += 1;
        }
    }
    let tree = start.elapsed();

    let mut found_table = 0usize;
    let start = Instant::now();
    for slot in &queries {
        if sprite_table.get(slot).is_some() {
            found_table += 1;
        }
        if background_table
            .get(&(*slot as u32 % (BACKGROUND_SLOTS + 2)))
            .is_some()
        {
            found_table += 1;
        }
    }
    let table = start.elapsed();

    assert_eq!(found, found_table, "the same slots are found either way");
    let _ = background_queries;

    let each = |d: std::time::Duration| d.as_secs_f64() * 1e9 / (LOOKUPS as f64 * 2.0);
    println!(
        "lookups={}  BTreeMap={:.1} ns/lookup  slot-table={:.1} ns/lookup  ratio={:.2}%",
        LOOKUPS * 2,
        each(tree),
        each(table),
        100.0 * table.as_secs_f64() / tree.as_secs_f64()
    );
    // A 60x30 tile room plus its instances is about 2,100 lookups a frame.
    println!(
        "per 2,100 lookups: BTreeMap={:.1} us  slot-table={:.1} us  saved={:.1} us/frame",
        each(tree) * 2_100.0 / 1e3,
        each(table) * 2_100.0 / 1e3,
        (each(tree) - each(table)) * 2_100.0 / 1e3
    );
}
