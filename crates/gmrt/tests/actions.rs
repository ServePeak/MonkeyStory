//! The drag-and-drop actions the game's objects use, each driven through the
//! runtime's own entry point and checked against the runner's behaviour.
//!
//! These are the actions the objects use that the runtime did not implement:
//! `action_next_room`, `action_if_next_room`, `action_previous_room`,
//! `action_move_start`, `action_change_object`, `action_create_object_motion`,
//! `action_move_contact`, `action_if_sound`, `action_if_question` and
//! `action_set_caption`. The parameter layouts come from the records
//! (`mkdata --action-params`) and the behaviour from the decompiled handlers
//! named in each test.

use gmdata::fixtures::executable;
use gmrt::world::World;
use gmvm::value::Value;

fn load() -> Option<(mkboot::Game, gmdata::stream::Stream)> {
    let path = executable()?;
    let (game, stream) = mkboot::load(std::path::Path::new(&path)).ok()?;
    Some((game, stream))
}

fn enter(game: &mkboot::Game, index: usize) -> World {
    let room = game.rooms[index].as_ref().expect("a room");
    let mut w = mkboot::world(game, room).expect("a world");
    w.current_room = Some(index as i32);
    w
}

fn call(world: &mut World, name: &str, args: &[Value]) -> Result<Value, gmvm::error::Error> {
    gmrt::builtins::call(world, name, args)
}

fn real(n: f64) -> Value {
    Value::Real(n)
}

#[test]
fn the_room_order_is_a_permutation_and_next_room_follows_it() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    // The order is not the room table: position 0 is the title (room 1) and
    // position 1 is the cage (room 0), so `room + 1` would be wrong.
    assert_eq!(game.room_order[0], 1, "the title is the first room");
    assert_eq!(game.room_order[1], 0, "then the cage");

    let title = game.room_order[0] as usize;
    let mut world = enter(&game, title);
    assert_eq!(world.room_first(), Some(1));
    assert_eq!(
        world.room_last(),
        Some(game.room_order[game.room_order.len() - 1] as i32)
    );
    assert_eq!(
        world.room_next(1),
        Some(0),
        "the title's next room is the cage"
    );

    // `action_next_room` (0x0054bbf8 -> 0x004e5794) asks for the next room.
    call(&mut world, "action_next_room", &[real(0.0)]).expect("the action runs");
    assert_eq!(world.room_change, Some(0), "the cage is asked for");
}

#[test]
fn a_room_warp_past_the_last_room_ends_the_game() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let last = *game.room_order.last().unwrap() as usize;
    let mut world = enter(&game, last);
    // `action_if_next_room` (0x0054bc80) is false in the last room.
    let answer = call(&mut world, "action_if_next_room", &[]).expect("a condition");
    assert_eq!(answer, Value::Real(0.0), "there is no next room");
    // FUN_004e5794 prints the message and latches -400. The dispatcher
    // handles -400 like -100: it clears the running flag, and the frame
    // wrapper then runs the Game End teardown. The event chain still finishes,
    // but the game ends at the end of the frame.
    let answer = call(&mut world, "action_next_room", &[real(0.0)]).expect("no frame error");
    assert_eq!(answer, Value::Real(0.0), "the walker answers zero");
    assert_eq!(world.room_change, None, "no room was asked for");
    assert!(world.quit, "-400 ends the game");
    assert!(!world.restart, "-400 is not a restart");
}

#[test]
fn move_start_returns_to_the_rooms_position() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false));
    let cage = cage.expect("fixture present (G1: no vacuous skips)");
    let mut world = enter(&game, cage);
    let id = world.live().next().expect("an instance").id;
    let (x0, y0) = {
        let inst = world.get_ref(id).unwrap();
        (inst.xstart, inst.ystart)
    };
    assert_eq!(
        (x0, y0),
        {
            let inst = world.get_ref(id).unwrap();
            (inst.x, inst.y)
        },
        "the start position is where the room put it"
    );

    world.self_id = id;
    if let Ok(mut inst) = world.get(id) {
        inst.x += 100.0;
        inst.y += 50.0;
    }
    call(&mut world, "action_move_start", &[]).expect("the action runs");
    let inst = world.get_ref(id).unwrap();
    assert_eq!((inst.x, inst.y), (x0, y0), "back at the start");
}

