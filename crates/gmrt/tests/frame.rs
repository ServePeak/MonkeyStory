//! Tasks 5 and 6: the frame loop and alarms.

use gmdata::object::{Action, Event, Object};
use gmrt::frame::{advance_animation, frame, Input};
use gmrt::instance::Instance;
use gmrt::render::Recording;
use gmrt::world::{ObjectDef, SpriteInfo, World};

fn action(name: &str, ints: Vec<u32>) -> Action {
    Action {
        f04: 0, f08: 0, f0c: 0, bool16: false, bool20: false, bool24: false, invert: false,
        field28: 0, name: name.into(), code: String::new(), field36: 0,
        int_params: ints, field72: 0, relative: false, tail: false, str_params: vec![],
    }
}

fn def(name: &str, events: Vec<Event>) -> ObjectDef {
    let rec = Object {
        name: name.into(), f04: 0, f08: false, f09: true, f0c: 0,
        f10: false, f14: u32::MAX, f18: u32::MAX, events,
    };
    ObjectDef::from_record(name.into(), &rec, 0.0)
}

fn world_with(events: Vec<Event>) -> World {
    let mut w = World::default();
    w.objects.push(def("a", events));
    w.sprites.insert(0, SpriteInfo { width: 16.0, height: 16.0, xorigin: 8.0, yorigin: 8.0, masks: vec![], frames: 1 });
    w.current_room = Some(0);
    w
}

#[test]
fn one_frame_runs_the_phases_in_the_runner_order() {
    let mut w = world_with(vec![]);
    let id = w.create(0);
    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    assert_eq!(r.begun, 1);
    assert_eq!(r.ops, 1, "the instance was drawn once");
    assert_eq!(r.instances, vec![0], "through its own sprite (slot 0)");
    let _ = id;
    assert_eq!(r.ended, 1);
    assert_eq!(w.clock, 1);
}

#[test]
fn image_index_advances_in_the_draw_phase_only() {
    let mut w = world_with(vec![]);
    let id = w.create(0);
    w.get(id).unwrap().image_speed = 0.25;
    let mut r = Recording::default();
    assert_eq!(w.get_ref(id).unwrap().image_index, 0.0);
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    assert_eq!(w.get_ref(id).unwrap().image_index, 0.25);
    // The animation advance wraps at the frame count.
    let mut inst = Instance::new(1, 0);
    inst.image_speed = 0.6;
    advance_animation(&mut inst, 2.0);
    assert!((inst.image_index - 0.6).abs() < 1e-9);
    advance_animation(&mut inst, 2.0);
    assert!((inst.image_index - 1.2).abs() < 1e-9);
    advance_animation(&mut inst, 2.0);
    assert!((inst.image_index - 1.8).abs() < 1e-9, "still below the frame count");
    advance_animation(&mut inst, 2.0);
    assert!((inst.image_index - 0.4).abs() < 1e-9, "wrapped: 2.4 mod 2");
}

#[test]
fn a_room_goto_in_begin_step_skips_the_rest_of_the_frame() {
    let mut w = world_with(vec![Event {
        group: 3,
        kind: 1,
        actions: vec![action("room_goto", vec![3])],
    }]);
    w.create(0);
    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    assert_eq!(w.room_change, Some(3));
    assert_eq!(r.begun, 0, "the draw phase was skipped");
    assert_eq!(r.ended, 0);
    assert_eq!(w.clock, 0, "the frame did not complete");
}

#[test]
fn an_alarm_set_to_three_fires_on_the_third_frame() {
    // Alarm 0 of group 2 creates an instance when it fires.
    let mut w = world_with(vec![Event {
        group: 2,
        kind: 0,
        actions: vec![action("action_create_object", vec![0])],
    }]);
    let id = w.create(0);
    w.get(id).unwrap().set_alarm(0, 3);
    let mut r = Recording::default();
    for n in 1..=3 {
        frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
        let remaining = w.get_ref(id).unwrap().alarm(0);
        if n < 3 {
            assert!(w.count() == 1, "fired early on frame {n}");
            assert_eq!(remaining, Some(3 - n as i32), "frame {n}");
        }
    }
    assert_eq!(w.count(), 2, "fired on the third frame");
    assert_eq!(w.get_ref(id).unwrap().alarm(0), Some(-1), "cleared after firing");
}

#[test]
fn an_unarmed_or_negative_alarm_never_fires() {
    let mut w = world_with(vec![Event {
        group: 2,
        kind: 0,
        actions: vec![action("action_create_object", vec![0])],
    }]);
    let id = w.create(0);
    let mut r = Recording::default();
    for _ in 0..5 {
        frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    }
    assert_eq!(w.count(), 1, "nothing armed, nothing fired");
    w.get(id).unwrap().set_alarm(0, -1);
    for _ in 0..5 {
        frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    }
    assert_eq!(w.count(), 1);
}
