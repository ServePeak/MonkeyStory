//! Task 8: a headless scene from the real room data.

use gmdata::fixtures::executable;
use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
use gmrt::world::World;

fn load() -> Option<(mkboot::Game, gmdata::stream::Stream)> {
    let path = executable()?;
    let (game, stream) = mkboot::load(std::path::Path::new(&path)).ok()?;
    Some((game, stream))
}

fn world_from(game: &mkboot::Game, room: &gmdata::room::Room) -> World {
    mkboot::world(game, room).expect("a world")
}

#[test]
fn monkey_cage_builds_a_world_and_runs_ten_frames_deterministically() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let room = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Cage")
        .expect("Monkey Cage");
    let slot = mkboot::room_slot(&game, "Monkey Cage").expect("the cage has a slot");
    assert!(!room.instances.is_empty(), "the room carries instances");
    let w = world_from(&game, room);
    assert_eq!(
        w.current_room,
        Some(slot as i32),
        "the world knows which room it is"
    );
    let real = game.objects.iter().flatten().count();
    assert_eq!(real, 878, "real objects");
    assert_eq!(game.objects.len(), 957, "object slots, gaps included");

    // The scene runs the game's own event trees, so it walks into builtins the
    // runtime has not implemented yet. Those are recorded, not hidden: the
    // assertion is determinism and the exact set of gaps, and each missing name
    // is a to-do with evidence rather than a silent zero.
    let run = || {
        let mut w = world_from(&game, room);
        let created = w.count();
        let mut r = Recording::default();
        let mut missing = std::collections::BTreeSet::new();
        for _ in 0..10 {
            match frame(&mut w, &mut r, &Input::empty(), (room.width, room.height)) {
                Ok(()) => {}
                Err(gmvm::error::Error::Message(m)) if m.contains("is not implemented") => {
                    missing.insert(m.to_string());
                }
                Err(e) => panic!("unexpected frame error: {e}"),
            }
        }
        let dump: Vec<(i32, f64, f64, f64, f64)> = w
            .live()
            .map(|i| (i.id, i.x, i.y, i.hspeed, i.image_index))
            .collect();
        (created, dump, r.instances.clone(), w.clock, missing)
    };
    let (created, dump, order, clock, missing) = run();
    assert!(created > 0, "the scene has instances");
    // The frames stop at the first unimplemented builtin, so the scene's job
    // here is to name that gap rather than to pretend it ran.
    assert!(missing.is_empty(), "gaps remain: {missing:?}");
    assert_eq!(clock, 10, "ten full frames ran");
    let (created2, dump2, order2, clock2, missing2) = run();
    assert_eq!(
        (created, &dump, &order, clock, &missing),
        (created2, &dump2, &order2, clock2, &missing2)
    );
    eprintln!(
        "scene: {} instances, {} frames, {} missing builtins: {:?}",
        created,
        clock,
        missing.len(),
        missing.iter().take(6).collect::<Vec<_>>()
    );
}

/// The whole opening, driven by the game's own code: the title screen's Play
/// button (a click on its instance) asks for the character-creation room, whose
/// Play button enters the cage. Then holding right walks the player.
#[test]
fn the_title_flow_reaches_the_cage_and_the_player_walks() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let first = game.room_order[0] as usize;
    let mut world = enter(&game, first).expect("the title room starts");
    assert_eq!(room_name(&game, first), "Monkey Story");

    // Click the Play button, then let the room change happen.
    let mut r = Recording::default();
    let mut clicks = |world: &mut World, x: f64, y: f64, frames: usize| {
        let mut input = Input {
            mouse_x: x,
            mouse_y: y,
            ..Input::empty()
        };
        for f in 0..frames {
            input.mouse = if (2..6).contains(&f) { vec![0] } else { vec![] };
            if let Some(target) = world.room_change.take() {
                return Some(target);
            }
            frame(world, &mut r, &input, (640, 480)).expect("a frame");
        }
        world.room_change.take()
    };

    let next = clicks(&mut world, 183.0, 302.0, 40).expect("Play asks for a room");
    let slot = next as usize;
    assert_eq!(
        room_name(&game, slot),
        "Inputname",
        "Play leads to character creation"
    );

    let mut world = enter(&game, slot).expect("creation starts");
    // The button's box shrinks to its hover sprite once the cursor enters it
    // (GameMaker's box follows `sprite_index`, and this object has no mask), so
    // the click has to land on the art itself, not on the idle box's corner.
    let next = clicks(&mut world, 277.0, 357.0, 60).expect("creation's Play asks for a room");
    let slot = next as usize;
    let name = room_name(&game, slot).to_string();
    assert_eq!(name, "Monkey Cage", "creation's Play enters the first map");

    // Now the game's own step events move the player with the arrow keys.
    let mut world = enter(&game, slot).expect("the cage starts");
    let id = world.live().find(|i| i.object == 0).expect("the player").id;
    let before = world.get_ref(id).expect("player").x;
    let held = Input {
        keys: vec![39],
        ..Input::empty()
    };
    for _ in 0..30 {
        frame(&mut world, &mut r, &held, (1300, 550)).expect("a frame");
    }
    let after = world.get_ref(id).expect("the player").x;
    assert!(
        after > before + 1.0,
        "holding right walked him: {before} -> {after}"
    );
}

