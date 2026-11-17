//! Task 4: event and action dispatch.

use gmdata::object::{Action, Event, Object};
use gmrt::events::dispatch;
use gmrt::world::{ObjectDef, World};
use gmvm::value::Value;

/// Build an action with the given *kind* (GM's kind field is f0c).
fn action(kind: u32, name: &str, ints: Vec<u32>) -> Action {
    Action {
        f04: 1,
        f0c: kind,
        f08: 0,
        bool16: false,
        bool20: false,
        bool24: false,
        invert: false,
        field28: 0,
        name: name.into(),
        code: String::new(),
        field36: 0,
        int_params: ints,
        field72: u32::MAX, relative: false,
        negate: false,
        str_params: vec![],
    }
}

fn record(events: Vec<Event>, parent: u32) -> Object {
    Object {
        name: "t".into(),
        f04: u32::MAX,
        f08: false,
        f09: true,
        f0c: 0,
        f10: false,
        f14: parent,
        f18: u32::MAX,
        events,
    }
}

fn def(name: &str, events: Vec<Event>, parent: i32) -> ObjectDef {
    let rec = record(events, if parent < 0 { u32::MAX } else { parent as u32 });
    let mut d = ObjectDef::from_record(name.into(), &rec, 0.0);
    d.parent = parent;
    d
}

#[test]
fn a_standard_action_is_dispatched_by_name() {
    let mut w = World::default();
    w.objects.push(def("a", vec![Event { group: 0, kind: 0, actions: vec![action(0, "action_kill_object", vec![])] }], -1));
    let id = w.create(0);
    dispatch(&mut w, id, 0, 0).unwrap();
    assert_eq!(w.count(), 0, "the kill action destroyed the instance");
}

#[test]
fn actions_run_in_file_order() {
    let mut w = World::default();
    // Two creates of object 0, then the caller dies.
    w.objects.push(def(
        "a",
        vec![Event {
            group: 3,
            kind: 0,
            actions: vec![
                action(0, "action_create_object", vec![0]),
                action(0, "action_create_object", vec![0]),
                action(0, "action_kill_object", vec![]),
            ],
        }],
        -1,
    ));
    let id = w.create(0);
    dispatch(&mut w, id, 3, 0).unwrap();
    assert_eq!(w.count(), 2, "two creates survived, the caller died");
}

#[test]
fn a_block_runs_its_members_and_ends_at_the_marker() {
    let mut w = World::default();
    // The block creates a *second* object, which has no Create event: an object
    // whose Create event creates another instance of itself would run that same
    // event for ever, in GameMaker as much as here.
    w.objects.push(def(
        "a",
        vec![Event {
            group: 0,
            kind: 0,
            actions: vec![
                action(1, "", vec![]),
                action(0, "action_create_object", vec![1]),
                action(2, "", vec![]),
                action(0, "action_kill_object", vec![]),
            ],
        }],
        -1,
    ));
    w.objects.push(def("b", vec![], -1));
    let id = w.create(0);
    dispatch(&mut w, id, 0, 0).unwrap();
    assert!(w.get_ref(id).is_none(), "the tail killed the caller");
    assert_eq!(w.count(), 1, "the block created one instance");
    assert!(w.live().all(|i| i.object == 1), "and it is the second object");
}

#[test]
fn a_collision_event_runs_the_parents_actions_too() {
    let mut w = World::default();
    w.objects.push(def("parent", vec![Event { group: 4, kind: 0, actions: vec![action(0, "action_create_object", vec![0])] }], -1));
    let child = 1;
    w.objects.push(def("child", vec![Event { group: 4, kind: 0, actions: vec![action(0, "action_create_object", vec![0])] }], 0));
    let id = w.create(child);
    dispatch(&mut w, id, 4, 0).unwrap();
    // The child's and the parent's lists both ran: two creates.
    assert_eq!(w.count(), 3, "child + two created");
}

