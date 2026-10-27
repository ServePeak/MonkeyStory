#[test]
fn dump_title_instances() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let bytes = std::fs::read(&path).unwrap();
    let hdr = gmdata::container::find_header(&bytes).unwrap();
    let pre = gmdata::container::find_preamble(&bytes, hdr).unwrap();
    let payload = bytes[pre.payload_offset..].to_vec();
    let decoded = gmdata::container::unshuffle(&pre, &payload).unwrap();
    let stream = gmdata::stream::parse(&decoded).unwrap();
    let room_rec = stream.sections[8].records.iter().find(|r| r.slot == 1).expect("slot 1");
    let room = gmdata::room::read(&room_rec.payload).expect("room parse");
    println!("title room: {}x{} speed={} instances={}", room.width, room.height, room.speed, room.instances.len());
}
