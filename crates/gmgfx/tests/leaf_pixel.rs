//! One leaf-edge pixel, three ways: the port's frame, the twin's
//! render, the oracle's capture, and sprite 51's own source pixel.
use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::sprite::read;
use gmdata::stream::parse;

#[test]
fn leaf_edge_pixel_sources() {
    let path = executable().expect("fixture present (G1: no vacuous skips)");
    let bytes = std::fs::read(&path).unwrap();
    let header = find_header(&bytes).unwrap();
    let preamble = find_preamble(&bytes, header).unwrap();
    let data =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let decoded = unshuffle(&preamble, data).unwrap();
    let stream = parse(&decoded).unwrap();
    let sprites = &stream.sections[1].records;
    let mut seen = 0u32;
    for r in sprites {
        if seen == 51 {
            let d = r.decode().unwrap();
            let s = read(&d).unwrap();
            println!(
                "sprite 51: {:?} {}x{} frames {}",
                s.name,
                s.frames[0].width,
                s.frames[0].height,
                s.frames.len()
            );
            // the leaf's pixel at (60,52) — the sprite-space coords of
            // the render's (556,376) with the sprite at (496,324)
            for (x, y) in [(60u32, 52u32), (61, 52), (60, 53), (44, 60), (64, 60)] {
                let i = ((y * s.frames[0].width + x) * 4) as usize;
                println!("  px ({x},{y}): {:?}", &s.frames[0].pixels()[i..i + 4]);
            }
            return;
        }
        seen += 1;
    }
    panic!("sprite 51 not reached");
}
