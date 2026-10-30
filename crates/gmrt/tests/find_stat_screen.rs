//! Which room hosts the stat-alloc buttons (the MPUp object)?
//! Print-only; the rooms section order is the stream's.

use gmdata::fixtures::executable;
use gmdata::object::read;
use gmdata::room::read as read_room;
use gmdata::stream::parse;

#[test]
fn find_stat_screen_room() {
    let Some(path) = executable() else { return };
    let bytes = std::fs::read(&path).unwrap();
    let header = gmdata::container::find_header(&bytes).unwrap();
    let preamble = gmdata::container::find_preamble(&bytes, header).unwrap();
    let data = bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len]
        .to_vec();
    let decoded = gmdata::container::unshuffle(&preamble, data).unwrap();
    let stream = parse(&decoded).unwrap();
    // objects first: the MPUp slot
    let objs = &stream.sections[7].records;
    let mut mpup_slot = None;
    for (i, r) in objs.iter().enumerate() {
        if let Ok(d) = r.decode() {
            if let Ok(o) = read(&d) {
                if o.name == "MPUp" {
                    mpup_slot = Some(i);
                }
            }
        }
    }
    let Some(mpup_slot) = mpup_slot else {
        println!("MPUp not found");
        return;
    };
    println!("MPUp object slot: {mpup_slot}");
    // the rooms: which room's instances reference that object slot?
    for (i, r) in stream.sections[8].records.iter().enumerate() {
        let Ok(d) = r.decode() else { continue };
        let Ok(room) = read_room(&d) else { continue };
        let n = room
            .instances
            .iter()
            .filter(|inst| inst.fields[2] == mpup_slot as u32)
            .count();
        if n > 0 {
            println!("room {i} {:?}: {n} MPUp instances", room.name);
        }
    }
}
