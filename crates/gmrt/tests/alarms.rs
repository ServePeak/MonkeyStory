//! Alarm dispatch must skip an instance that an earlier alarm killed.
//!
//! Kaiokenbuff's Alarm 2 drains MP and damages the player; when the player
//! reaches 0 HP in the same slot, another alarm destroys the buff. The runner
//! never dispatches to a dead instance, but the old port collected the slot's
//! ids first and then called `dispatch`, which returned "dispatch to a dead
//! instance" and aborted the frame. That was the report "Kaio Ken crashes the
//! game when hitting 0 HP".
//!
//! Kills: the pre-collected id list dispatching to an instance that is no
//! longer alive.

use gmdata::object::{Action, Event, Object};
use gmrt::world::{ObjectDef, World};

fn action(name: &str, field72: u32) -> Action {
    Action {
        f04: 1,
        f0c: 0,
        f08: 0,
        bool16: false,
        bool20: false,
        bool24: false,
        invert: true,
        field28: 0,
        name: name.into(),
        code: String::new(),
        field36: 0,
        int_params: vec![0; 8],
        field72,
        relative: false,
        negate: false,
        str_params: vec![],
    }
}

fn def(events: Vec<Event>) -> ObjectDef {
    let rec = Object {
        name: "alarm".into(),
        f04: u32::MAX,
        f08: false,
        f09: true,
        f0c: 0,
        f10: false,
        f14: u32::MAX,
        f18: u32::MAX,
        events,
    };
    ObjectDef::from_record("alarm".into(), &rec, 0.0)
}

#[test]
fn an_alarm_does_not_dispatch_to_an_instance_an_earlier_alarm_killed() {
    let mut w = World::default();
    w.objects.push(def(vec![Event {
        group: 2,
        kind: 0,
        actions: vec![action("action_kill_object", 0xFFFF_FFFE)],
    }]));
    let first = w.create(0);
    let second = w.create(0);
    w.get(first).unwrap().alarms[0] = 1;
    w.get(second).unwrap().alarms[0] = 1;
    w.other_id = second;

    let fired = gmrt::alarms::phase(&mut w).expect("the dead instance is skipped, not an error");
    assert_eq!(fired, vec![(first, 0)]);
    assert!(w.get_ref(first).is_some(), "the alarm's own instance survives");
    assert!(w.get_ref(second).is_none(), "the other instance was killed");
}
