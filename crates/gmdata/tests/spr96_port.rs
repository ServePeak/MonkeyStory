//! The twin's sprite 96 vs the port's byte-verified read(): same
//! record, same dimensions, same first pixels. Print-only.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::sprite::read;
use gmdata::stream::parse;

#[test]
fn sprite_record_96_port_view() {
    let path = executable().expect("fixture present (G1: no vacuous skips)");
    let bytes = std::fs::read(&path).unwrap();
    let header = find_header(&bytes).unwrap();
    let preamble = find_preamble(&bytes, header).unwrap();
    let data =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let decoded = unshuffle(&preamble, data).unwrap();
    let stream = parse(&decoded).unwrap();
    // The record at STREAM ordinal 96 of the sprites section.
    let recs = &stream.sections[1].records;
    // Walk the stream ordinals the twin's loader walks: every record
    // slot, real or not, in order.
    let mut ordinal = 0u32;
    for rec in recs {
        if ordinal == 96 {
            match rec.decode() {
                Ok(d) => match read(&d) {
                    Ok(sp) => {
                        println!(
                            "sprite 96: name {:?} origin {:?} frames {} dims {:?}",
                            sp.name,
                            sp.origin,
                            sp.frames.len(),
                            sp.frames.first().map(|f| (f.width, f.height))
                        );
                        if let Some(f) = sp.frames.first() {
                            println!("frame0 first 8 px:");
                            for x in 0..8usize {
                                println!("  px {} {:?}", x, &f.pixels()[x * 4..x * 4 + 4]);
                            }
                        }
                    }
                    Err(e) => println!("sprite 96: read err {:?}", e),
                },
                Err(e) => println!("sprite 96: decode err {:?}", e),
            }
            return;
        }
        ordinal += 1;
    }
    panic!("no ordinal 96");
}
