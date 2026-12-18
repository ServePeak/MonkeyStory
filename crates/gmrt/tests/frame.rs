//! Tasks 5 and 6: the frame loop and alarms.

mod common;

use gmdata::object::{Action, Event, Object};
use gmrt::frame::{advance_animation, frame, Input};
use gmrt::instance::Instance;
use gmrt::render::Recording;
use gmrt::view::View;
use gmrt::world::{ObjectDef, SpriteInfo, World};

fn action(name: &str, ints: Vec<u32>) -> Action {
    Action {
        f04: 0,
        f08: 0,
        f0c: 0,
        bool16: false,
        bool20: false,
        bool24: false,
        invert: false,
        field28: 0,
        name: name.into(),
        code: String::new(),
        field36: 0,
        // "applies to": -1 means the instance whose event this is. 0 would
        // retarget every instance of object 0, which is a different action.
        int_params: ints,
        field72: u32::MAX,
        relative: false,
        negate: false,
        str_params: vec![],
    }
}

fn def(name: &str, events: Vec<Event>) -> ObjectDef {
    let rec = Object {
        name: name.into(),
        f04: 0,
        f08: false,
        f09: true,
        f0c: 0,
        f10: false,
        f14: u32::MAX,
        f18: u32::MAX,
        events,
    };
    ObjectDef::from_record(name.into(), &rec, 0.0)
}

fn world_with(events: Vec<Event>) -> World {
    let mut w = World::default();
    w.objects.push(def("a", events));
    w.sprites.insert(
        0,
        SpriteInfo {
            width: 16.0,
            height: 16.0,
            xorigin: 8.0,
            yorigin: 8.0,
            masks: vec![],
            frames: 1,
        },
    );
    w.current_room = Some(0);
    w
}

/// The renderer draws the world layer and then the overlay layer. Tests that
/// care about the final visible order read both.
fn all_ops(w: &World) -> impl Iterator<Item = &gmrt::draw::Op> {
    w.draw.ops.iter().chain(w.draw.overlay.iter())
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

/// Kills: presenting the draw list through the old camera. `FUN_004bf830`
/// calls the follow routine `FUN_004beca4` after the Draw events and before
/// it presents the list; the separate `FUN_004af130` call afterwards is the
/// animation advance. The old port put the follow after presentation, so the
/// rendered world lagged the camera by one frame.
#[test]
fn the_view_follows_after_the_draw_events_but_before_the_list_is_presented() {
    let mut w = world_with(vec![]);
    w.room_width = 1300;
    w.room_height = 550;
    w.views.enabled = true;
    w.views.list = vec![View {
        visible: true,
        xview: 200,
        yview: 0,
        wview: 640,
        hview: 550,
        xport: 0,
        yport: 0,
        wport: 640,
        hport: 550,
        angle: 0.0,
        hborder: 200,
        vborder: 200,
        hspeed: -1,
        vspeed: -1,
        object: 0,
    }];
    let id = w.create(0);
    w.get(id).unwrap().x = 800.0;
    w.get(id).unwrap().y = 275.0;
    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (640, 550)).unwrap();
    assert_eq!(
        r.view.expect("a view was handed to the renderer").xview,
        360,
        "the draw list was presented through the followed camera"
    );
    assert_eq!(
        w.views.list[0].xview, 360,
        "the camera followed the player before presentation"
    );

    // A Draw event still reads the camera as it stood before this frame's
    // follow. Put the expression move on a second object so moving it cannot
    // change the followed target.
    let mut move_to = action("action_move_to", vec![]);
    move_to.str_params = vec!["view_xview[0]".into(), "0".into()];
    w.objects.push(def(
        "recorder",
        vec![Event {
            group: 8,
            kind: 0,
            actions: vec![move_to],
        }],
    ));
    let recorder = w.create(1);
    w.get(id).unwrap().x = 900.0; // next follow wants 460
    frame(&mut w, &mut r, &Input::empty(), (640, 550)).unwrap();
    assert_eq!(
        w.get_ref(recorder).unwrap().x,
        360.0,
        "the Draw event read the camera from before the follow"
    );
    assert_eq!(
        r.view.expect("a view was handed to the renderer").xview,
        460,
        "the same frame was presented through the followed camera"
    );
}

#[test]
fn image_index_advances_after_the_draw_pass() {
    let mut w = world_with(vec![]);
    let id = w.create(0);
    w.get(id).unwrap().image_speed = 0.25;
    let mut r = Recording::default();
    assert_eq!(w.get_ref(id).unwrap().image_index, 0.0);
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    assert_eq!(w.get_ref(id).unwrap().image_index, 0.25);
    // The animation advance, exactly as FUN_0053e53c does it: add the speed,
    // then compare FUN_004238e8(image_index) — floor, not round — against the
    // frame count and subtract one frame count when it is reached.
    let mut inst = Instance::new(1, 0);
    inst.image_speed = 0.6;
    advance_animation(&mut inst, 2.0);
    assert!((inst.image_index - 0.6).abs() < 1e-9);
    advance_animation(&mut inst, 2.0);
    assert!((inst.image_index - 1.2).abs() < 1e-9);
    advance_animation(&mut inst, 2.0);
    // 1.7999999999999998 floors to 1, so frame 2 is NOT reached and nothing
    // wraps. Rust's round() would answer 2 here and wrap a quarter-cycle
    // early — the exact regression this assertion kills.
    assert!(
        (inst.image_index - 1.8).abs() < 1e-9,
        "floor keeps 1.8 below the count"
    );
    advance_animation(&mut inst, 2.0);
    // 2.4 floors to 2: the runner subtracts the count in the same call,
    // leaving 0.4 (it does not take a modulus).
    assert!(
        (inst.image_index - 0.4).abs() < 1e-9,
        "wrapped at 2.4, got {}",
        inst.image_index
    );
    advance_animation(&mut inst, 2.0);
    assert!(
        (inst.image_index - 1.0).abs() < 1e-9,
        "then advances normally"
    );
    // A speed larger than the count wraps once per call and keeps firing.
    let mut fast = Instance::new(2, 0);
    fast.image_speed = 3.0;
    assert!(advance_animation(&mut fast, 2.0), "3 reaches 2");
    assert!(
        (fast.image_index - 1.0).abs() < 1e-9,
        "subtracted one count: {}",
        fast.image_index
    );
    // The index keeps climbing because one subtraction per frame cannot keep
    // up with a speed that outruns the frame count; the runner fires the event
    // every frame in this state, and so does the port.
    assert!(
        advance_animation(&mut fast, 2.0),
        "4 rounds to 4, still out of range"
    );
    assert!((fast.image_index - 2.0).abs() < 1e-9);
    assert!(
        advance_animation(&mut fast, 2.0),
        "5 rounds to 5, still out of range"
    );
    assert!((fast.image_index - 3.0).abs() < 1e-9);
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
            assert_eq!(remaining, Some(3 - n), "frame {n}");
        }
    }
    assert_eq!(w.count(), 2, "fired on the third frame");
    // The runner (FUN_0053a7dc) does NOT clear the alarm to -1 when it fires:
    // the value reads 0 on the fire frame, and the NEXT frame's decrement
    // retires it to -1.
    assert_eq!(
        w.get_ref(id).unwrap().alarm(0),
        Some(0),
        "reads 0 on the fire frame"
    );
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    assert_eq!(
        w.get_ref(id).unwrap().alarm(0),
        Some(-1),
        "retired to -1 the next frame"
    );
    assert_eq!(w.count(), 2, "and it did not fire twice");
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

