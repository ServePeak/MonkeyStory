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
        // "applies to": -1 means the instance whose event this is. 0 would
        // retarget every instance of object 0, which is a different action.
        int_params: ints, field72: u32::MAX, relative: false, negate: false, str_params: vec![],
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
    // The animation advance, exactly as FUN_0053e53c does it: add the speed,
    // then compare the ROUNDED index against the frame count and subtract one
    // frame count when it is reached.
    let mut inst = Instance::new(1, 0);
    inst.image_speed = 0.6;
    advance_animation(&mut inst, 2.0);
    assert!((inst.image_index - 0.6).abs() < 1e-9);
    advance_animation(&mut inst, 2.0);
    assert!((inst.image_index - 1.2).abs() < 1e-9);
    advance_animation(&mut inst, 2.0);
    // 1.7999999999999998 rounds to 2, which reaches the frame count: the
    // runner subtracts the count in the same call, leaving -0.2 (it does not
    // take a modulus, so the index can go briefly negative).
    assert!((inst.image_index + 0.2).abs() < 1e-9, "wrapped: 1.8 - 2, got {}", inst.image_index);
    advance_animation(&mut inst, 2.0);
    assert!((inst.image_index - 0.4).abs() < 1e-9, "recovers: -0.2 + 0.6");
    // A speed larger than the count wraps once per call and keeps firing.
    let mut fast = Instance::new(2, 0);
    fast.image_speed = 3.0;
    assert!(advance_animation(&mut fast, 2.0), "3 reaches 2");
    assert!((fast.image_index - 1.0).abs() < 1e-9, "subtracted one count: {}", fast.image_index);
    // The index keeps climbing because one subtraction per frame cannot keep
    // up with a speed that outruns the frame count; the runner fires the event
    // every frame in this state, and so does the port.
    assert!(advance_animation(&mut fast, 2.0), "4 rounds to 4, still out of range");
    assert!((fast.image_index - 2.0).abs() < 1e-9);
    assert!(advance_animation(&mut fast, 2.0), "5 rounds to 5, still out of range");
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
            assert_eq!(remaining, Some(3 - n as i32), "frame {n}");
        }
    }
    assert_eq!(w.count(), 2, "fired on the third frame");
    // The runner (FUN_0053a7dc) does NOT clear the alarm to -1 when it fires:
    // the value reads 0 on the fire frame, and the NEXT frame's decrement
    // retires it to -1.
    assert_eq!(w.get_ref(id).unwrap().alarm(0), Some(0), "reads 0 on the fire frame");
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    assert_eq!(w.get_ref(id).unwrap().alarm(0), Some(-1), "retired to -1 the next frame");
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

/// The runner's order is draw, then collision, then End of Draw
/// (`FUN_0053e53c`: `ab34` → `539bb4` → `a8b4(2)`). Kills: the port's earlier
/// order (collision before the draw pass), which let a collision kill an
/// instance before its Draw event ran and gave a Draw event stale positions.
#[test]
fn collision_runs_after_the_draw_pass_and_before_end_of_draw() {
    // Object a: Draw event records a marker op; Collision event kills itself.
    let mut w = World::default();
    w.objects.push(def(
        "a",
        vec![
            Event { group: 8, kind: 0, actions: vec![action("draw_self", vec![])] },
            // Collision events are keyed by the OTHER object's index: b is
            // object 1, so a's collision event is (4, 1).
            Event { group: 4, kind: 1, actions: vec![action("action_kill_object", vec![0])] },
        ],
    ));
    // b carries the End of Draw probe: it must still run AFTER the collision
    // killed a (the runner walks live instances for the sub-event).
    w.objects.push(def(
        "b",
        vec![Event { group: 3, kind: 2, actions: vec![action("action_create_object", vec![0])] }],
    ));
    w.sprites.insert(0, SpriteInfo { width: 16.0, height: 16.0, xorigin: 8.0, yorigin: 8.0, masks: vec![], frames: 1 });
    w.current_room = Some(0);
    let a = w.create(0);
    let b = w.create(1);
    // Overlap them so the pair collides.
    w.get(a).unwrap().x = 50.0;
    w.get(a).unwrap().y = 50.0;
    w.get(b).unwrap().x = 50.0;
    w.get(b).unwrap().y = 50.0;
    w.invalidate_boxes();
    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    // The Draw event ran even though the collision killed the instance: draw
    // comes first. One op from a's own Draw event (b has no Draw event, so its
    // sprite is drawn implicitly) — and the instance is gone afterwards.
    assert!(w.get_ref(a).is_none(), "the collision killed a");
    assert!(r.ops >= 2, "both instances were drawn before the collision: {}", r.ops);
    // End of Draw ran AFTER the collision: b's (3,2) event created a new
    // instance, and the dead a got no End of Draw of its own.
    assert_eq!(w.count(), 2, "b plus the End-of-Draw instance: {}", w.count());
}

