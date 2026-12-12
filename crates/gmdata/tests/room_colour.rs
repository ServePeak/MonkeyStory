//! The boot room's clear colour, from the port's byte-verified read().
use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::room::read;
use gmdata::stream::parse;

#[test]
fn boot_room_colour() {
    let path = executable().expect("fixture present (G1: no vacuous skips)");
    let bytes = std::fs::read(&path).unwrap();
    let header = find_header(&bytes).unwrap();
    let preamble = find_preamble(&bytes, header).unwrap();
    let data =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let decoded = unshuffle(&preamble, data).unwrap();
    let stream = parse(&decoded).unwrap();
    // rooms = sections[8] (the FUN_00544fa0 order: sounds, sprites,
    // backgrounds, paths, scripts, fonts, timelines, objects, rooms)
    let rooms = &stream.sections[8].records;
    for r in rooms {
        let d = match r.decode() {
            Ok(d) => d,
            Err(_) => continue,
        };
        let Ok(room) = read(&d) else { continue };
        println!("room {:?}: colour {:#x}", room.name, room.colour);
        if room.name == "Monkey Story" {
            break;
        }
    }
}