#[test]
fn a_non_collision_event_does_not_inherit() {
    let mut w = World::default();
    w.objects.push(def("parent", vec![Event { group: 0, kind: 0, actions: vec![action(0, "action_create_object", vec![0])] }], -1));
    w.objects.push(def("child", vec![], 0));
    let id = w.create(1);
    dispatch(&mut w, id, 0, 0).unwrap();
    assert_eq!(w.count(), 1, "the create event is not inherited");
}

#[test]
fn an_action_with_no_function_does_nothing() {
    let mut w = World::default();
    w.objects.push(def("a", vec![Event { group: 0, kind: 0, actions: vec![action(0, "", vec![1, 2])] }], -1));
    let id = w.create(0);
    dispatch(&mut w, id, 0, 0).unwrap();
    assert_eq!(w.count(), 1);
}

#[test]
fn an_unknown_builtin_names_itself_in_the_error() {
    let mut w = World::default();
    w.objects.push(def("a", vec![Event { group: 0, kind: 0, actions: vec![action(0, "action_no_such_thing", vec![])] }], -1));
    let id = w.create(0);
    let err = dispatch(&mut w, id, 0, 0).unwrap_err();
    assert!(format!("{err}").contains("action_no_such_thing"), "{err}");
    let _: Option<Value> = None;
}

/// A condition's result is true when it is not zero, not when it is at least a
/// half. The game's monsters are the reason: `action_if(hspeed)` on a monster
/// walking left has hspeed = -3, and that is true.
#[test]
fn a_condition_is_true_when_it_is_not_zero() {
    for (value, expected) in [(-3.0, true), (0.25, true), (0.0, false), (1.0, true)] {
        let mut w = World::default();
        w.objects.push(def(
            "a",
            vec![Event {
                group: 0,
                kind: 0,
                actions: vec![
                    action(0, "action_if", vec![]),
                    action(0, "action_create_object", vec![1]),
                ],
            }],
            -1,
        ));
        w.objects.push(def("b", vec![], -1));
        // The parameter is an expression: a literal for the test.
        let id = w.create(0);
        let event = &mut w.objects[0].events;
        event[0].actions[0].str_params = vec![format!("{value}")];
        w.self_id = id;
        dispatch(&mut w, id, 0, 0).expect("the event runs");
        assert_eq!(w.count(), if expected { 2 } else { 1 }, "value {value} is {expected}");
    }
}

/// `action_kill_object` (`table_0054b91c`) runs the Destroy event before it
/// clears the alive byte. The old implementation skipped it, which silently
/// removed every death/loot/effect chain behind the game's 1,540 kills.
#[test]
fn kill_object_runs_the_destroy_event() {
    let mut w = World::default();
    // `a`'s Destroy event creates a `b`; if the Destroy event is skipped the
    // b never appears.
    w.objects.push(def(
        "a",
        vec![Event {
            group: 1,
            kind: 0,
            actions: vec![action(0, "action_create_object", vec![1])],
        }],
        -1,
    ));
    w.objects.push(def("b", vec![], -1));
    let id = w.create(0);
    w.self_id = id;
    gmrt::builtins::call(&mut w, "action_kill_object", &[]).unwrap();
    assert!(w.get_ref(id).is_none(), "the caller is destroyed");
    assert_eq!(w.count(), 1, "the Destroy event's create ran");
    assert!(w.live().all(|i| i.object == 1), "and it is the b object");
}

#[test]
fn a_not_question_inverts_the_condition_result() {
    let mut w = World::default();
    let mut condition = action(0, "action_if_number", vec![0, 0, 0]);
    condition.bool20 = true;
    condition.negate = true;
    w.objects.push(def(
        "a",
        vec![Event {
            group: 0,
            kind: 0,
            actions: vec![condition, action(0, "action_create_object", vec![1])],
        }],
        -1,
    ));
    w.objects.push(def("b", vec![], -1));
    let id = w.create(0);
    // One instance exists, so `count == 0` is false; the Not checkbox flips it.
    dispatch(&mut w, id, 0, 0).unwrap();
    assert_eq!(w.count(), 2, "the inverted condition ran its then-branch");
}