fn enter(game: &mkboot::Game, slot: usize) -> Option<World> {
    let room = game.rooms.get(slot).and_then(|r| r.as_ref())?;
    let mut w = mkboot::world(game, room).ok()?;
    mkboot::start(&mut w, room).ok()?;
    Some(w)
}

fn room_name(game: &mkboot::Game, slot: usize) -> &str {
    game.rooms
        .get(slot)
        .and_then(|r| r.as_ref())
        .map(|r| r.name.as_str())
        .unwrap_or("")
}

/// Typing reaches the game's name-entry code: `keyboard_string` fills, the
/// `namewrite` code copies it into `amount`, and the cursor object carries it
/// as its `name`.
#[test]
fn typing_a_name_reaches_the_creation_room() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let slot = mkboot::room_slot(&game, "Inputname").expect("the creation room");
    let mut world = enter(&game, slot).expect("creation starts");
    let mut r = Recording::default();
    for ch in "Jia".bytes() {
        let typed = Input {
            chars: vec![ch as u32],
            keys: vec![ch.to_ascii_uppercase() as u32],
            ..Input::empty()
        };
        frame(&mut world, &mut r, &typed, (640, 480)).expect("a frame");
    }
    for _ in 0..4 {
        frame(&mut world, &mut r, &Input::empty(), (640, 480)).expect("a frame");
    }
    assert_eq!(world.keyboard_string, "Jia");
    let writer = world
        .live()
        .find(|i| i.vars.contains_key("amount"))
        .expect("namewrite ran");
    assert_eq!(
        writer.vars.get("amount"),
        Some(&gmvm::value::Value::Str("Jia".into())),
        "the code copies keyboard_string into amount"
    );
    // `string(amount)` must copy the string through (table_00551338's string
    // branch). The old numeric-only implementation turned this into "0", so the
    // name was stored but the prompt still displayed zero.
    assert_eq!(
        writer.vars.get("txt"),
        Some(&gmvm::value::Value::Str("Jia".into())),
        "the Draw event's string(amount) keeps the typed name"
    );
    assert!(
        world
            .draw
            .ops
            .iter()
            .any(|op| matches!(op, gmrt::draw::Op::Text { text, .. } if text == "Jia")),
        "and the name is in the draw list, not a placeholder zero"
    );
}

/// Persistent instances cross a room change with their variables: `SCOREKEEP`
/// is the game's own persistent keeper (depth -10, no sprite).
#[test]
fn persistent_instances_cross_rooms() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Cage")
        .expect("cage");
    let mut world = mkboot::world(&game, cage).expect("a world");
    mkboot::start(&mut world, cage).expect("starts");
    let keeper = world
        .live()
        .find(|i| {
            world
                .objects
                .get(i.object)
                .map(|d| d.name == "SCOREKEEP")
                .unwrap_or(false)
        })
        .expect("the cage has SCOREKEEP");
    let keeper_id = keeper.id;
    world
        .get(keeper_id)
        .unwrap()
        .vars
        .insert("kept".into(), gmvm::value::Value::Real(7.0));

    let carried = world.take_persistent();
    assert!(
        carried.iter().any(|i| i.id == keeper_id),
        "SCOREKEEP is persistent"
    );
    assert!(
        !world.get_ref(keeper_id).map(|i| i.alive).unwrap_or(false),
        "and it left the old room"
    );

    let next = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "MonkeyRoad")
        .expect("road");
    let world = mkboot::world_with(&game, next, carried).expect("a world");
    let kept = world.get_ref(keeper_id).expect("the keeper came along");
    assert_eq!(
        kept.vars.get("kept"),
        Some(&gmvm::value::Value::Real(7.0)),
        "with its variables"
    );
    let ids: std::collections::BTreeSet<i32> = world.live().map(|i| i.id).collect();
    assert_eq!(ids.len(), world.count(), "no newborn reused the carried id");
    assert_eq!(
        world.live().filter(|i| i.id == keeper_id).count(),
        1,
        "one keeper, not two"
    );
}