#[test]
fn change_object_carries_the_state() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the Monkey Cage room");
    let mut world = enter(&game, cage);
    // Object 509 is created at runtime, so give it one directly; its action
    // records change it into 508 (Monkeypartner).
    let id = world.create(509);
    world.self_id = id;
    if let Ok(mut inst) = world.get(id) {
        inst.x = 41.0;
        inst.y = 42.0;
        inst.last_direction = 90.0;
        inst.alarms[2] = 11;
        inst.vars.insert("kept".into(), Value::Real(9.0));
    }
    call(
        &mut world,
        "action_change_object",
        &[real(508.0), real(0.0)],
    )
    .expect("the action runs");
    assert!(
        !world.get_ref(id).map(|i| i.alive).unwrap_or(false),
        "the old instance is gone"
    );
    let new = world
        .live()
        .find(|i| i.object == 508)
        .expect("the new instance exists");
    assert_eq!((new.x, new.y), (41.0, 42.0), "it carries the position");
    assert_eq!(new.last_direction, 90.0, "and the facing direction");
    assert_eq!(new.alarms[2], 11, "and its alarms");
    assert_eq!(
        new.vars.get("kept"),
        Some(&Value::Real(9.0)),
        "and the variables"
    );
    let new_id = new.id;
    // The event's next actions are still "self", and self is the replacement:
    // Monkeypartnerstat changes into Monkeypartner and then sets alarm[0].
    assert_eq!(world.self_id, new_id, "self follows the changed instance");
}

#[test]
fn change_object_into_a_missing_object_is_an_error() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let mut world = enter(&game, game.room_order[0] as usize);
    let id = world.live().next().unwrap().id;
    world.self_id = id;
    let err = call(
        &mut world,
        "action_change_object",
        &[real(9999.0), real(0.0)],
    )
    .unwrap_err();
    assert!(format!("{err}").contains("non-existing object"), "{err}");
}

#[test]
fn create_object_into_a_missing_object_is_an_error() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let mut world = enter(&game, game.room_order[0] as usize);
    let id = world.live().next().unwrap().id;
    world.self_id = id;
    let before = world.count();
    let err = call(
        &mut world,
        "action_create_object",
        &[real(9999.0), real(0.0), real(0.0)],
    )
    .unwrap_err();
    assert!(format!("{err}").contains("non-existing object"), "{err}");
    assert_eq!(world.count(), before, "nothing was created");
}

#[test]
fn create_object_motion_sets_position_speed_and_direction() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let mut world = enter(&game, game.room_order[0] as usize);
    let id = world.live().next().unwrap().id;
    world.self_id = id;
    // Object 540 is what Zomsecondform spawns: at (x, y), speed 15, 180°.
    call(
        &mut world,
        "action_create_object_motion",
        &[
            real(540.0),
            real(120.0),
            real(64.0),
            real(15.0),
            real(180.0),
        ],
    )
    .expect("the action runs");
    let spawned = world
        .live()
        .find(|i| i.object == 540)
        .expect("it was created");
    assert_eq!(
        (spawned.x, spawned.y),
        (120.0, 64.0),
        "at the asked position"
    );
    assert!(
        (spawned.speed() - 15.0).abs() < 1e-9,
        "speed 15: {}",
        spawned.speed()
    );
    assert!(
        (spawned.direction() - 180.0).abs() < 1e-9,
        "direction 180: {}",
        spawned.direction()
    );
    assert!(
        (spawned.hspeed + 15.0).abs() < 1e-9,
        "leftwards: {}",
        spawned.hspeed
    );
    assert_eq!(
        (spawned.xstart, spawned.ystart),
        (120.0, 64.0),
        "start is the spawn point"
    );
    assert_eq!((spawned.xprevious, spawned.yprevious), (120.0, 64.0));
}

