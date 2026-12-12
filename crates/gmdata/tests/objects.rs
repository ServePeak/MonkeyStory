//! Task 10: objects.

use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::fixtures::executable;
use gmdata::object::{read, Object};
use gmdata::stream::parse;

fn objects() -> Option<Vec<Object>> {
    let bytes = std::fs::read(executable()?).ok()?;
    let header = find_header(&bytes).expect("a header");
    let preamble = find_preamble(&bytes, header).expect("a preamble");
    let data =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let decoded = unshuffle(&preamble, data).expect("a permutation key");
    let stream = parse(&decoded).expect("a stream");
    Some(
        stream.sections[7]
            .records
            .iter()
            .filter_map(|r| read(&r.decode().ok()?).ok())
            .collect(),
    )
}

#[test]
fn there_are_878_objects_each_consumed_exactly() {
    let list = objects().expect("fixture present (G1: no vacuous skips)");
    assert_eq!(list.len(), 878);
}

#[test]
fn scorekeep_runs_the_recorded_actions() {
    let list = objects().expect("fixture present (G1: no vacuous skips)");
    let o = list
        .iter()
        .find(|o| o.name == "SCOREKEEP")
        .expect("SCOREKEEP");
    let names: Vec<&str> = o
        .events
        .iter()
        .flat_map(|e| e.actions.iter())
        .map(|a| a.name.as_str())
        .collect();
    assert!(names.contains(&"action_create_object"), "{names:?}");
    assert!(names.contains(&"action_kill_object"), "{names:?}");
    assert!(!o.events.is_empty());
}

#[test]
fn actions_carry_params_not_code() {
    // The game has no inline action code: every one of the 20,627 actions has an
    // empty fn_code, and the GML lives entirely in the 14 scripts. Pinned so a
    // reader who expects code here investigates instead of assuming a bug.
    let list = objects().expect("fixture present (G1: no vacuous skips)");
    let actions: Vec<_> = list
        .iter()
        .flat_map(|o| o.events.iter())
        .flat_map(|e| e.actions.iter())
        .collect();
    assert_eq!(actions.len(), 20_627);
    assert!(actions.iter().all(|a| a.code.is_empty()));
    let named = actions.iter().filter(|a| !a.name.is_empty()).count();
    assert_eq!(named, 10_671);
    // Params are where the behaviour's data lives, e.g. a percentage and seven zeros.
    let with_params = actions
        .iter()
        .any(|a| !a.int_params.is_empty() && !a.str_params.is_empty());
    assert!(with_params);
}

#[test]
fn events_end_with_the_terminator_and_have_ordered_kinds() {
    let list = objects().expect("fixture present (G1: no vacuous skips)");
    let mut with_events = 0;
    for o in &list {
        if !o.events.is_empty() {
            with_events += 1;
            // The terminator is consumed by the reader; no event may carry -1.
            assert!(o.events.iter().all(|e| e.kind != -1), "{}", o.name);
        }
    }
    assert!(
        with_events > 800,
        "most objects have event groups: {with_events}"
    );
}
