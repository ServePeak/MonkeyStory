//! The stat-alloc buttons' calc parity: "HP Up" etc. carry the game's
//! own level-up arithmetic. Print each stat button's Left Pressed
//! action's code so the port's VM execution can be compared against it.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::object::read;
use gmdata::stream::parse;

#[test]
fn stat_button_calcs() {
    let path = executable().expect("fixture present (G1: no vacuous skips)");
    let bytes = std::fs::read(&path).unwrap();
    let header = find_header(&bytes).unwrap();
    let preamble = find_preamble(&bytes, header).unwrap();
    let data =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let decoded = unshuffle(&preamble, data).unwrap();
    let stream = parse(&decoded).unwrap();
    let objs = &stream.sections[7].records;
    for rec in objs {
        let Ok(d) = rec.decode() else { continue };
        let Ok(o) = read(&d) else { continue };
        let is_stat = matches!(
            o.name.as_str(),
            "HP Up" | "MPUp" | "attkup" | "defup" | "magicup" | "accup" | "mdefup" | "avoidup"
        );
        if !is_stat {
            continue;
        }
        println!("=== {} ===", o.name);
        for e in &o.events {
            if e.group != 6 {
                continue;
            }
            for a in &e.actions {
                println!(
                    "  action {:?} f04={} f08={} f0c={} f28={} ints {:?} rel={} strs {:?} code {}b",
                    a.name,
                    a.f04,
                    a.f08,
                    a.f0c,
                    a.field28,
                    a.int_params,
                    a.relative,
                    a.str_params,
                    a.code.len()
                );
                for line in a.code.lines().take(10) {
                    println!("    {}", line);
                }
            }
        }
    }
}