/// The runner's order is Draw events (`FUN_0053ab34`), then collision
/// (`FUN_00539bb4`), then End Step (`FUN_0053a8b4(2)`), and only then the
/// presentation (`FUN_004bf830`). Kills: letting a collision kill an
/// instance before its Draw event ran, or running End Step before the draw
/// list was recorded.
#[test]
fn draw_events_run_before_collision_and_end_step() {
    // Object a: Draw event creates a probe instance; Collision event kills
    // itself. b carries the End Step probe.
    let mut w = World::default();
    w.objects.push(def(
        "a",
        vec![
            Event {
                group: 8,
                kind: 0,
                actions: vec![action("action_create_object", vec![2])],
            },
            // Collision events are keyed by the OTHER object's index: b is
            // object 1, so a's collision event is (4, 1).
            Event {
                group: 4,
                kind: 1,
                actions: vec![action("action_kill_object", vec![0])],
            },
        ],
    ));
    w.objects.push(def(
        "b",
        vec![Event {
            group: 3,
            kind: 2,
            actions: vec![action("action_create_object", vec![2])],
        }],
    ));
    w.objects.push(def("probe", vec![]));
    w.sprites.insert(
        0,
        SpriteInfo {
            width: 16.0,
            height: 16.0,
            xorigin: 8.0,
            yorigin: 8.0,
            masks: vec![],
            frames: 1,
        },
    );
    w.current_room = Some(0);
    let a = w.create(0);
    let b = w.create(1);
    w.get(a).unwrap().x = 50.0;
    w.get(a).unwrap().y = 50.0;
    w.get(b).unwrap().x = 50.0;
    w.get(b).unwrap().y = 50.0;
    w.invalidate_boxes();
    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    // a's Draw event ran first and created a probe; collision then killed a;
    // End Step ran last and created b's probe. All three events are visible
    // in the same frame's state.
    assert!(
        !w.get_ref(a).map(|i| i.alive).unwrap_or(false),
        "the collision killed a"
    );
    assert_eq!(
        w.count(),
        3,
        "Draw probe + b + End Step probe: {}",
        w.count()
    );
    assert!(r.ops >= 1, "b was drawn");
}

/// Outside Room `(7,0)` is dispatched by the boundary pass and is how every
/// projectile and monster in the game disposes of itself.
#[test]
fn an_instance_outside_the_room_runs_its_outside_room_event() {
    let mut w = World::default();
    w.objects.push(def(
        "a",
        vec![Event {
            group: 7,
            kind: 0,
            actions: vec![action("action_kill_object", vec![0])],
        }],
    ));
    w.sprites.insert(
        0,
        SpriteInfo {
            width: 16.0,
            height: 16.0,
            xorigin: 8.0,
            yorigin: 8.0,
            masks: vec![],
            frames: 1,
        },
    );
    w.current_room = Some(0);
    w.room_width = 320;
    w.room_height = 240;
    // Place the inside instance at a sane position first: a fresh Instance is
    // at (0,0), which the boundary test treats as inside (0 is not < 0), but
    // the room is 320 wide so it stays put.
    let inside = w.create(0);
    let outside = w.create(0);
    w.get(inside).unwrap().x = 100.0;
    w.get(inside).unwrap().y = 100.0;
    w.get(outside).unwrap().x = 500.0;
    w.get(outside).unwrap().y = 50.0;
    w.invalidate_boxes();
    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    assert!(
        !w.get_ref(outside).map(|i| i.alive).unwrap_or(false),
        "the out-of-room instance killed itself"
    );
    assert!(
        w.get_ref(inside).map(|i| i.alive).unwrap_or(false),
        "the in-room instance is untouched: {:?}",
        w.live().map(|i| i.id).collect::<Vec<_>>()
    );
}

/// Kills: resetting the draw alpha at a frame boundary. The runner's
/// `draw_set_alpha` writes the global double at `DAT_0058d348`/`DAT_0058d34c`
/// (initial 1.0, clamped 0..1) and nothing resets it — not the frame spine,
/// not the Draw dispatch. Colour/font/alignment are the same kind of global,
/// so all four persist.
#[test]
fn the_draw_alpha_persists_across_frames_like_the_runners_global() {
    let mut w = world_with(vec![]);
    w.create(0);
    w.draw.state.colour = 0x0012_3456;
    w.draw.state.alpha = 0.25;
    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    assert_eq!(w.draw.state.colour, 0x0012_3456, "colour persisted");
    assert_eq!(
        w.draw.state.alpha, 0.25,
        "the runner's alpha global survives the frame boundary"
    );
    assert_eq!(r.ops, 1, "the op list reset");
    assert_eq!(
        r.alphas,
        vec![1.0],
        "the implicit instance draw uses image_alpha, not draw_set_alpha"
    );
}

/// Draw order is depth descending; at EQUAL depth an instance draws before a
/// tile (the runner's merge in `FUN_004befb4` picks the instance branch when
/// the depths are equal), and instances keep creation order among themselves.
#[test]
fn at_equal_depth_instances_draw_before_tiles_and_keep_creation_order() {
    use gmrt::draw::Op;
    let mut w = World::default();
    w.objects.push(def("a", vec![]));
    w.objects.push(def("b", vec![]));
    w.sprites.insert(
        0,
        SpriteInfo {
            width: 16.0,
            height: 16.0,
            xorigin: 8.0,
            yorigin: 8.0,
            masks: vec![],
            frames: 1,
        },
    );
    w.sprites.insert(
        1,
        SpriteInfo {
            width: 16.0,
            height: 16.0,
            xorigin: 8.0,
            yorigin: 8.0,
            masks: vec![],
            frames: 1,
        },
    );
    w.current_room = Some(0);
    let first = w.create(0);
    let second = w.create(1);
    w.get(first).unwrap().depth = 5.0;
    w.get(second).unwrap().depth = 5.0;
    // A tile at the same depth: it must come after both instances.
    w.tiles.push((0, 0, 0, 0, 0, 16, 16, 5.0));
    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    // The frame leaves the ops in the world's DrawList; read them back.
    let kinds: Vec<&str> = w
        .draw
        .ops
        .iter()
        .map(|o| match o {
            Op::Sprite { .. } => "sprite",
            Op::Tile { .. } => "tile",
            _ => "other",
        })
        .collect();
    assert_eq!(
        kinds,
        vec!["sprite", "sprite", "tile"],
        "instances first, in creation order, then the tile"
    );
    // Depth ordering still wins over the tie rule: raising the first
    // instance's depth keeps it first, and the tile stays last.
    w.get(first).unwrap().depth = 9.0;
    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    let kinds: Vec<&str> = w
        .draw
        .ops
        .iter()
        .map(|o| match o {
            Op::Sprite { .. } => "sprite",
            Op::Tile { .. } => "tile",
            _ => "other",
        })
        .collect();
    assert_eq!(
        kinds,
        vec!["sprite", "sprite", "tile"],
        "depth 9 first, then depth 5 pair"
    );
}

