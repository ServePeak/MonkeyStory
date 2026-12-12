//! Does object 125 carry a (8,0) Draw event? The port's byte-verified
//! object walk answers; the C twin's skip-walker segfaults. Print-only.
//!
//! FINDING (verified 2026-10-30): object 125 = "cursorobject" — the
//! mouse cursor. Its events are groups 3 (alarm), 6 (key), 7 (mouse):
//! NO Draw event, so GM auto-draws its sprite and the twin's static
//! draw is right. Its Step events move it to the live mouse position,
//! so the boot parity's 24-pixel residue (24/19200, rect (48,256)) is
//! the cursor's capture-time position in the oracle, not an engine
//! difference. The boot title's non-input pixels are 1:1.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::object::read;
use gmdata::stream::parse;

#[test]
fn object_125_events() {
    let path = executable().expect("fixture present (G1: no vacuous skips)");
    let bytes = std::fs::read(&path).unwrap();
    let header = find_header(&bytes).unwrap();
    let preamble = find_preamble(&bytes, header).unwrap();
    let data =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let decoded = unshuffle(&preamble, data).unwrap();
    let stream = parse(&decoded).unwrap();
    // objects = sections[TWIN_SEC_OBJECTS = 7] per the section order
    let objs = &stream.sections[7].records;
    let mut seen = 0u32;
    for rec in objs {
        if seen == 125 {
            match rec.decode() {
                Ok(d) => match read(&d) {
                    Ok(o) => {
                        println!(
                            "obj 125: name {:?} sprite(f04) {} events {}",
                            o.name,
                            o.f04,
                            o.events.len()
                        );
                        for e in &o.events {
                            println!(
                                "  event group {} kind {} actions {}",
                                e.group,
                                e.kind,
                                e.actions.len()
                            );
                        }
                    }
                    Err(e) => println!("obj 125: read err {e:?}"),
                },
                Err(e) => println!("obj 125: decode err {e:?}"),
            }
            return;
        }
        seen += 1;
    }
    panic!("object 125 not reached");
}
