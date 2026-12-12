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
        field72: u32::MAX,
        relative: false,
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
    w.objects.push(def(
        "a",
        vec![Event {
            group: 0,
            kind: 0,
            actions: vec![action(0, "action_kill_object", vec![])],
        }],
        -1,
    ));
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
    assert!(
        !w.get_ref(id).map(|i| i.alive).unwrap_or(false),
        "the tail killed the caller"
    );
    assert_eq!(w.count(), 1, "the block created one instance");
    assert!(
        w.live().all(|i| i.object == 1),
        "and it is the second object"
    );
}

#[test]
fn a_collision_event_is_not_concatenated_with_the_parents() {
    let mut w = World::default();
    w.objects.push(def(
        "parent",
        vec![Event {
            group: 4,
            kind: 0,
            actions: vec![action(0, "action_create_object", vec![0])],
        }],
        -1,
    ));
    let child = 1;
    w.objects.push(def(
        "child",
        vec![Event {
            group: 4,
            kind: 0,
            actions: vec![action(0, "action_create_object", vec![0])],
        }],
        0,
    ));
    let id = w.create(child);
    dispatch(&mut w, id, 4, 0).unwrap();
    // FUN_004b1e34 returns the FIRST event in the parent chain: the child's
    // own collision event overrides the parent's, it does not run both.
    assert_eq!(w.count(), 2, "child + one created");
}

#[test]
fn a_collision_event_inherits_from_a_parent_when_the_child_has_none() {
    let mut w = World::default();
    w.objects.push(def(
        "parent",
        vec![Event {
            group: 4,
            kind: 0,
            actions: vec![action(0, "action_create_object", vec![0])],
        }],
        -1,
    ));
    w.objects.push(def("child", vec![], 0));
    let id = w.create(1);
    dispatch(&mut w, id, 4, 0).unwrap();
    assert_eq!(w.count(), 2, "the parent's collision event ran");
}

#[test]
fn a_collision_event_can_name_a_parent_of_the_other_instance() {
    let mut w = World::default();
    // Self accepts a collision with the other object's PARENT (object 2), not
    // the child (object 3). FUN_004b1e34's second loop walks the other chain.
    w.objects.push(def(
        "self",
        vec![Event {
            group: 4,
            kind: 1,
            actions: vec![action(0, "action_create_object", vec![0])],
        }],
        -1,
    ));
    w.objects.push(def("other-parent", vec![], -1));
    w.objects.push(def("other-child", vec![], 1));
    let me = w.create(0);
    let other = w.create(2);
    w.other_id = other;
    dispatch(&mut w, me, 4, 2).unwrap();
    assert_eq!(w.count(), 3, "the parent-of-other event ran");
}

#[test]
fn a_non_collision_event_inherits_from_the_parent() {
    let mut w = World::default();
    w.objects.push(def(
        "parent",
        vec![Event {
            group: 0,
            kind: 0,
            actions: vec![action(0, "action_create_object", vec![2])],
        }],
        -1,
    ));
    w.objects.push(def("child", vec![], 0));
    w.objects.push(def("safe", vec![], -1));
    let id = w.create(1);
    dispatch(&mut w, id, 0, 0).unwrap();
    assert_eq!(w.count(), 2, "the parent's Create event ran for the child");
}

#[test]
fn a_non_collision_event_inherits_but_the_child_overrides_it() {
    let mut w = World::default();
    w.objects.push(def(
        "parent",
        vec![Event {
            group: 0,
            kind: 0,
            actions: vec![action(0, "action_create_object", vec![2])],
        }],
        -1,
    ));
    w.objects.push(def(
        "child",
        vec![Event {
            group: 0,
            kind: 0,
            actions: vec![action(0, "action_create_object", vec![2])],
        }],
        0,
    ));
    w.objects.push(def("safe", vec![], -1));
    let id = w.create(1);
    dispatch(&mut w, id, 0, 0).unwrap();
    assert_eq!(
        w.count(),
        2,
        "the child's own Create overrides the parent's"
    );
}

#[test]
fn an_action_with_no_function_does_nothing() {
    let mut w = World::default();
    w.objects.push(def(
        "a",
        vec![Event {
            group: 0,
            kind: 0,
            actions: vec![action(0, "", vec![1, 2])],
        }],
        -1,
    ));
    let id = w.create(0);
    dispatch(&mut w, id, 0, 0).unwrap();
    assert_eq!(w.count(), 1);
}

#[test]
fn an_unknown_builtin_names_itself_in_the_error() {
    let mut w = World::default();
    w.objects.push(def(
        "a",
        vec![Event {
            group: 0,
            kind: 0,
            actions: vec![action(0, "action_no_such_thing", vec![])],
        }],
        -1,
    ));
    let id = w.create(0);
    let err = dispatch(&mut w, id, 0, 0).unwrap_err();
    assert!(format!("{err}").contains("action_no_such_thing"), "{err}");
    let _: Option<Value> = None;
}