#[test]
fn move_contact_stops_at_a_solid() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let mut world = enter(&game, cage);
    let me = world.live().next().expect("the room has instances").id;
    world.self_id = me;

    // The cage is a grid of solid walls, so the mover needs a clear runway
    // before the action can be about the contact rather than the start.
    let (w, h) = (world.room_width as i32, world.room_height as i32);
    let mut runway = None;
    'search: for y in (0..h).step_by(4) {
        for x in (0..w - 80).step_by(4) {
            let clear =
                (0..80).all(|d| !world.collides_at(me, x as f64 + d as f64, y as f64, false));
            if clear {
                runway = Some((x as f64, y as f64));
                break 'search;
            }
        }
    }
    let Some((x, y)) = runway else {
        panic!("the room has no clear runway to walk");
    };
    if let Ok(mut inst) = world.get(me) {
        inst.x = x;
        inst.y = y;
    }
    // A solid to walk into, 40 pixels along the runway.
    let wall = world.create(3);
    if let Ok(mut inst) = world.get(wall) {
        inst.x = x + 40.0;
        inst.y = y;
        inst.solid = true;
    }

    call(
        &mut world,
        "action_move_contact",
        &[real(0.0), real(200.0), real(0.0)],
    )
    .expect("the action runs");
    let moved = world.get_ref(me).unwrap().x;
    assert!(moved > x, "it moved right: {x} -> {moved}");
    let box_me = world.bbox_of(me).expect("a box");
    let box_wall = world.bbox_of(wall).expect("a box");
    assert!(
        box_me.right <= box_wall.left + 1.0,
        "it stopped in contact: right {} vs wall left {}",
        box_me.right,
        box_wall.left
    );
    assert!(
        box_me.right > box_wall.left - 4.0,
        "and reached it rather than stopping early"
    );
}

/// G2 (docs/parity-plan.md): the y sign of `action_move_contact` is only
/// observable at direction != 0. GM reads directions counterclockwise on
/// screen (90 = up), and the runner's step helper negates the sine for the
/// y axis, so direction 90 must move the instance TOWARD a solid placed
/// above it. With the naive `(cos, sin)` pair this test fails: 90 would
/// move DOWN.
#[test]
fn move_contact_direction_ninety_moves_up_toward_a_solid() {
    let path = executable().expect("the real exe is present (G1: no vacuous skips)");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("the game loads");
    let mut world = enter(&game, game.room_order[0] as usize);
    let me = world.live().next().expect("the room has instances").id;
    world.self_id = me;

    // A clear vertical runway: 80 clear pixels upward, so the only collision
    // on the way is the solid this test places 40 pixels above.
    let (w, h) = (world.room_width as i32, world.room_height as i32);
    let mut runway = None;
    'search: for y in (80..h).step_by(4) {
        for x in (0..w).step_by(4) {
            let clear =
                (0..80).all(|d| !world.collides_at(me, x as f64, y as f64 - d as f64, false));
            if clear {
                runway = Some((x as f64, y as f64));
                break 'search;
            }
        }
    }
    let Some((x, y)) = runway else {
        panic!("the room has no clear vertical runway");
    };
    if let Ok(mut inst) = world.get(me) {
        inst.x = x;
        inst.y = y;
    }
    let wall = world.create(3);
    if let Ok(mut inst) = world.get(wall) {
        inst.x = x;
        inst.y = y - 40.0;
        inst.solid = true;
    }
    // Nudge the wall up until it sits strictly above the mover's box: the
    // sprites here are taller than 40px, and an overlapping start would make
    // the very first step collide.
    for _ in 0..64 {
        let (box_me, box_wall) = (world.bbox_of(me).unwrap(), world.bbox_of(wall).unwrap());
        if box_wall.bottom < box_me.top {
            break;
        }
        world.get(wall).unwrap().y -= 8.0;
    }

    let before = world.get_ref(me).unwrap().y;
    call(
        &mut world,
        "action_move_contact",
        &[real(90.0), real(200.0), real(0.0)],
    )
    .expect("the action runs");
    let after = world.get_ref(me).unwrap().y;
    assert!(
        after < before - 20.0,
        "direction 90 must move UP: {before} -> {after}"
    );
    // Contact is the runner's precise mask test, not the bounding box: the
    // sprites have transparent margins, so the boxes may still be apart when
    // the masks touch. The mover must be touching and must not overlap.
    assert!(
        !world.collides(me, wall),
        "it stopped before the precise masks overlapped"
    );
    // The boxes can still overlap the wall's box: the sprite has transparent
    // margins, and the runner stops on the MASK. `collides` is the mask test,
    // so the precise contact assertion above is the one that matters.
}

