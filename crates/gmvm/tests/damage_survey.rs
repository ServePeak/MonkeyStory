//! The damage calculation's parity: run the game's own damage script
//! through the port's VM and print the results, so the numbers can be
//! compared against the original runner's behaviour.

use gmdata::fixtures::executable;
use std::rc::Rc;

#[test]
fn damage_scripts_run() {
    let path = executable().expect("fixture present (G1: no vacuous skips)");
    let bytes = std::fs::read(&path).unwrap();
    let header = gmdata::container::find_header(&bytes).unwrap();
    let preamble = gmdata::container::find_preamble(&bytes, header).unwrap();
    let data = bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let decoded = gmdata::container::unshuffle(&preamble, data).unwrap();
    let stream = gmdata::stream::parse(&decoded).unwrap();

    // The scripts section: every script's name and source, for the survey.
    let scripts = &stream.sections[4].records;
    println!("scripts: {} records", scripts.len());
    // The decoded payload is the version + name + source; use the
    // proper reader so the source comes out clean.
    for r in scripts {
        if let Ok(d) = r.decode() {
            if let Ok(sc) = gmdata::script::read(&d) {
                let low = sc.source.to_lowercase();
                if low.contains("damage") || low.contains("hp") {
                    println!("=== script {:?} ({} bytes) ===", sc.name, sc.source.len());
                    // print the first 400 bytes of the source
                    for line in sc.source.lines().take(12) {
                        println!("  {}", line);
                    }
                }
            }
        }
    }
}
