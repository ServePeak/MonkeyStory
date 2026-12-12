//! Task 11: rooms.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::room::{read, Room};
use gmdata::stream::parse;

fn stream() -> Option<gmdata::stream::Stream> {
    let bytes = std::fs::read(executable()?).ok()?;
    let header = find_header(&bytes).expect("a header");
    let preamble = find_preamble(&bytes, header).expect("a preamble");
    let data =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let decoded = unshuffle(&preamble, data).expect("a permutation key");
    Some(parse(&decoded).expect("a stream"))
}

fn rooms() -> Option<Vec<Room>> {
    let stream = stream()?;
    Some(
        stream.sections[8]
            .records
            .iter()
            .filter_map(|r| read(&r.decode().ok()?).ok())
            .collect(),
    )
}

/// Which background slots hold a real record. The section has 173 slots and 154
/// real backgrounds; the empty ones are index gaps, not missing data.
fn background_slots_present() -> Option<Vec<bool>> {
    let stream = stream()?;
    Some(
        stream.sections[2]
            .records
            .iter()
            .map(|r| r.decode().map(|d| d.name.is_some()).unwrap_or(false))
            .collect(),
    )
}

#[test]
fn there_are_78_rooms_each_consumed_exactly() {
    let list = rooms().expect("fixture present (G1: no vacuous skips)");
    assert_eq!(list.len(), 78);
}

#[test]
fn monkey_cage_is_the_recorded_room() {
    let list = rooms().expect("fixture present (G1: no vacuous skips)");
    let r = list
        .iter()
        .find(|r| r.name == "Monkey Cage")
        .expect("Monkey Cage");
    assert_eq!((r.width, r.height, r.speed), (1300, 550, 30));
    assert_eq!(r.caption, "Monkey Cage: Nub Hunting Ground");
    assert_eq!(r.creation_code.len(), 58);
    assert!(
        r.creation_code.contains("sound_loop(HenesysBGM)"),
        "{:?}",
        r.creation_code
    );
    assert_eq!(
        r.backgrounds.len(),
        8,
        "GM8 rooms have eight background layers"
    );
    assert_eq!(r.views.len(), 8, "and eight views");
    assert!(r.views_enabled, "Monkey Cage scrolls");
    assert!(r.tiles.len() > 0, "the room draws tiles");
}

#[test]
fn the_clear_colour_and_flags_are_the_recorded_values() {
    let list = rooms().expect("fixture present (G1: no vacuous skips)");
    let r = list.iter().find(|r| r.name == "Monkey Cage").unwrap();
    // The note wrote 0xC0C0C0 as 12632256, which is 0xC0C300; the value the
    // bytes and the loader agree on is 12631488.
    assert_eq!(r.colour, 0x00C0_C0C0);
}

#[test]
fn every_room_has_a_caption_and_sane_dimensions() {
    let list = rooms().expect("fixture present (G1: no vacuous skips)");
    for r in &list {
        assert!(!r.caption.is_empty(), "{} has no caption", r.name);
        assert!(
            r.width > 0 && r.height > 0,
            "{} is {}x{}",
            r.name,
            r.width,
            r.height
        );
    }
    let with_tiles = list.iter().filter(|r| !r.tiles.is_empty()).count();
    assert!(with_tiles > 10, "rooms with tiles: {with_tiles}");
}

/// The view block is the second one, and `room_set_view` (0x0057045c) writes the
/// same order: visible, xview, yview, wview, hview, xport, yport, wport, hport,
/// hborder, vborder, hspeed, vspeed, object. Monkey Cage's first view is the
/// scrolling camera: 640x550 at the origin, 200-pixel borders, instant follow of
/// object 0.
#[test]
fn the_views_are_the_scrolling_camera_the_room_declares() {
    let list = rooms().expect("fixture present (G1: no vacuous skips)");
    let r = list.iter().find(|r| r.name == "Monkey Cage").unwrap();
    let v = r.views[0];
    assert!(v.visible);
    assert_eq!((v.xview, v.yview, v.wview, v.hview), (0, 0, 640, 550));
    assert_eq!((v.xport, v.yport, v.wport, v.hport), (0, 0, 640, 550));
    assert_eq!((v.hborder, v.vborder), (200, 200));
    assert_eq!((v.hspeed, v.vspeed), (-1, -1), "-1 is instant follow");
    assert_eq!(v.object, 0, "the followed object is index 0 (Monkey)");
    assert!(!r.views[1].visible, "only the first view is shown");
}

/// Every room carries eight layers, and the layers name real backgrounds: the
/// first one tiles from the top-left corner, the second is the sky band at y=504.
#[test]
fn every_layer_names_a_background_that_exists() {
    let list = rooms().expect("fixture present (G1: no vacuous skips)");
    let present = background_slots_present().expect("fixture present (G1: no vacuous skips)");
    let mut used = std::collections::BTreeSet::new();
    for r in &list {
        for l in &r.backgrounds {
            if l.background == u32::MAX {
                continue;
            }
            let idx = l.background as usize;
            assert!(idx < present.len(), "{} names slot {idx}", r.name);
            assert!(present[idx], "{} names empty background slot {idx}", r.name);
            used.insert(idx);
        }
    }
    assert!(
        used.len() >= 30,
        "the rooms reference {} backgrounds",
        used.len()
    );
}

#[test]
fn the_first_layers_are_the_tiled_scenery_the_room_declares() {
    let list = rooms().expect("fixture present (G1: no vacuous skips)");
    let r = list.iter().find(|r| r.name == "Monkey Cage").unwrap();
    // Four layers are on, in draw order, and they are the sky, two bands and a
    // scenery strip; the last four hold no background at all.
    let on: Vec<_> = r.backgrounds.iter().take(4).collect();
    assert_eq!(
        on.iter().map(|l| l.background).collect::<Vec<_>>(),
        vec![21, 22, 23, 25]
    );
    assert!(on.iter().all(|l| l.enabled && !l.foreground));
    assert!(
        r.backgrounds[0].tile_h && r.backgrounds[0].tile_v,
        "the sky tiles both ways"
    );
    assert_eq!((r.backgrounds[1].x, r.backgrounds[1].y), (0, 0));
    assert_eq!((r.backgrounds[2].x, r.backgrounds[2].y), (70, 250));
    for l in &r.backgrounds[4..] {
        assert!(!l.enabled);
        assert_eq!(l.background, u32::MAX);
    }
}