/// `action_if`'s record carries two parameters: the variable and the value.
/// Every use in the game is `if hspeed = 0`, and the collision handlers depend
/// on it: after reversing a right-walking monster, `hspeed` is -3, so the
/// equality is false and the left-facing sprite is chosen.
#[test]
fn action_if_compares_the_variable_with_its_second_parameter() {
    for (value, expected) in [(-3.0, false), (0.0, true)] {
        let mut w = World::default();
        w.objects.push(def(
            "a",
            vec![Event {
                group: 0,
                kind: 0,
                actions: vec![
                    {
                        let mut a = action(0, "action_if", vec![]);
                        a.str_params = vec!["hspeed".into(), "0".into()];
                        a.bool20 = true;
                        a
                    },
                    action(0, "action_create_object", vec![1]),
                ],
            }],
            -1,
        ));
        w.objects.push(def("b", vec![], -1));
        let id = w.create(0);
        if let Ok(mut inst) = w.get(id) {
            inst.hspeed = value;
        }
        w.self_id = id;
        dispatch(&mut w, id, 0, 0).expect("the event runs");
        assert_eq!(
            w.count(),
            if expected { 2 } else { 1 },
            "hspeed {value} is {expected}"
        );
    }
}

/// A condition's result is true when it is not zero, not when it is at least a
/// half. The game's monsters are the reason: `action_if(hspeed)` on a monster
/// walking left has hspeed = -3, and that is true.
/// `FUN_005295dc`/`FUN_00529be4`: the runner's relative global is
/// `CAction+0x10` ? `CAction+0x4c` : 0. A record with the relative flag set
/// but the gate clear therefore runs absolute, and one with both set adds.
/// All 2628 shipped relative records have the gate set; this pins the
/// executor rule itself, so a future record cannot silently change meaning.
///
/// Kills: copying `relative` into the global without the gate.
#[test]
fn the_relative_flag_is_gated_by_bool16() {
    let mut w = World::default();
    let mut move_to = action(0, "action_move_to", vec![]);
    move_to.str_params = vec!["10".into(), "5".into()];
    move_to.relative = true;
    move_to.bool16 = false;
    w.objects.push(def(
        "a",
        vec![Event {
            group: 0,
            kind: 0,
            actions: vec![move_to],
        }],
        -1,
    ));
    let id = w.create(0);
    w.self_id = id;
    w.get(id).unwrap().x = 100.0;
    w.get(id).unwrap().y = 50.0;
    dispatch(&mut w, id, 0, 0).expect("the event runs");
    let inst = w.get_ref(id).unwrap();
    assert_eq!(
        (inst.x, inst.y),
        (10.0, 5.0),
        "gate clear: the record's relative flag is ignored"
    );

    // With the gate set the same record is an offset; the fix must not turn
    // the flag off.
    w.objects[0].events[0].actions[0].bool16 = true;
    w.clear_action_lists();
    w.get(id).unwrap().x = 100.0;
    w.get(id).unwrap().y = 50.0;
    dispatch(&mut w, id, 0, 0).expect("the event runs");
    let inst = w.get_ref(id).unwrap();
    assert_eq!(
        (inst.x, inst.y),
        (110.0, 55.0),
        "gate set: the offset applies"
    );
}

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
                    {
                        let mut a = action(0, "action_if", vec![]);
                        a.bool20 = true;
                        a
                    },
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
        assert_eq!(
            w.count(),
            if expected { 2 } else { 1 },
            "value {value} is {expected}"
        );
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
    assert!(
        !w.get_ref(id).map(|i| i.alive).unwrap_or(false),
        "the caller is destroyed"
    );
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

/// A "set visible" applied to the parent object reaches the child instance:
/// the object table files an instance under its ancestors, so applies-to is a
/// parent query, not an exact-object comparison.
#[test]
fn applies_to_a_parent_reaches_child_instances() {
    let mut w = World::default();
    let mut a = action(0, "action_set_visible", vec![0]);
    a.invert = true;
    a.field72 = 1;
    w.objects.push(def(
        "exec",
        vec![Event {
            group: 0,
            kind: 0,
            actions: vec![a],
        }],
        -1,
    ));
    w.objects.push(def("parent", vec![], -1));
    w.objects.push(def("child", vec![], 1));
    let child = w.create(2);
    let exec = w.create(0);
    dispatch(&mut w, exec, 0, 0).unwrap();
    assert!(
        !w.get_ref(child).unwrap().visible,
        "the parent-applies-to action reached the child"
    );
}

/// The same target rule for a Set Variable action: its body is GML, and the
/// old target loop compared the object slot exactly, so parent/instance targets
/// ran on nobody.
#[test]
fn set_variable_applies_to_reaches_a_parent_and_an_instance_id() {
    let mut w = World::default();
    let mut by_parent = action(6, "", vec![]);
    by_parent.invert = true;
    by_parent.field72 = 1;
    by_parent.str_params = vec!["seen".into(), "7".into()];
    w.objects.push(def(
        "exec",
        vec![Event {
            group: 0,
            kind: 0,
            actions: vec![by_parent],
        }],
        -1,
    ));
    w.objects.push(def("parent", vec![], -1));
    w.objects.push(def("child", vec![], 1));
    let child = w.create(2);
    let exec = w.create(0);
    dispatch(&mut w, exec, 0, 0).unwrap();
    assert_eq!(
        w.get_ref(child).unwrap().vars.get("seen"),
        Some(&Value::Real(7.0)),
        "the parent query reached the child"
    );

    let mut by_id = action(6, "", vec![]);
    by_id.invert = true;
    by_id.field72 = child as u32;
    by_id.str_params = vec!["idseen".into(), "9".into()];
    w.objects[0].events[0].actions = vec![by_id];
    w.clear_action_lists();
    dispatch(&mut w, exec, 0, 0).unwrap();
    assert_eq!(
        w.get_ref(child).unwrap().vars.get("idseen"),
        Some(&Value::Real(9.0)),
        "the concrete instance-id target ran on that instance"
    );
}
