//! Which pixels of sprite 96 draw? Print the mask bytes aligned with
//! the decoded pixels at the region the boot comparison flags, plus
//! the mask's own bounding box. Print-only; asserts nothing.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::sprite::read;
use gmdata::stream::parse;

#[test]
fn sprite_96_mask_vs_pixels() {
    let path = executable().expect("fixture present (G1: no vacuous skips)");
    let bytes = std::fs::read(&path).unwrap();
    let header = find_header(&bytes).unwrap();
    let preamble = find_preamble(&bytes, header).unwrap();
    let data =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let decoded = unshuffle(&preamble, data).unwrap();
    let stream = parse(&decoded).unwrap();
    let s = stream.sections[1]
        .records
        .iter()
        .find_map(|r| read(&r.decode().ok()?).ok())
        .filter(|_| true)
        .unwrap_or_else(|| panic!("no sprite decoded"));
    let _ = s;
    // find by index 96 instead: iterate records with their order
    let mut seen = 0;
    for rec in &stream.sections[1].records {
        let Ok(d) = rec.decode() else { continue };
        let Ok(sp) = read(&d) else { continue };
        if seen == 96 {
            println!("sprite 96: {:?} origin {:?}", sp.name, sp.origin);
            let f = &sp.frames[0];
            println!(
                "frame0: {}x{}, mask count {}",
                f.width,
                f.height,
                sp.masks.len()
            );
            if let Some(m) = sp.masks.first() {
                println!(
                    "mask0: {}x{} bbox l{} r{} b{} t{}",
                    m.width, m.height, m.left, m.right, m.bottom, m.top
                );
                for y in 0..6u32 {
                    let mut row = String::new();
                    for x in 0..8u32 {
                        row.push_str(&format!("{:?} ", m.pixels.has((y * m.width + x) as usize)));
                    }
                    println!("mask y={}: {}", y, row);
                }
                // count zero mask bytes in the bbox rows
                let zeros = (0..m.pixels.len()).filter(|&i| !m.pixels.has(i)).count();
                println!("mask zero bytes: {} of {}", zeros, m.pixels.len());
            }
            // the pixels' alignment: top-left 6x8
            for y in 0..6u32 {
                let mut row = String::new();
                for x in 0..8u32 {
                    let i = ((y * f.width + x) * 4) as usize;
                    row.push_str(&format!("{:?} ", &f.pixels()[i..i + 4]));
                }
                println!("px y={}: {}", y, row);
            }
            return;
        }
        seen += 1;
    }
    panic!("sprite 96 not reached");
}