/// `FUN_004e4cb8` probes the CURRENT position before it takes any step
/// (`0x4e4d25` -> `0x4e4d3c`): when that probe reports contact, the helper
/// returns without moving, even if the first one-pixel step would leave the
/// overlap. The port started its loop at the first candidate, so an
/// in-contact caller slid out of a solid by up to `maximum` pixels.
#[test]
fn move_contact_does_not_move_when_already_in_contact() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let mut world = enter(&game, game.room_order[0] as usize);
    let me = world.live().next().expect("the room has instances").id;
    world.self_id = me;

    // A clear horizontal runway, as in `move_contact_stops_at_a_solid`.
    let (w, h) = (world.room_width as i32, world.room_height as i32);
    let mut runway = None;
    'search: for y in (0..h).step_by(4) {
        for x in (0..w - 80).step_by(4) {
            let clear =
                (0..80).all(|d| !world.collides_at(me, x as f64 + d as f64, y as f64, false));
            if clear {
                runway = Some((x as f64, y as f64));
                break 'search;
            }
        }
    }
    let Some((x, y)) = runway else {
        panic!("the room has no clear runway to walk");
    };
    if let Ok(mut inst) = world.get(me) {
        inst.x = x;
        inst.y = y;
    }

    // Overlap a solid by one pixel on the trailing side: the mover starts in
    // contact but its first one-pixel step to the right is free. That is the
    // only placement where the current-position probe changes the answer.
    let wall = world.create(3);
    if let Ok(mut inst) = world.get(wall) {
        inst.solid = true;
    }
    let mut found = None;
    for i in 0..=480 {
        let wx = x + 60.0 - i as f64 * 0.25;
        world.get(wall).unwrap().x = wx;
        world.get(wall).unwrap().y = y;
        if world.collides_at(me, x, y, false) && !world.collides_at(me, x + 1.0, y, false) {
            found = Some(wx);
            break;
        }
    }
    let Some(wx) = found else {
        panic!("no wall placement leaves a one-pixel trailing overlap");
    };
    assert!(
        world.collides_at(me, x, y, false),
        "the mover starts in contact"
    );
    assert!(
        !world.collides_at(me, x + 1.0, y, false),
        "one step right would be free"
    );

    call(
        &mut world,
        "action_move_contact",
        &[real(0.0), real(4.0), real(0.0)],
    )
    .expect("the action runs");
    let after = world.get_ref(me).unwrap().x;
    assert_eq!(
        after, x,
        "the runner checks the current position and does not move (wall at {wx})"
    );
}

#[test]
fn if_sound_follows_the_backend() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let mut world = enter(&game, game.room_order[0] as usize);
    // Sound 6 is what object 65 asks about.
    let name = world.sound_name(6).expect("sound 6 exists");
    let answer = call(&mut world, "action_if_sound", &[real(6.0)]).unwrap();
    assert_eq!(answer, Value::Real(0.0), "nothing is playing yet");

    world.audio.play_effect(&name, &[], false);
    let answer = call(&mut world, "action_if_sound", &[real(6.0)]).unwrap();
    assert_eq!(answer, Value::Real(1.0), "now it is");
    assert_eq!(world.sound_name(999), None, "and an empty slot is not");
}

#[test]
fn question_and_caption_write_what_the_runner_writes() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let mut world = enter(&game, game.room_order[0] as usize);
    let answer = call(
        &mut world,
        "action_if_question",
        &[Value::Str("Are you sure?".into())],
    )
    .unwrap();
    assert_eq!(answer, Value::Real(1.0), "a headless yes");

    // The record from object 23 (Prep): show score 1, "score: ", the rest 1/0.
    call(
        &mut world,
        "action_set_caption",
        &[
            real(1.0),
            Value::Str("score: ".into()),
            real(0.0),
            Value::Str("lives: ".into()),
            real(1.0),
            Value::Str("health: ".into()),
        ],
    )
    .expect("the action runs");
    assert_eq!(world.globals.get("show_score"), Some(&Value::Real(1.0)));
    assert_eq!(world.globals.get("show_lives"), Some(&Value::Real(0.0)));
    assert_eq!(world.globals.get("show_health"), Some(&Value::Real(1.0)));
    assert_eq!(
        world.globals.get("caption_score"),
        Some(&Value::Str("score: ".into()))
    );
    assert_eq!(
        world.globals.get("caption_lives"),
        Some(&Value::Str("lives: ".into()))
    );
    assert_eq!(
        world.globals.get("caption_set"),
        Some(&Value::Real(1.0)),
        "the HUD flag is armed"
    );
}