/// The mouse enter/leave sub-events: (6,10)/(6,11) go only to the instances
/// under the cursor, and they run AFTER the button events (the runner's
/// FUN_0053a280 sits at the end of FUN_0053a43c). Dead instances get nothing.
#[test]
fn mouse_enter_and_leave_are_per_instance_and_run_after_buttons() {
    let mut w = World::default();
    w.objects.push(def(
        "btn",
        vec![
            Event {
                group: 6,
                kind: 10,
                actions: vec![action("action_create_object", vec![1])],
            },
            Event {
                group: 6,
                kind: 11,
                actions: vec![action("action_create_object", vec![1])],
            },
        ],
    ));
    // The spawned marker lives far from the cursor, so it never takes an enter
    // of its own and the counts stay meaningful.
    w.objects.push(def("marker", vec![]));
    w.sprites.insert(
        0,
        SpriteInfo {
            width: 32.0,
            height: 32.0,
            xorigin: 16.0,
            yorigin: 16.0,
            masks: vec![],
            frames: 1,
        },
    );
    w.sprites.insert(
        1,
        SpriteInfo {
            width: 8.0,
            height: 8.0,
            xorigin: 4.0,
            yorigin: 4.0,
            masks: vec![],
            frames: 1,
        },
    );
    w.current_room = Some(0);
    w.room_width = 320;
    w.room_height = 240;
    let btn = w.create(0);
    w.get(btn).unwrap().x = 100.0;
    w.get(btn).unwrap().y = 100.0;
    w.invalidate_boxes();
    // Frame 1: the cursor is outside -> no enter.
    let mut r = Recording::default();
    let away = Input {
        mouse_x: 5.0,
        mouse_y: 5.0,
        ..Input::empty()
    };
    frame(&mut w, &mut r, &away, (320, 240)).unwrap();
    assert_eq!(w.count(), 1, "no enter while the cursor is away");
    // Frame 2: the cursor arrives -> enter creates one instance.
    let over = Input {
        mouse_x: 100.0,
        mouse_y: 100.0,
        ..Input::empty()
    };
    frame(&mut w, &mut r, &over, (320, 240)).unwrap();
    assert_eq!(
        w.live().filter(|i| i.object == 1).count(),
        1,
        "enter fired once"
    );
    // Frame 3: still over -> no second enter.
    frame(&mut w, &mut r, &over, (320, 240)).unwrap();
    assert_eq!(
        w.live().filter(|i| i.object == 1).count(),
        1,
        "enter fires on the transition only"
    );
    // Frame 4: the cursor leaves -> leave creates one more.
    frame(&mut w, &mut r, &away, (320, 240)).unwrap();
    assert_eq!(
        w.live().filter(|i| i.object == 1).count(),
        2,
        "leave fired once"
    );
}

/// The generic global press/release sub-events (6,12)/(6,13) go to every
/// instance, regardless of where the cursor is. They are not the mouse-entry
/// events: 10/11 are local enter/leave and 60/61 are the wheel.
#[test]
fn global_press_and_release_reach_every_instance() {
    let mut w = World::default();
    w.objects.push(def(
        "panel",
        vec![
            Event {
                group: 6,
                kind: 12,
                actions: vec![action("action_create_object", vec![1])],
            },
            Event {
                group: 6,
                kind: 13,
                actions: vec![action("action_create_object", vec![1])],
            },
        ],
    ));
    w.objects.push(def("marker", vec![]));
    w.sprites.insert(
        0,
        SpriteInfo {
            width: 8.0,
            height: 8.0,
            xorigin: 4.0,
            yorigin: 4.0,
            masks: vec![],
            frames: 1,
        },
    );
    w.sprites.insert(
        1,
        SpriteInfo {
            width: 8.0,
            height: 8.0,
            xorigin: 4.0,
            yorigin: 4.0,
            masks: vec![],
            frames: 1,
        },
    );
    w.current_room = Some(0);
    w.room_width = 320;
    w.room_height = 240;
    // Three panels, none under the cursor: the event is global, not spatial.
    for (x, y) in [(300.0, 200.0), (300.0, 220.0), (280.0, 200.0)] {
        let id = w.create(0);
        w.get(id).unwrap().x = x;
        w.get(id).unwrap().y = y;
    }
    w.invalidate_boxes();
    let mut r = Recording::default();
    let away = Input {
        mouse_x: 10.0,
        mouse_y: 10.0,
        ..Input::empty()
    };
    frame(&mut w, &mut r, &away, (320, 240)).unwrap();
    let markers = |w: &World| w.live().filter(|i| i.object == 1).count();
    assert_eq!(markers(&w), 0, "no press yet");
    let pressed = Input {
        mouse_x: 10.0,
        mouse_y: 10.0,
        mouse: vec![0],
        ..Input::empty()
    };
    frame(&mut w, &mut r, &pressed, (320, 240)).unwrap();
    assert_eq!(markers(&w), 3, "global press reached all three panels");
    frame(&mut w, &mut r, &away, (320, 240)).unwrap();
    assert_eq!(markers(&w), 6, "global release reached all three panels");
}

/// (6,60)/(6,61) are Mouse Wheel Up/Down, not enter/leave. The game's job-skill
/// tables listen on exactly these events.
#[test]
fn mouse_wheel_events_reach_every_instance() {
    let mut w = World::default();
    w.objects.push(def(
        "panel",
        vec![
            Event {
                group: 6,
                kind: 60,
                actions: vec![action("action_create_object", vec![1])],
            },
            Event {
                group: 6,
                kind: 61,
                actions: vec![action("action_create_object", vec![1])],
            },
        ],
    ));
    w.objects.push(def("marker", vec![]));
    w.sprites.insert(
        0,
        SpriteInfo {
            width: 8.0,
            height: 8.0,
            xorigin: 4.0,
            yorigin: 4.0,
            masks: vec![],
            frames: 1,
        },
    );
    w.sprites.insert(
        1,
        SpriteInfo {
            width: 8.0,
            height: 8.0,
            xorigin: 4.0,
            yorigin: 4.0,
            masks: vec![],
            frames: 1,
        },
    );
    w.current_room = Some(0);
    w.room_width = 320;
    w.room_height = 240;
    let id = w.create(0);
    w.get(id).unwrap().x = 300.0;
    w.get(id).unwrap().y = 200.0;
    w.invalidate_boxes();
    let mut r = Recording::default();
    let away = Input {
        mouse_x: 10.0,
        mouse_y: 10.0,
        ..Input::empty()
    };
    frame(&mut w, &mut r, &away, (320, 240)).unwrap();
    let markers = |w: &World| w.live().filter(|i| i.object == 1).count();
    assert_eq!(markers(&w), 0, "no wheel edge yet");
    let up = Input {
        wheel_up: true,
        mouse_x: 10.0,
        mouse_y: 10.0,
        ..Input::empty()
    };
    frame(&mut w, &mut r, &up, (320, 240)).unwrap();
    assert_eq!(markers(&w), 1, "wheel up fired (6,60)");
    frame(&mut w, &mut r, &away, (320, 240)).unwrap();
    let down = Input {
        wheel_down: true,
        mouse_x: 10.0,
        mouse_y: 10.0,
        ..Input::empty()
    };
    frame(&mut w, &mut r, &down, (320, 240)).unwrap();
    assert_eq!(markers(&w), 2, "wheel down fired (6,61)");
}