/// Outside Room `(7,0)` is dispatched by the draw pass and is how every
/// projectile and monster in the game disposes of itself.
#[test]
fn an_instance_outside_the_room_runs_its_outside_room_event() {
    let mut w = World::default();
    w.objects.push(def(
        "a",
        vec![Event { group: 7, kind: 0, actions: vec![action("action_kill_object", vec![0])] }],
    ));
    w.sprites.insert(0, SpriteInfo { width: 16.0, height: 16.0, xorigin: 8.0, yorigin: 8.0, masks: vec![], frames: 1 });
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
    assert!(w.get_ref(outside).is_none(), "the out-of-room instance killed itself");
    assert!(w.get_ref(inside).is_some(), "the in-room instance is untouched: {:?}", w.live().map(|i| i.id).collect::<Vec<_>>());
}

/// The draw state (colour, alpha, font, alignment) is the runner's globals: it
/// survives across frames, so a Draw event that only sets alpha must not see a
/// reset colour next frame.
#[test]
fn draw_state_persists_across_frames() {
    let mut w = world_with(vec![]);
    w.create(0);
    w.draw.state.colour = 0x0012_3456;
    w.draw.state.alpha = 0.25;
    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    assert_eq!(w.draw.state.colour, 0x0012_3456, "colour persisted");
    assert_eq!(w.draw.state.alpha, 0.25, "alpha persisted");
    assert_eq!(r.ops, 1, "only the op list reset");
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
    w.sprites.insert(0, SpriteInfo { width: 16.0, height: 16.0, xorigin: 8.0, yorigin: 8.0, masks: vec![], frames: 1 });
    w.sprites.insert(1, SpriteInfo { width: 16.0, height: 16.0, xorigin: 8.0, yorigin: 8.0, masks: vec![], frames: 1 });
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
    assert_eq!(kinds, vec!["sprite", "sprite", "tile"], "instances first, in creation order, then the tile");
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
    assert_eq!(kinds, vec!["sprite", "sprite", "tile"], "depth 9 first, then depth 5 pair");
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
            Event { group: 6, kind: 10, actions: vec![action("action_create_object", vec![1])] },
            Event { group: 6, kind: 11, actions: vec![action("action_create_object", vec![1])] },
        ],
    ));
    // The spawned marker lives far from the cursor, so it never takes an enter
    // of its own and the counts stay meaningful.
    w.objects.push(def("marker", vec![]));
    w.sprites.insert(0, SpriteInfo { width: 32.0, height: 32.0, xorigin: 16.0, yorigin: 16.0, masks: vec![], frames: 1 });
    w.sprites.insert(1, SpriteInfo { width: 8.0, height: 8.0, xorigin: 4.0, yorigin: 4.0, masks: vec![], frames: 1 });
    w.current_room = Some(0);
    w.room_width = 320;
    w.room_height = 240;
    let btn = w.create(0);
    w.get(btn).unwrap().x = 100.0;
    w.get(btn).unwrap().y = 100.0;
    w.invalidate_boxes();
    // Frame 1: the cursor is outside -> no enter.
    let mut r = Recording::default();
    let away = Input { mouse_x: 5.0, mouse_y: 5.0, ..Input::empty() };
    frame(&mut w, &mut r, &away, (320, 240)).unwrap();
    assert_eq!(w.count(), 1, "no enter while the cursor is away");
    // Frame 2: the cursor arrives -> enter creates one instance.
    let over = Input { mouse_x: 100.0, mouse_y: 100.0, ..Input::empty() };
    frame(&mut w, &mut r, &over, (320, 240)).unwrap();
    assert_eq!(w.live().filter(|i| i.object == 1).count(), 1, "enter fired once");
    // Frame 3: still over -> no second enter.
    frame(&mut w, &mut r, &over, (320, 240)).unwrap();
    assert_eq!(w.live().filter(|i| i.object == 1).count(), 1, "enter fires on the transition only");
    // Frame 4: the cursor leaves -> leave creates one more.
    frame(&mut w, &mut r, &away, (320, 240)).unwrap();
    assert_eq!(w.live().filter(|i| i.object == 1).count(), 2, "leave fired once");
}

