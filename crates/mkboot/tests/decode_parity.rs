//! The decode-parity gate (docs/decode-parity.md).
//!
//! Every field the audit marked **proven** is re-checked here against the
//! user's own executable, so a future type drift fails loudly. Unlike the
//! rest of the suite, the gate does NOT silently return when
//! `MONKEYSTORY_EXE` is unset: a gate that skips measures nothing.

use std::path::Path;

fn load() -> (mkboot::Game, gmdata::stream::Stream) {
    let path = std::env::var("MONKEYSTORY_EXE").unwrap_or_else(|_| {
        panic!(
            "MONKEYSTORY_EXE is unset: the decode gate needs the user's own \
             MonkeyStoryv400.exe to measure against"
        )
    });
    mkboot::load(Path::new(&path)).expect("load")
}

#[test]
fn the_gate_runs() {
    let (game, _) = load();
    assert!(!game.objects.is_empty(), "the object table is loaded");
}

/// The runner keeps an object's depth in a Delphi Integer (CObject+0x0c):
/// 522 of the 878 records are negative, SCOREKEEP is -10. The u32 read that
/// shipped turned each of them into ~4.29e9 and reordered the world.
#[test]
fn negative_object_depths_decode_signed() {
    let (game, _) = load();
    let neg: Vec<(String, i32)> = game
        .objects
        .iter()
        .flatten()
        .filter(|o| o.f0c < 0)
        .map(|o| (o.name.clone(), o.f0c))
        .collect();
    assert!(
        neg.len() >= 500,
        "the audit's 522 negative-depth records, got {}",
        neg.len()
    );
    let scorekeep = neg.iter().find(|(n, _)| n == "SCOREKEEP");
    assert_eq!(
        scorekeep,
        Some(&("SCOREKEEP".to_string(), -10)),
        "the audit's own check record"
    );
}

/// The runner widens an instance's x and y with the x86 `fild` conversion
/// (signed) into CInstance+0x50/+0x58: 15,687 of 42,947 room records have a
/// negative coordinate. The u32 read shipped displaced them by ~4.29e9.
#[test]
fn negative_room_instances_decode_signed() {
    let (game, _) = load();
    let mut total = 0u32;
    let mut neg = 0u32;
    for r in game.rooms.iter().flatten() {
        for i in &r.instances {
            total += 1;
            if i.fields[0] < 0 || i.fields[1] < 0 {
                neg += 1;
            }
        }
    }
    assert!(total > 40_000, "the room table is complete, got {total}");
    assert!(
        neg > 15_000,
        "the audit's 15,687 negative-coordinate instances, got {neg}"
    );
}

/// The tile record's 8th dword is the runner's per-tile depth (CTile+0x28,
/// signed); the gate pins it so the render path cannot drop it again.
#[test]
fn tiles_keep_their_depth() {
    let (game, _) = load();
    let mut with_tiles = 0u32;
    let mut depths: Vec<i32> = Vec::new();
    for r in game.rooms.iter().flatten() {
        if !r.tiles.is_empty() {
            with_tiles += 1;
        }
        for t in &r.tiles {
            depths.push(t.0[7] as i32);
        }
    }
    assert!(
        with_tiles > 10,
        "the audit's tile-bearing rooms, got {with_tiles}"
    );
    assert!(
        depths.iter().any(|d| *d < 0),
        "the game authors negative tile depths (foreground tiles); the field must stay signed and reach the render path"
    );
}

/// The stream's six named constants are the game's own (`map_view`,
/// `horizontal_indent`, `vertical_indent`, `back_alpha`, `back_color`,
/// `map_size`). Dropping them left every identifier reading 0, which made the
/// minimap rectangle `room_width / 0` wide and put the overlay at (0,0)
/// instead of its asked inset. Kills that drop.
#[test]
fn the_constants_section_reaches_the_world() {
    let (game, _) = load();
    let cage = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Cage")
        .expect("the cage room");
    let w = mkboot::booted_world(&game, cage).expect("the cage boots");
    for (name, want) in [
        ("map_view", 0.0),
        ("horizontal_indent", 10.0),
        ("vertical_indent", 48.0),
        ("back_alpha", 0.5),
        ("back_color", 0x0040_4040 as f64),
        ("map_size", 16.0),
    ] {
        assert_eq!(w.constants.get(name).copied(), Some(want), "{name}");
    }
}