/// Step events dispatch object-grouped: every instance of the lowest object id
/// runs the event before any instance of a higher one, and within an object
/// creation (slot) order holds. The runner's builder (FUN_00539974) walks the
/// object table ascending and appends each object's live slots.
#[test]
fn step_events_dispatch_object_grouped_then_in_slot_order() {
    // Two objects, each with a Begin Step event that creates a marker of a
    // distinct object: the marker creation ORDER reveals the dispatch order.
    let mut w = World::default();
    // Object 0 dispatches before object 1 (ascending object index).
    w.objects.push(def(
        "first",
        vec![Event {
            group: 3,
            kind: 1,
            actions: vec![action("action_create_object", vec![2])],
        }],
    ));
    w.objects.push(def(
        "second",
        vec![Event {
            group: 3,
            kind: 1,
            actions: vec![action("action_create_object", vec![3])],
        }],
    ));
    w.objects.push(def("marker_first", vec![]));
    w.objects.push(def("marker_second", vec![]));
    w.sprites.insert(
        0,
        SpriteInfo {
            width: 8.0,
            height: 8.0,
            xorigin: 4.0,
            yorigin: 4.0,
            masks: vec![],
            frames: 1,
        },
    );
    w.current_room = Some(0);
    // Create in the WRONG order: an object-0 instance first, then two of
    // object 1 — the dispatch must still be object-grouped.
    w.create(0);
    w.create(1);
    w.create(1);
    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    // The creation order of the markers is the dispatch order.
    let spawned: Vec<usize> = w
        .live()
        .filter(|i| i.object >= 2)
        .map(|i| i.object)
        .collect();
    assert_eq!(
        spawned,
        vec![2, 3, 3],
        "object 0 dispatches first, then both object-1 instances in slot order: {spawned:?}"
    );
}

/// Room end (`FUN_0053e270`) dispatches Room End (7,5) to every live instance,
/// Game End (7,3) when quitting — and NO Destroy events at all. Persistent
/// instances are carried out by direct state copy, not by surviving a Destroy.
#[test]
fn room_end_fires_room_end_but_never_destroy() {
    use gmvm::value::Value;
    let mut w = World::default();
    w.objects.push(def(
        "a",
        vec![
            Event {
                group: 1,
                kind: 0,
                actions: vec![action("action_create_object", vec![1])],
            },
            Event {
                group: 7,
                kind: 5,
                actions: vec![action("action_create_object", vec![2])],
            },
            Event {
                group: 7,
                kind: 3,
                actions: vec![action("action_create_object", vec![3])],
            },
        ],
    ));
    for n in ["destroy_marker", "room_end_marker", "game_end_marker"] {
        w.objects.push(def(n, vec![]));
    }
    w.sprites.insert(
        0,
        SpriteInfo {
            width: 8.0,
            height: 8.0,
            xorigin: 4.0,
            yorigin: 4.0,
            masks: vec![],
            frames: 1,
        },
    );
    w.current_room = Some(0);
    w.create(0);
    mkboot::end_room(&mut w, false).expect("room end");
    let objects: Vec<usize> = w.live().map(|i| i.object).collect();
    assert!(!objects.contains(&1), "no Destroy event fired: {objects:?}");
    assert!(objects.contains(&2), "Room End fired: {objects:?}");
    assert!(
        !objects.contains(&3),
        "Game End does not fire when not quitting"
    );
    // And with quitting set, Game End fires too.
    mkboot::end_room(&mut w, true).expect("game end");
    let objects: Vec<usize> = w.live().map(|i| i.object).collect();
    assert!(
        objects.contains(&3),
        "Game End fires when quitting: {objects:?}"
    );
    let _ = Value::Real(0.0);
}

/// The first instance id is 100001: the runner's counter starts at 100000 and
/// pre-increments (`FUN_004aed84`). Object indices below 100000 and instance
/// ids at or above it share one namespace in GML.
#[test]
fn the_first_instance_id_is_100001() {
    let mut w = World::default();
    w.objects.push(def("a", vec![]));
    w.sprites.insert(
        0,
        SpriteInfo {
            width: 8.0,
            height: 8.0,
            xorigin: 4.0,
            yorigin: 4.0,
            masks: vec![],
            frames: 1,
        },
    );
    w.current_room = Some(0);
    assert_eq!(w.create(0), 100_001);
    assert_eq!(w.create(0), 100_002);
}

/// At room load the runner seeds xprevious/yprevious with the spawn position
/// (`FUN_004ab45c`), so a Create-time collision or place_meeting reads the
/// spawn point rather than (0,0). This drives the real loader: every instance
/// of a real room must come back with the pair equal to its position.
#[test]
fn room_instances_start_with_xprevious_at_their_spawn_positions() {
    let path =
        gmdata::fixtures::executable().expect("MONKEYSTORY_EXE must be set (G1: no vacuous skips)");
    let game = common::game();
    let cage = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Cage")
        .expect("the cage");
    let mut w = mkboot::world(&game, cage).expect("a world");
    let _ = &mut w;
    let mut checked = 0;
    for inst in w.live() {
        assert_eq!(inst.xprevious, inst.x, "instance {} xprevious", inst.id);
        assert_eq!(inst.yprevious, inst.y, "instance {} yprevious", inst.id);
        assert_eq!(inst.xstart, inst.x, "instance {} xstart", inst.id);
        assert_eq!(inst.ystart, inst.y, "instance {} ystart", inst.id);
        checked += 1;
    }
    assert!(checked > 10, "the cage has instances to check: {checked}");
}