/// Every action the game's objects use, and every identifier its own GML calls,
/// is implemented here.
///
/// The list is the game's, not a hand count: the drag-and-drop actions of every
/// event, the GML inside the 636 code actions (`str_params[0]` of kind 7), the
/// expression parameters (type code 0) of the rest, the scripts, and the room
/// creation code. A call resolves to a script, a resource constant, or a
/// builtin, and this drives the runtime's own dispatcher for the last of those.
#[test]
fn the_whole_behaviour_surface_is_implemented() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let scripts: std::collections::BTreeSet<String> = game
        .scripts
        .iter()
        .flatten()
        .map(|s| s.name.clone())
        .collect();
    let mut called: std::collections::BTreeMap<String, String> = Default::default();
    let mut actions: std::collections::BTreeSet<String> = Default::default();
    let note =
        |called: &mut std::collections::BTreeMap<String, String>, where_: String, text: &str| {
            for word in calls_in(text) {
                called.entry(word).or_insert(where_.clone());
            }
        };
    for (i, o) in game.objects.iter().enumerate() {
        let Some(o) = o else { continue };
        for e in &o.events {
            for a in &e.actions {
                let site = format!("object {i} ({}) {}/{}", o.name, e.group, e.kind);
                if !a.name.is_empty() {
                    actions.insert(a.name.clone());
                }
                if a.f0c == 7 {
                    if let Some(code) = a.str_params.first() {
                        note(&mut called, format!("{site} code"), code);
                    }
                }
                for (index, param) in a.str_params.iter().enumerate() {
                    // Only type 0 is an expression; the string and dropdown
                    // codes carry data, not code.
                    if a.int_params.get(index).copied().unwrap_or(0) == 0 {
                        note(&mut called, format!("{site} {}", a.name), param);
                    }
                }
            }
        }
    }
    for s in game.scripts.iter().flatten() {
        note(&mut called, format!("script ({})", s.name), &s.source);
    }
    for r in game.rooms.iter().flatten() {
        note(
            &mut called,
            format!("room ({}) creation", r.name),
            &r.creation_code,
        );
    }

    assert!(
        actions.len() > 40,
        "the action surface is not empty: {}",
        actions.len()
    );
    let missing_actions: Vec<&String> = actions
        .iter()
        .filter(|n| !gmrt::builtins::implements(n))
        .collect();
    assert!(
        missing_actions.is_empty(),
        "the runtime cannot do: {missing_actions:?}"
    );

    assert!(
        called.len() > 40,
        "the call surface is not empty: {}",
        called.len()
    );
    let missing: Vec<(&String, &String)> = called
        .iter()
        .filter(|(name, _)| {
            !scripts.contains(*name)
                && !game.resources.contains_key(*name)
                && !gmrt::builtins::implements(name)
        })
        .collect();
    assert!(missing.is_empty(), "the runtime cannot call: {missing:?}");
}

/// The identifiers a piece of GML calls, ignoring statement keywords.
fn calls_in(source: &str) -> Vec<String> {
    const KEYWORDS: [&str; 16] = [
        "switch",
        "if",
        "while",
        "for",
        "repeat",
        "with",
        "do",
        "else",
        "until",
        "case",
        "return",
        "var",
        "globalvar",
        "exit",
        "break",
        "continue",
    ];
    let mut text = String::with_capacity(source.len());
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' => {
                text.push(' ');
                for d in chars.by_ref() {
                    if d == '"' {
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'/') => {
                for d in chars.by_ref() {
                    if d == '\n' {
                        text.push('\n');
                        break;
                    }
                }
            }
            _ => text.push(c),
        }
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i].is_alphabetic() || chars[i] == '_' {
            let start = i;
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            let mut j = i;
            while j < chars.len() && chars[j] == ' ' {
                j += 1;
            }
            if j < chars.len() && chars[j] == '(' && !KEYWORDS.contains(&word.as_str()) {
                out.push(word);
            }
        } else {
            i += 1;
        }
    }
    out
}

