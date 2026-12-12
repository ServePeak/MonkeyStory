//! Task 12: the inventory, compared against the independent reader.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::inventory::{build, render, Inventory};
use gmdata::stream::parse;

fn inventory() -> Option<Inventory> {
    let bytes = std::fs::read(executable()?).ok()?;
    let header = find_header(&bytes).expect("a header");
    let preamble = find_preamble(&bytes, header).expect("a preamble");
    let data =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let stream = parse(&unshuffle(&preamble, data).expect("a permutation key")).expect("a stream");
    Some(build(&stream).expect("an inventory"))
}

#[test]
fn the_counts_are_the_ones_the_independent_reader_reports() {
    let inv = inventory().expect("fixture present (G1: no vacuous skips)");
    let c = &inv.counts;
    assert_eq!(
        (
            c.sounds,
            c.sprites,
            c.backgrounds,
            c.paths,
            c.scripts,
            c.fonts,
            c.timelines,
            c.objects,
            c.rooms,
            c.empty_slots
        ),
        (46, 907, 154, 0, 14, 3, 0, 878, 78, 193)
    );
    // The named records are exactly the sum of the per-type counts.
    let named = c.sounds
        + c.sprites
        + c.backgrounds
        + c.paths
        + c.scripts
        + c.fonts
        + c.timelines
        + c.objects
        + c.rooms;
    assert_eq!(named, 2_080);
    assert_eq!(named + c.empty_slots, 2_273);
}

#[test]
fn the_rendering_is_stable() {
    let inv = inventory().expect("fixture present (G1: no vacuous skips)");
    assert_eq!(render(&inv), render(&inv));
    assert!(render(&inv).starts_with("sounds 46 sprites 907 "));
    let again = inventory().unwrap();
    assert_eq!(inv, again);
}

#[test]
fn every_section_declares_the_stream_version_800() {
    let inv = inventory().expect("fixture present (G1: no vacuous skips)");
    // Section headers all carry 800; the *record* versions differ per type and
    // are checked by each type's own reader (0x2c6 backgrounds, 0x21d rooms...).
    assert_eq!(inv.section_versions, vec![800; 9]);
}

#[test]
fn names_are_never_empty_and_one_duplicate_is_expected() {
    let inv = inventory().expect("fixture present (G1: no vacuous skips)");
    for (label, list) in [
        ("sounds", &inv.sounds),
        ("sprites", &inv.sprites),
        ("backgrounds", &inv.backgrounds),
        ("scripts", &inv.scripts),
        ("fonts", &inv.fonts),
        ("objects", &inv.objects),
        ("rooms", &inv.rooms),
    ] {
        assert!(
            list.iter().all(|n| !n.is_empty()),
            "{label} has an empty name"
        );
    }
    // The game ships seventeen sprites named `hurtl`, all different sizes.
    // Name lookups must therefore resolve by index, never by name.
    let duplicates = inv.sprites.iter().filter(|n| *n == "hurtl").count();
    assert_eq!(duplicates, 17);
}