/// The status bar is a screen overlay: its Draw event reads the camera as it
/// stood at the start of the frame, and it must be presented with no camera at
/// all. Presenting it through the camera that just followed the player — or
/// patching it with a one-frame coordinate shift — makes it slide with the map.
/// World-space draws from the same HUD object stay in the camera layer.
///
/// Kills: drawing view-anchored HUD ops through the camera transform.
#[test]
fn the_status_bar_stays_on_the_screen_bottom_after_the_camera_follows() {
    let mut w = world_with(vec![]);
    w.room_width = 1300;
    w.room_height = 550;
    w.views.enabled = true;
    w.views.list = vec![View {
        visible: true,
        xview: 200,
        yview: 0,
        wview: 640,
        hview: 550,
        xport: 0,
        yport: 0,
        wport: 640,
        hport: 550,
        angle: 0.0,
        hborder: 200,
        vborder: 200,
        hspeed: -1,
        vspeed: -1,
        object: 0,
    }];
    let player = w.create(0);
    w.get(player).unwrap().x = 1000.0;
    w.get(player).unwrap().y = 275.0;

    let mut draw_bar = action("", vec![]);
    draw_bar.f0c = 7;
    draw_bar.str_params = vec![
        "draw_rectangle(view_xview[0]+10,view_yview[0]+500,view_xview[0]+100,view_yview[0]+540,0)\r\ndraw_rectangle(300,40,340,60,0)".into(),
    ];
    w.objects.push(def(
        "SCOREKEEP",
        vec![Event {
            group: 8,
            kind: 0,
            actions: vec![draw_bar],
        }],
    ));
    w.create(1);

    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (640, 550)).unwrap();
    let view = r.view.expect("a view").xview;
    assert_eq!(
        view, 560,
        "the camera followed the player (right border 200)"
    );

    let rects: Vec<&gmrt::draw::Op> = all_ops(&w)
        .filter(|op| matches!(op, gmrt::draw::Op::Rectangle { .. }))
        .collect();
    let status = rects
        .iter()
        .find(|op| matches!(op, gmrt::draw::Op::Rectangle { x1, .. } if (*x1 - 10.0).abs() < 0.01))
        .expect("the status-bar rectangle is in the screen overlay");
    match status {
        gmrt::draw::Op::Rectangle { x1, y1, .. } => {
            assert_eq!(
                (*x1, *y1),
                (10.0, 500.0),
                "the bar stays at screen (10,500)"
            );
        }
        _ => unreachable!(),
    }
    assert!(
        rects.iter().any(
            |op| matches!(op, gmrt::draw::Op::Rectangle { x1, .. } if (*x1 - 300.0).abs() < 0.01)
        ),
        "the HUD object's world-space rectangle stays in the world layer"
    );
}

/// GameMaker has no ceiling clamp for the Monkey. Crossing the top edge runs
/// the Outside Room (7,0) handler, which in the real game is `x=xdrop; y=ydrop`
/// (saved by (7,4)). The origin leaves the room, the runner dispatches (7,0),
/// and the player is teleported to the reset coordinates. The only vspeed cap
/// in the game is the terminal-velocity limit, not a ceiling stop.
#[test]
fn the_player_is_reset_to_drop_coords_when_crossing_the_top_edge() {
    let mut w = world_with(vec![]);
    w.room_width = 320;
    w.room_height = 240;
    let mut reset = action("", vec![]);
    reset.f0c = 7;
    reset.str_params = vec!["x=100\r\ny=200".into()];
    w.objects.push(def(
        "Monkey",
        vec![Event {
            group: 7,
            kind: 0,
            actions: vec![reset],
        }],
    ));
    let player = w.create(1);
    w.get(player).unwrap().x = 250.0;
    w.get(player).unwrap().y = -1.0;
    w.get(player).unwrap().vspeed = -10.0;

    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    let inst = w.get(player).unwrap();
    assert_eq!(
        inst.x, 100.0,
        "Outside Room (7,0) set x to the reset coordinate"
    );
    assert_eq!(
        inst.y, 200.0,
        "Outside Room (7,0) set y to the reset coordinate"
    );
}

/// Kills: leaving the bottom HUD strip at its data depth under the menus.
/// `draw.bars` and SCOREKEEP draw the status bar with view coordinates; at
/// depth -21 a menu at -40 was drawn after them and covered the bar. Only the
/// bottom strip is lifted; the key configuration is the one modal layer above
/// it, so it is drawn after the status bar.
#[test]
fn the_status_bar_is_above_menus_and_the_key_config_is_above_the_status_bar() {
    let mut w = world_with(vec![]);
    let rect = |x: &str| {
        let mut a = action("", vec![]);
        a.f0c = 7;
        a.str_params = vec![format!("draw_rectangle({x},500,{x},510,0)")];
        a
    };
    w.objects.push(def(
        "Menuchoices",
        vec![Event {
            group: 8,
            kind: 0,
            actions: vec![rect("10")],
        }],
    ));
    w.objects.push(def(
        "draw.bars",
        vec![Event {
            group: 8,
            kind: 0,
            actions: vec![rect("20")],
        }],
    ));
    w.objects.push(def(
        "Keyconfiggg",
        vec![Event {
            group: 8,
            kind: 0,
            actions: vec![rect("30")],
        }],
    ));
    let menu = w.create(1);
    let hud = w.create(2);
    let keys = w.create(3);
    w.get(menu).unwrap().depth = -41.0;
    w.get(hud).unwrap().depth = -21.0;
    w.get(keys).unwrap().depth = -42.0;

    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    let xs: Vec<f64> = all_ops(&w)
        .filter_map(|op| match op {
            gmrt::draw::Op::Rectangle { x1, .. } => Some(*x1),
            _ => None,
        })
        .collect();
    assert_eq!(
        xs,
        vec![10.0, 20.0, 30.0],
        "menu, then HUD, then key config"
    );
}

/// The overhead player name is drawn by SCOREKEEP at its data depth -10. It
/// must follow the world: a menu at -41 covers it, exactly as it covers the
/// Monkey. Kills the old blanket "-60 for SCOREKEEP" pin, which lifted the
/// forehead name above every menu while trying to lift the bottom strip.
#[test]
fn the_players_overhead_name_stays_in_the_world_layer() {
    let mut w = world_with(vec![]);
    let mut name = action("", vec![]);
    name.f0c = 7;
    name.str_params =
        vec!["draw_rectangle(20,0,30,10,0)\r\ndraw_rectangle(20,500,30,510,0)".into()];
    w.objects.push(def(
        "SCOREKEEP",
        vec![Event {
            group: 8,
            kind: 0,
            actions: vec![name],
        }],
    ));
    let mut menu = action("", vec![]);
    menu.f0c = 7;
    menu.str_params = vec!["draw_rectangle(10,0,15,10,0)".into()];
    w.objects.push(def(
        "Menuchoices",
        vec![Event {
            group: 8,
            kind: 0,
            actions: vec![menu],
        }],
    ));
    let keeper = w.create(1);
    let choices = w.create(2);
    w.get(keeper).unwrap().depth = -10.0;
    w.get(choices).unwrap().depth = -41.0;

    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    let rects: Vec<(f64, f64)> = all_ops(&w)
        .filter_map(|op| match op {
            gmrt::draw::Op::Rectangle { x1, y1, .. } => Some((*x1, *y1)),
            _ => None,
        })
        .collect();
    assert_eq!(
        rects,
        vec![(20.0, 0.0), (10.0, 0.0), (20.0, 500.0)],
        "overhead name under the menu, bottom strip above it"
    );
}