/// A persistent instance keeps its state across a room change: the room-entry
/// Create pass must skip the carried-in instance. `SCOREKEEP`'s Create sets
/// `percentage = 0`; a carried keeper with 50 must still have 50 after
/// `start_with`.
#[test]
fn a_carried_persistent_instance_does_not_rerun_its_create_event() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Cage")
        .expect("cage");
    let mut world = mkboot::world(&game, cage).expect("a world");
    mkboot::start(&mut world, cage).expect("starts");
    let keeper_id = world
        .live()
        .find(|i| {
            world
                .objects
                .get(i.object)
                .map(|d| d.name == "SCOREKEEP")
                .unwrap_or(false)
        })
        .expect("the cage has SCOREKEEP")
        .id;
    world
        .get(keeper_id)
        .unwrap()
        .vars
        .insert("percentage".into(), gmvm::value::Value::Real(50.0));
    let carried = world.take_persistent();
    let road = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "MonkeyRoad")
        .expect("road");
    let mut next = mkboot::world_with(&game, road, carried).expect("a world");
    mkboot::start_with(&mut next, road, false).expect("room entry runs");
    assert_eq!(
        next.get_ref(keeper_id)
            .and_then(|i| i.vars.get("percentage")),
        Some(&gmvm::value::Value::Real(50.0)),
        "the carried keeper's Create must not run again"
    );
}

/// A short play session on the game's own events: walk right, jump, attack and
/// stand still. Anything the runtime cannot do surfaces here as the builtin's
/// name rather than a silent zero.
#[test]
fn a_play_session_runs_clean() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let first = game.room_order[0] as usize;
    let mut world = enter(&game, first).expect("the title room starts");
    let mut r = Recording::default();
    let mut clicks = |world: &mut World, x: f64, y: f64, frames: usize| -> Option<i32> {
        let mut input = Input {
            mouse_x: x,
            mouse_y: y,
            ..Input::empty()
        };
        for f in 0..frames {
            input.mouse = if (2..6).contains(&f) { vec![0] } else { vec![] };
            if let Some(t) = world.room_change.take() {
                return Some(t);
            }
            frame(world, &mut r, &input, (640, 480)).expect("a frame");
        }
        world.room_change.take()
    };
    let slot = clicks(&mut world, 183.0, 302.0, 40).expect("creation") as usize;
    let mut world = enter(&game, slot).expect("creation starts");
    let slot = clicks(&mut world, 277.0, 357.0, 60).expect("the cage") as usize;
    let mut world = enter(&game, slot).expect("the cage starts");
    let id = world.live().find(|i| i.object == 0).expect("the player").id;
    let start = (
        world.get_ref(id).expect("player").x,
        world.get_ref(id).expect("player").y,
    );

    // Walk right for a second, then jump, then hold right again.
    let mut log = Vec::new();
    for f in 0..150 {
        let mut input = Input::empty();
        input.keys.push(39);
        if f % 30 == 20 {
            input.keys.push(32);
        }
        if f == 100 {
            input.keys.clear();
            input.keys.push(37);
        }
        match frame(&mut world, &mut r, &input, (1300, 550)) {
            Ok(()) => {}
            Err(e) => log.push(format!("frame {f}: {e}")),
        }
    }
    assert!(log.is_empty(), "the session hit: {log:?}");
    let end = (
        world.get_ref(id).expect("player").x,
        world.get_ref(id).expect("player").y,
    );
    assert_ne!(start, end, "the player moved: {start:?} -> {end:?}");
}
