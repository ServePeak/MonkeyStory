//! Which actions the game actually calls, and the semantics of the ones it calls.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::object::{read as read_object, Object};
use gmdata::stream::parse as parse_stream;
use std::collections::BTreeMap;

fn objects() -> Option<Vec<Object>> {
    let bytes = std::fs::read(executable()?).ok()?;
    let header = find_header(&bytes).expect("header");
    let preamble = find_preamble(&bytes, header).expect("preamble");
    let data = bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let stream = parse_stream(&unshuffle(&preamble, data).expect("key")).expect("stream");
    Some(
        stream.sections[7]
            .records
            .iter()
            .filter_map(|r| read_object(&r.decode().ok()?).ok())
            .collect(),
    )
}

#[test]
fn report_the_action_surface() {
    let Some(list) = objects() else { return };
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut kinds: BTreeMap<u32, usize> = BTreeMap::new();
    for o in &list {
        for e in &o.events {
            for a in &e.actions {
                *kinds.entry(a.f04).or_default() += 1;
                *kinds.entry(1000 + a.f0c).or_default() += 1;
                if !a.name.is_empty() && !a.name.starts_with("action_") {
                    *counts.entry(a.name.clone()).or_default() += 1;
                }
                if !a.name.is_empty() {
                    *counts.entry(a.name.clone()).or_default() += 1;
                }
            }
        }
    }
    eprintln!("f04 kinds: {kinds:?}");
    let mut f08s: BTreeMap<u32, usize> = BTreeMap::new();
    let mut flags: BTreeMap<String, usize> = BTreeMap::new();
    for o in &list {
        for e in &o.events {
            for a in &e.actions {
                *f08s.entry(a.f08).or_default() += 1;
                *flags.entry(format!("{}{}{}", a.bool16 as u8, a.bool20 as u8, a.bool24 as u8)).or_default() += 1;
            }
        }
    }
    let mut top: Vec<(u32, usize)> = f08s.into_iter().collect();
    top.sort_by(|a, b| b.1.cmp(&a.1));
    eprintln!("f08 top: {:?}", &top[..top.len().min(12)]);
    eprintln!("flags: {flags:?}");
    let mut v: Vec<(String, usize)> = counts.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1));
    eprintln!("distinct actions: {}", v.len());
    for (name, n) in v.iter().take(30) {
        eprintln!("  {n:5} {name}");
    }
    // The shape of a conditional: what action_if_variable carries.
    let mut shown = 0;
    for o in &list {
        for e in &o.events {
            for a in &e.actions {
                if a.name == "action_if_variable" && shown < 3 {
                    eprintln!("if_variable kind={} ints={:?} strs={:?}", a.f0c, a.int_params, a.str_params);
                    shown += 1;
                }
            }
        }
    }
    assert!(!v.is_empty());
}