/// The mini monkey at the top right is a normal instance at depth -49; its
/// panel is draw.bars' -21 rectangle. The monkey must be drawn after (above)
/// the panel. Kills the old blanket draw.bars pin at -60, which put the panel
/// over the monkey and made only the monkey look translucent.
#[test]
fn the_mini_monkey_is_drawn_above_its_panel() {
    let mut w = world_with(vec![]);
    let mut panel = action("", vec![]);
    panel.f0c = 7;
    panel.str_params = vec!["draw_rectangle(600,0,640,40,0)".into()];
    w.objects.push(def(
        "draw.bars",
        vec![Event {
            group: 8,
            kind: 0,
            actions: vec![panel],
        }],
    ));
    let mut pet = action("", vec![]);
    pet.f0c = 7;
    pet.str_params = vec!["draw_sprite(0,0,600,0)".into()];
    w.objects.push(def(
        "Getmonkyout",
        vec![Event {
            group: 8,
            kind: 0,
            actions: vec![pet],
        }],
    ));
    let bars = w.create(1);
    let monkey = w.create(2);
    w.get(bars).unwrap().depth = -21.0;
    w.get(monkey).unwrap().depth = -49.0;

    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (640, 550)).unwrap();
    let panel_at = all_ops(&w)
        .position(|op| matches!(op, gmrt::draw::Op::Rectangle { x1, .. } if *x1 == 600.0))
        .expect("the pet panel");
    let monkey_at = all_ops(&w)
        .position(|op| matches!(op, gmrt::draw::Op::Sprite { x, .. } if *x == 600.0))
        .expect("the mini monkey");
    assert!(monkey_at > panel_at, "the mini monkey is above its panel");
}

/// The overhead name is drawn at the player's depth, not at SCOREKEEP's data
/// depth -10. Kills leaving it at -10: a foreground object at -5 covers the
/// Monkey but not the name, so the name still floats above the scene.
#[test]
fn the_overhead_name_is_covered_by_what_covers_the_player() {
    let mut w = world_with(vec![]);
    let mut name = action("", vec![]);
    name.f0c = 7;
    name.str_params = vec!["draw_rectangle(20,0,30,10,0)".into()];
    w.objects.push(def(
        "SCOREKEEP",
        vec![Event {
            group: 8,
            kind: 0,
            actions: vec![name],
        }],
    ));
    let mut foreground = action("", vec![]);
    foreground.f0c = 7;
    foreground.str_params = vec!["draw_rectangle(10,0,15,10,0)".into()];
    w.objects.push(def(
        "Foreground",
        vec![Event {
            group: 8,
            kind: 0,
            actions: vec![foreground],
        }],
    ));
    let player = w.create(0);
    let keeper = w.create(1);
    let front = w.create(2);
    w.get(player).unwrap().depth = -2.0;
    w.get(keeper).unwrap().depth = -10.0;
    w.get(front).unwrap().depth = -5.0;

    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    let rects: Vec<f64> = w
        .draw
        .ops
        .iter()
        .filter_map(|op| match op {
            gmrt::draw::Op::Rectangle { x1, .. } => Some(*x1),
            _ => None,
        })
        .collect();
    assert_eq!(rects, vec![20.0, 10.0], "name first, foreground covers it");
}

/// The MENU button sits inside the status bar's screen rectangle. The bar is
/// opaque and lifted above the menu band; the button must be lifted after it.
/// Kills the old order that put the opaque bar over the button, leaving only
/// its click target alive at the bottom right.
#[test]
fn the_menu_button_is_drawn_above_the_opaque_status_bar() {
    let mut w = world_with(vec![]);
    let mut bar = action("", vec![]);
    bar.f0c = 7;
    bar.str_params = vec!["draw_rectangle(600,512,640,550,0)".into()];
    w.objects.push(def(
        "draw.bars",
        vec![Event {
            group: 8,
            kind: 0,
            actions: vec![bar],
        }],
    ));
    let mut button = action("", vec![]);
    button.f0c = 7;
    button.str_params = vec!["draw_rectangle(610,520,630,540,0)".into()];
    w.objects.push(def(
        "Menubutton",
        vec![Event {
            group: 8,
            kind: 0,
            actions: vec![button],
        }],
    ));
    let bars = w.create(1);
    let menu = w.create(2);
    w.get(bars).unwrap().depth = -21.0;
    w.get(menu).unwrap().depth = -5.0;

    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (640, 550)).unwrap();
    let bar_at = all_ops(&w)
        .position(|op| matches!(op, gmrt::draw::Op::Rectangle { x1, .. } if *x1 == 600.0))
        .expect("the status bar");
    let menu_at = all_ops(&w)
        .position(|op| matches!(op, gmrt::draw::Op::Rectangle { x1, .. } if *x1 == 610.0))
        .expect("the menu button");
    assert!(
        menu_at > bar_at,
        "the menu button is above the opaque status bar"
    );
}

/// The game's own cursor must be the last thing drawn, even above the menu
/// layer, the lifted status bar and the modal key configuration.
#[test]
fn the_cursor_is_drawn_above_every_other_layer() {
    let mut w = world_with(vec![]);
    for (i, name) in ["far", "near", "cursorobject"].iter().enumerate() {
        let mut a = action("", vec![]);
        a.f0c = 7;
        // Give each object a distinct rectangle so the op order is visible.
        a.str_params = vec![format!(
            "draw_rectangle({},0,{},10,0)",
            i * 20 + 1,
            i * 20 + 10
        )];
        w.objects.push(def(
            name,
            vec![Event {
                group: 8,
                kind: 0,
                actions: vec![a],
            }],
        ));
    }
    let far = w.create(1);
    let near = w.create(2);
    let cursor = w.create(3);
    w.get(far).unwrap().depth = -80.0;
    w.get(near).unwrap().depth = -30.0;
    w.get(cursor).unwrap().depth = -90.0;

    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (640, 550)).unwrap();
    let at = |x1: f64| {
        w.draw
            .overlay
            .iter()
            .position(|op| matches!(op, gmrt::draw::Op::Rectangle { x1: got, .. } if *got == x1))
            .unwrap_or_else(|| panic!("rectangle at {x1}"))
    };
    let cursor_at = at(41.0);
    assert!(cursor_at > at(1.0), "cursor above the far object");
    assert!(cursor_at > at(21.0), "cursor above the near object");
    assert_eq!(cursor_at, w.draw.overlay.len() - 1, "cursor is the last op");
}

fn code(source: &str) -> Action {
    let mut a = action("", vec![]);
    a.f0c = 7;
    a.str_params = vec![source.into()];
    a
}

fn sprite_info(width: f64, height: f64) -> SpriteInfo {
    SpriteInfo {
        width,
        height,
        xorigin: 0.0,
        yorigin: 0.0,
        masks: vec![],
        frames: 1,
    }
}

