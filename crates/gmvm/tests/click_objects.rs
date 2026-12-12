//! Which objects carry mouse events (group 6, kinds 4 = Left Pressed,
//! 50-52 = the held buttons, 53-55 = the released)? A survey from the
//! game's own records — the input wiring's coverage check.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::object::read;
use gmdata::stream::parse;

#[test]
fn mouse_event_objects() {
    let path = executable().expect("fixture present (G1: no vacuous skips)");
    let bytes = std::fs::read(&path).unwrap();
    let header = find_header(&bytes).unwrap();
    let preamble = find_preamble(&bytes, header).unwrap();
    let data =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let decoded = unshuffle(&preamble, data).unwrap();
    let stream = parse(&decoded).unwrap();
    // objects = sections[7] (the FUN_00544fa0 order: sounds 0, sprites 1,
    // backgrounds 2, paths 3, scripts 4, fonts 5, timelines 6, objects 7,
    // rooms 8)
    let objs = &stream.sections[7].records;
    let mut with_mouse = 0;
    let mut with_left_pressed = 0;
    for rec in objs {
        let Ok(d) = rec.decode() else { continue };
        let Ok(o) = read(&d) else { continue };
        let mut left_pressed = false;
        let mut has_mouse = false;
        for e in &o.events {
            if e.group == 6 {
                has_mouse = true;
                if e.kind == 4 {
                    left_pressed = true;
                }
            }
        }
        if has_mouse {
            with_mouse += 1;
            println!(
                "mouse: {:?} events {:?}",
                o.name,
                o.events
                    .iter()
                    .filter(|e| e.group == 6)
                    .map(|e| e.kind)
                    .collect::<Vec<_>>()
            );
        }
        if left_pressed {
            with_left_pressed += 1;
        }
    }
    println!("objects with mouse events: {with_mouse}; with Left Pressed: {with_left_pressed}");
}