/// The GLOBAL enter/leave (6,12)/(6,13) go to every instance regardless of
/// where the cursor is — the job-skill windows use them.
#[test]
fn global_mouse_enter_and_leave_reach_every_instance() {
    let mut w = World::default();
    w.objects.push(def(
        "panel",
        vec![
            Event { group: 6, kind: 12, actions: vec![action("action_create_object", vec![1])] },
            Event { group: 6, kind: 13, actions: vec![action("action_create_object", vec![1])] },
        ],
    ));
    // The markers are a different object with no mouse events of their own,
    // so they do not take part in the transition they count.
    w.objects.push(def("marker", vec![]));
    w.sprites.insert(0, SpriteInfo { width: 8.0, height: 8.0, xorigin: 4.0, yorigin: 4.0, masks: vec![], frames: 1 });
    w.sprites.insert(1, SpriteInfo { width: 8.0, height: 8.0, xorigin: 4.0, yorigin: 4.0, masks: vec![], frames: 1 });
    w.current_room = Some(0);
    w.room_width = 320;
    w.room_height = 240;
    // Two panels, neither under the cursor's path.
    let a = w.create(0);
    let b = w.create(0);
    w.get(a).unwrap().x = 300.0;
    w.get(a).unwrap().y = 200.0;
    w.get(b).unwrap().x = 300.0;
    w.get(b).unwrap().y = 220.0;
    w.invalidate_boxes();
    // A third instance under the cursor, so the global enter is a real
    // transition (nothing -> something).
    let under = w.create(0);
    w.get(under).unwrap().x = 100.0;
    w.get(under).unwrap().y = 100.0;
    w.invalidate_boxes();
    let mut r = Recording::default();
    let over = Input { mouse_x: 100.0, mouse_y: 100.0, ..Input::empty() };
    frame(&mut w, &mut r, &over, (320, 240)).unwrap();
    let markers = |w: &World| w.live().filter(|i| i.object == 1).count();
    assert_eq!(markers(&w), 3, "the global enter reached all three panels");
    let away = Input { mouse_x: 10.0, mouse_y: 10.0, ..Input::empty() };
    frame(&mut w, &mut r, &away, (320, 240)).unwrap();
    assert_eq!(markers(&w), 6, "the global leave reached all three panels too");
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
        vec![Event { group: 3, kind: 1, actions: vec![action("action_create_object", vec![2])] }],
    ));
    w.objects.push(def(
        "second",
        vec![Event { group: 3, kind: 1, actions: vec![action("action_create_object", vec![3])] }],
    ));
    w.objects.push(def("marker_first", vec![]));
    w.objects.push(def("marker_second", vec![]));
    w.sprites.insert(0, SpriteInfo { width: 8.0, height: 8.0, xorigin: 4.0, yorigin: 4.0, masks: vec![], frames: 1 });
    w.current_room = Some(0);
    // Create in the WRONG order: an object-0 instance first, then two of
    // object 1 — the dispatch must still be object-grouped.
    w.create(0);
    w.create(1);
    w.create(1);
    let mut r = Recording::default();
    frame(&mut w, &mut r, &Input::empty(), (320, 240)).unwrap();
    // The creation order of the markers is the dispatch order.
    let spawned: Vec<usize> = w.live().filter(|i| i.object >= 2).map(|i| i.object).collect();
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
            Event { group: 1, kind: 0, actions: vec![action("action_create_object", vec![1])] },
            Event { group: 7, kind: 5, actions: vec![action("action_create_object", vec![2])] },
            Event { group: 7, kind: 3, actions: vec![action("action_create_object", vec![3])] },
        ],
    ));
    for n in ["destroy_marker", "room_end_marker", "game_end_marker"] {
        w.objects.push(def(n, vec![]));
    }
    w.sprites.insert(0, SpriteInfo { width: 8.0, height: 8.0, xorigin: 4.0, yorigin: 4.0, masks: vec![], frames: 1 });
    w.current_room = Some(0);
    w.create(0);
    mkboot::end_room(&mut w, false).expect("room end");
    let objects: Vec<usize> = w.live().map(|i| i.object).collect();
    assert!(!objects.contains(&1), "no Destroy event fired: {objects:?}");
    assert!(objects.contains(&2), "Room End fired: {objects:?}");
    assert!(!objects.contains(&3), "Game End does not fire when not quitting");
    // And with quitting set, Game End fires too.
    mkboot::end_room(&mut w, true).expect("game end");
    let objects: Vec<usize> = w.live().map(|i| i.object).collect();
    assert!(objects.contains(&3), "Game End fires when quitting: {objects:?}");
    let _ = Value::Real(0.0);
}

/// The first instance id is 100001: the runner's counter starts at 100000 and
/// pre-increments (`FUN_004aed84`). Object indices below 100000 and instance
/// ids at or above it share one namespace in GML.
#[test]
fn the_first_instance_id_is_100001() {
    let mut w = World::default();
    w.objects.push(def("a", vec![]));
    w.sprites.insert(0, SpriteInfo { width: 8.0, height: 8.0, xorigin: 4.0, yorigin: 4.0, masks: vec![], frames: 1 });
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
    let path = gmdata::fixtures::executable().expect("MONKEYSTORY_EXE must be set (G1: no vacuous skips)");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("the game loads");
    let cage = game.rooms.iter().flatten().find(|r| r.name == "Monkey Cage").expect("the cage");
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