/// Kills: resetting the draw alpha at the start of each Draw event. The
/// status keeper ends its Draw at 0.7; the NPC shop is drawn after it at
/// depth -11 and inherits that value, which is why its panel is translucent
/// in the shipped frames. `DAT_0058d348` has exactly one writer, the
/// `draw_set_alpha` handler (`FUN_00553544` → `FUN_0049c9ec`).
#[test]
fn a_draw_event_inherits_the_alpha_the_previous_event_left() {
    let mut w = World::default();
    w.objects.push(def(
        "setter",
        vec![Event {
            group: 8,
            kind: 0,
            actions: vec![code("draw_set_alpha(0.25)")],
        }],
    ));
    w.objects.push(def(
        "drawer",
        vec![Event {
            group: 8,
            kind: 0,
            // A rectangle: GML's draw_sprite is opaque white (FUN_004a3a38
            // passes 0xffffffff to FUN_004a360c), so it cannot carry the
            // inherited alpha; a primitive drawn with the state does.
            actions: vec![code("draw_rectangle(0,0,10,10,false)")],
        }],
    ));
    w.sprites.insert(0, sprite_info(16.0, 16.0));
    w.sprites.insert(1, sprite_info(16.0, 16.0));
    w.current_room = Some(0);
    let _setter = w.create(0);
    let drawer = w.create(1);
    w.get(drawer).unwrap().sprite_index = 1;

    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    let alphas: Vec<f64> = w
        .draw
        .ops
        .iter()
        .filter_map(|op| match op {
            gmrt::draw::Op::Rectangle { alpha, .. } => Some(*alpha),
            _ => None,
        })
        .collect();
    assert_eq!(
        alphas,
        vec![0.25],
        "the second Draw event inherited the setter's alpha"
    );
}

/// Kills: drawing the overlay through the world camera (or compensating with a
/// one-frame coordinate shift). The Draw events read the old camera and the
/// camera then follows, but the overlay must be presented with no view at all,
/// so it is never transformed. The world object stays in the camera layer.
#[test]
fn screen_overlays_are_their_own_uncameraed_layer() {
    let mut w = World::default();
    for name in ["player", "ui", "world"] {
        w.objects.push(def(name, vec![]));
    }
    w.objects[1].depth = -10.0;
    // The UI draw really is view-relative, exactly like the game's windows and
    // HUD. The overlay conversion must subtract the OLD view, not the new one.
    let mut ui_draw = action("", vec![]);
    ui_draw.f0c = 7;
    ui_draw.str_params = vec!["draw_sprite(1,0,view_xview[0]+100,view_yview[0]+100)".into()];
    w.objects[1].events.push(Event {
        group: 8,
        kind: 0,
        actions: vec![ui_draw],
    });
    w.sprites.insert(0, sprite_info(16.0, 16.0));
    w.sprites.insert(1, sprite_info(16.0, 16.0));
    w.sprites.insert(2, sprite_info(16.0, 16.0));
    w.room_width = 1300;
    w.room_height = 550;
    w.views.enabled = true;
    w.views.list = vec![View {
        visible: true,
        xview: 200,
        yview: 0,
        wview: 640,
        hview: 550,
        xport: 0,
        yport: 0,
        wport: 640,
        hport: 550,
        angle: 0.0,
        hborder: 200,
        vborder: 200,
        hspeed: -1,
        vspeed: -1,
        object: 0,
    }];
    w.current_room = Some(0);
    let player = w.create(0);
    w.get(player).unwrap().x = 1000.0;
    w.get(player).unwrap().y = 275.0;
    w.get(player).unwrap().sprite_index = 0;
    let ui = w.create(1);
    w.get(ui).unwrap().x = 100.0;
    w.get(ui).unwrap().y = 100.0;
    w.get(ui).unwrap().sprite_index = 1;
    let world = w.create(2);
    w.get(world).unwrap().x = 50.0;
    w.get(world).unwrap().y = 100.0;
    w.get(world).unwrap().sprite_index = 2;

    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (640, 550)).unwrap();
    let followed = w.views.list[0].xview as f64;
    assert!(followed > 200.0, "the camera followed the player");
    assert!(
        r.views.len() >= 2 && r.views[1].is_none(),
        "the overlay was presented without a camera: {:?}",
        r.views.len()
    );
    let x_of = |ops: &[gmrt::draw::Op], sprite: i32| {
        ops.iter().find_map(|op| match op {
            gmrt::draw::Op::Sprite { sprite: s, x, .. } if *s == sprite => Some(*x),
            _ => None,
        })
    };
    assert_eq!(
        x_of(&w.draw.overlay, 1),
        Some(100.0),
        "the old-view UI coordinate became a physical screen coordinate"
    );
    assert_eq!(
        x_of(&w.draw.ops, 2),
        Some(50.0),
        "the world op stayed in room coordinates"
    );
}

/// Background layers are drawn by the frame after the camera follows, not by
/// the caller before the frame. Drawing them first used the view from the
/// previous frame; the instances then used the new one, so the scenery and the
/// platforms slid at different times (the reported background jump).
#[test]
fn the_backgrounds_use_the_same_followed_camera_as_the_instances() {
    let mut w = world_with(vec![]);
    w.room_width = 1300;
    w.room_height = 550;
    w.views.enabled = true;
    w.views.list = vec![View {
        visible: true,
        xview: 200,
        yview: 0,
        wview: 640,
        hview: 550,
        xport: 0,
        yport: 0,
        wport: 640,
        hport: 550,
        angle: 0.0,
        hborder: 200,
        vborder: 200,
        hspeed: -1,
        vspeed: -1,
        object: 0,
    }];
    let player = w.create(0);
    w.get(player).unwrap().x = 1000.0;
    w.get(player).unwrap().y = 275.0;
    let layers: Vec<gmdata::room::BackgroundLayer> = Vec::new();
    let mut r = Recording::default();
    gmrt::frame::frame_with_background(
        &mut w,
        &mut r,
        &Input::empty(),
        (640, 550),
        Some(gmrt::frame::FrameBackground {
            colour: 0,
            layers: &layers,
            room: (640, 550),
        }),
    )
    .unwrap();
    assert_eq!(r.views.last().and_then(|v| *v).map(|v| v.xview), Some(560));
    assert_eq!(
        r.background_views.last().and_then(|v| *v).map(|v| v.xview),
        Some(560),
        "the background pass got the followed camera, not the old 200 view"
    );
}

