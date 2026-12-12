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
    assert!(
        w.get_ref(first).is_some(),
        "the alarm's own instance survives"
    );
    assert!(w.get_ref(second).is_none(), "the other instance was killed");
}

/// The runner's alarm phase never re-checks the room-state word between
/// dispatches, so an alarm's warp does not cancel the later slots of the
/// same frame; the frame spine stops only after the whole phase. The port
/// returned at the first warp, dropping every later alarm. Object 953's
/// Alarm 0 calls `room_goto(Florinaarr)`, and alarms 1-11 still have to run.
#[test]
fn an_alarm_that_warps_does_not_cancel_the_slots_after_it() {
    let mut w = World::default();
    let mut first_warp = action("room_goto", u32::MAX);
    first_warp.int_params[0] = 5;
    let mut second_warp = action("room_goto", u32::MAX);
    second_warp.int_params[0] = 7;
    w.objects.push(def(vec![Event {
        group: 2,
        kind: 0,
        actions: vec![first_warp],
    }]));
    w.objects.push(def(vec![Event {
        group: 2,
        kind: 0,
        actions: vec![second_warp],
    }]));
    let first = w.create(0);
    let second = w.create(1);
    w.get(first).unwrap().alarms[0] = 1;
    w.get(second).unwrap().alarms[0] = 1;

    let fired = gmrt::alarms::phase(&mut w).expect("the phase completes");
    assert_eq!(fired, vec![(first, 0), (second, 0)], "both alarms fired");
    assert_eq!(w.room_change, Some(7), "the later warp wins");
}

/// `cooltime = 15-(spdboo/2.5)-(atk/20)` is real and the game assigns it to
/// `alarm[3]`; the runner rounds it through `FUN_00403498` (x87 `ROUND`,
/// ties to even) before storing, so truncation fires a step early.
#[test]
fn an_alarm_assignment_rounds_the_steps_like_the_runner() {
    let mut w = World::default();
    let id = w.create(0);
    w.self_id = id;
    w.run_instance_code("alarm[3] = 14.6")
        .expect("the write runs");
    assert_eq!(w.get_ref(id).unwrap().alarms[3], 15, "14.6 rounds up");
    w.run_instance_code("alarm[4] = 5.5")
        .expect("the write runs");
    assert_eq!(w.get_ref(id).unwrap().alarms[4], 6, "5.5 rounds to even 6");
    w.run_instance_code("alarm[5] = 6.5")
        .expect("the write runs");
    assert_eq!(w.get_ref(id).unwrap().alarms[5], 6, "6.5 ties down to even");
}