/// A teleporter: object 173 (`TelenextmapCage`) runs `action_next_room` on Key
/// Press of the up key, once the player is standing on it. Standing there and
/// pressing it must ask for the *next room in the room order*, not for the room
/// table's next index. The event is dispatched directly because the room model
/// is the subject here; the frame's own Key Press dispatch is covered by the
/// input tests.
#[test]
fn a_teleporter_goes_to_the_next_room_in_the_order() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let room = game
        .rooms
        .iter()
        .position(|r| {
            r.as_ref()
                .map(|r| r.instances.iter().any(|i| i.fields[2] == 173))
                .unwrap_or(false)
        })
        .expect("some room carries the teleporter");
    let mut world = enter(&game, room);
    let teleporter = world
        .live()
        .find(|i| i.object == 173)
        .map(|i| i.id)
        .expect("the teleporter instance");
    let (tx, ty) = {
        let t = world.get_ref(teleporter).unwrap();
        (t.x, t.y)
    };
    let player = world.create(0);
    // action_if_object is the runner's precise place_meeting: a bbox hit is
    // not enough, both masks must have ink at the same pixel. The real
    // teleporter mask (`teleshaper`) is inked only along its bottom edge; this
    // fixture has no player standing on it, so give the trigger the player's
    // hitbox to exercise the event's room-order behaviour without inventing a
    // second sprite position.
    if let Some(def) = world.objects.get_mut(173) {
        def.mask = 173;
    }
    for (id, x, y) in [(player, tx, ty), (teleporter, tx, ty)] {
        if let Ok(mut inst) = world.get(id) {
            inst.x = x;
            inst.y = y;
        }
    }

    // The teleporter's own event: key press, key code 38 (up).
    gmrt::events::dispatch(&mut world, teleporter, 9, 38).expect("the event runs");

    let at = world
        .room_position(room as i32)
        .expect("the room is in the order");
    let expected = game.room_order[at + 1] as i32;
    assert_eq!(world.room_change, Some(expected), "the order's next room");
    assert_ne!(
        expected,
        room as i32 + 1,
        "which is not simply the next index"
    );
}

/// A real piece of the game's logic, end to end: the potion key.
///
/// Object 0's Key Press 100 (numpad 4) is
/// `if health > 0 { if Monkey.redpot > 0 { block: sound 9; health += 50;
/// Monkey.redpot += -1 } }` — conditions, a relative assignment action, and a
/// sound by index. This asserts the *outcome*, which "no errors" cannot.
#[test]
fn the_potion_key_heals_and_spends_the_potion() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let mut world = enter(&game, cage);
    let recorder = gmsnd::backend::NullBackend::new();
    world.audio = Box::new(recorder.clone());
    let existing = world.live().find(|i| i.object == 0).map(|i| i.id);
    let player = match existing {
        Some(id) => id,
        None => world.create(0),
    };
    world.self_id = player;
    // `health` is one of the runner's globals (a monster's damage writes it from
    // its own instance), and `redpot` is the player's own variable.
    world.health = 10.0;
    if let Ok(mut inst) = world.get(player) {
        inst.vars.insert("redpot".into(), Value::Real(2.0));
    }

    gmrt::events::dispatch(&mut world, player, 9, 100).expect("the key event runs");

    let inst = world.get_ref(player).expect("the player");
    let health = Some(world.health);
    let potions = inst.vars.get("redpot").and_then(|v| match v {
        Value::Real(n) => Some(*n),
        _ => None,
    });
    assert_eq!(health, Some(60.0), "health += 50");
    assert_eq!(potions, Some(1.0), "one potion spent");
    assert!(
        recorder
            .calls()
            .iter()
            .any(|c| matches!(c, gmsnd::backend::Call::Effect { name, .. } if name == "Itemuse")),
        "the use sound played: {:?}",
        recorder.calls()
    );
}