/// Every window is screen-space UI, not a world prop. Stats and the shop add
/// `view_xview` themselves; the skill table and inventory do not, so the common
/// carry is what keeps them pinned. Kills leaving their room coordinates alone
/// (they slide away by the camera delta) and moving them twice for the windows
/// that already follow the view.
#[test]
fn every_open_window_keeps_its_screen_position_when_the_camera_moves() {
    let mut w = world_with(vec![]);
    w.room_width = 1300;
    w.room_height = 550;
    w.views.enabled = true;
    w.views.list = vec![View {
        visible: true,
        xview: 200,
        yview: 0,
        wview: 640,
        hview: 550,
        xport: 0,
        yport: 0,
        wport: 640,
        hport: 550,
        angle: 0.0,
        hborder: 200,
        vborder: 200,
        hspeed: -1,
        vspeed: -1,
        object: 0,
    }];
    let player = w.create(0);
    w.get(player).unwrap().x = 1000.0;
    w.get(player).unwrap().y = 275.0;
    // A window root at depth -10 and one child at -11, both created through
    // create_from so they share a UI plane (the skill/inventory shape).
    let root_def = ObjectDef::from_record(
        "Skilltable".into(),
        &Object {
            name: "Skilltable".into(),
            f04: 0,
            f08: false,
            f09: true,
            f0c: -10,
            f10: false,
            f14: u32::MAX,
            f18: u32::MAX,
            events: vec![],
        },
        -10.0,
    );
    let child_def = ObjectDef::from_record(
        "max mp".into(),
        &Object {
            name: "max mp".into(),
            f04: 0,
            f08: false,
            f09: true,
            f0c: -11,
            f10: false,
            f14: u32::MAX,
            f18: u32::MAX,
            events: vec![],
        },
        -11.0,
    );
    w.objects.push(root_def);
    w.objects.push(child_def);
    let root = w.create_from(1, player);
    w.get(root).unwrap().x = 250.0; // 50 px from the left of the old view
    w.get(root).unwrap().y = 100.0;
    let child = w.create_from(2, root);
    w.get(child).unwrap().x = 260.0;
    w.get(child).unwrap().y = 110.0;
    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (640, 550)).unwrap();
    let view = w.views.list[0].xview;
    assert_eq!(
        view, 560,
        "the camera followed the player (right border 200)"
    );
    assert_eq!(
        w.get_ref(root).unwrap().x - view as f64,
        50.0,
        "the root stayed put"
    );
    assert_eq!(
        w.get_ref(child).unwrap().x - view as f64,
        60.0,
        "the child stayed with it"
    );

    // A second move must carry it again, not leave it at the first view.
    w.get(player).unwrap().x = 1200.0;
    frame(&mut w, &mut r, &Input::empty(), (640, 550)).unwrap();
    let view = w.views.list[0].xview;
    assert!(view > 560, "the camera moved again: {view}");
    assert_eq!(
        w.get_ref(root).unwrap().x - view as f64,
        50.0,
        "still on the same screen pixel"
    );
    assert_eq!(w.get_ref(child).unwrap().x - view as f64, 60.0);
}

/// The game's own Alarm-2 handler can face an actor opposite to its hspeed
/// (here the Monkey is left while hspeed points right). The runner keeps 16,
/// but that reads as walking backwards, so the port deliberately runs a
/// head/facing pass at the end of the frame: a paired directional sprite
/// follows the sign of hspeed, giving 19 here. This test pins the deviation.
#[test]
fn an_alarm2_facing_handler_is_turned_to_match_hspeed_at_end_step() {
    let mut w = World::default();
    w.objects.push(def("Monkey", vec![]));
    let face = Action {
        f0c: 7,
        str_params: vec![
            "xaxis = Monkey.x - x; if (xaxis < 0) sprite_index = 16; else sprite_index = 19;"
                .into(),
        ],
        ..action("", vec![])
    };
    w.objects.push(def(
        "Enemy",
        vec![Event {
            group: 2,
            kind: 2,
            actions: vec![face],
        }],
    ));
    for s in [0, 16, 19] {
        w.sprites.insert(
            s,
            SpriteInfo {
                width: 16.0,
                height: 16.0,
                xorigin: 8.0,
                yorigin: 8.0,
                masks: vec![],
                frames: 1,
            },
        );
    }
    std::sync::Arc::make_mut(&mut w.facing_pairs).insert(16, (16, 19));
    std::sync::Arc::make_mut(&mut w.facing_pairs).insert(19, (16, 19));

    let monkey = w.create(0);
    w.get(monkey).unwrap().x = 100.0;
    w.get(monkey).unwrap().y = 100.0;
    let enemy = w.create(1);
    {
        let mut e = w.get(enemy).unwrap();
        e.x = 300.0;
        e.y = 100.0;
        e.hspeed = 3.0; // moving RIGHT, but the Monkey is to its LEFT
        e.sprite_index = 19;
        e.set_alarm(2, 1); // fires in this frame's alarm phase
    }
    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (640, 480)).unwrap();
    let e = w.get_ref(enemy).unwrap();
    assert_eq!(e.alarms[2], 0, "the instance's own Alarm 2 fired");
    assert_eq!(e.hspeed, 3.0, "hspeed still points away from the Monkey");
    assert_eq!(
        e.sprite_index, 19,
        "the deliberate facing pass follows hspeed, not the event's choice"
    );
}

/// A skill page's level numbers are UI children at depth -20, outside the
/// -15..=-9 band the first window fix grouped. They therefore escaped the
/// window plane sort and drew after a newer Stats panel, which is the report
/// "the number for each skill is not at the same z height as the skill menu
/// (it is always on top)".
///
/// Kills: sorting by whole UI plane only when both depths are inside the
/// window band; a deep child of an older window must still belong to that
/// older plane.
#[test]
fn a_deep_ui_child_sorts_with_its_window_not_against_another_window() {
    let mut w = world_with(vec![]);
    w.sprites.insert(
        1,
        SpriteInfo {
            width: 16.0,
            height: 16.0,
            xorigin: 0.0,
            yorigin: 0.0,
            masks: vec![],
            frames: 1,
        },
    );
    w.sprites.insert(
        2,
        SpriteInfo {
            width: 16.0,
            height: 16.0,
            xorigin: 0.0,
            yorigin: 0.0,
            masks: vec![],
            frames: 1,
        },
    );
    let make = |name: &str, depth: f64, sprite: i32| {
        let mut d = def(name, vec![]);
        d.depth = depth;
        d.sprite = sprite;
        d
    };
    w.objects.push(make("old window", -10.0, 0)); // slot 1
    w.objects.push(make("skill number", -20.0, 1)); // slot 2
    w.objects.push(make("new window", -10.0, 2)); // slot 3
    let player = w.create(0);
    let old_window = w.create_from(1, player);
    let number = w.create_from(2, old_window);
    assert_ne!(
        w.get_ref(number).unwrap().ui_group,
        0,
        "the number joined the window plane"
    );
    let _new_window = w.create_from(3, player);

    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    let at = |sprite: i32| {
        all_ops(&w)
            .position(|op| matches!(op, gmrt::draw::Op::Sprite { sprite: s, .. } if *s == sprite))
            .unwrap_or_else(|| panic!("sprite {sprite} drawn"))
    };
    assert!(
        at(2) > at(1),
        "the newer window's panel (sprite 2 at {}) draws after the older window's deep number (sprite 1 at {})",
        at(2),
        at(1)
    );
}

/// Kills: a deferred dialog resume (web/mobile hosts) runs
/// `game_load` *between* frames, setting `room_change`; the next
/// frame cleared it at entry before `warped` could see it,
/// orphaning the load (Load appeared to do nothing on web/mobile
/// while desktop, whose host answers synchronously mid-frame,
/// worked). A warp pending at frame entry must reach the caller
/// untouched, with no frame run behind it.
#[test]
fn a_room_change_set_between_frames_survives_to_the_caller() {
    let mut w = world_with(vec![]);
    w.create(0);
    w.room_change = Some(50);
    let mut r = Recording::default();
    gmrt::frame::frame_with_background(&mut w, &mut r, &Input::empty(), (320, 240), None).unwrap();
    assert_eq!(
        w.room_change,
        Some(50),
        "the pre-frame warp must reach the caller"
    );
    assert!(!w.frame_presented, "no frame may run behind a pending warp");
}
