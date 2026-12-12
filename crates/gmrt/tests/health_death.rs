//! Reaching zero health must run the game's No More Health event.
//!
//! `table_0054d460` stores the new health and, only when a positive value
//! crosses to `<= 0`, dispatches Other (7,9) to every live instance. Monkey's
//! own 7/9 is the death chain: it moves him out and requests room 51. The port
//! updated the global but never dispatched, so the player could sit at 0 HP
//! in the room indefinitely.
//!
//! Kills: an `action_set_health` that only writes `world.health`.

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
use gmvm::host::{Host, Who};
use gmvm::value::Value;

#[test]
fn health_reaching_zero_dispatches_no_more_health() {
    let path = gmdata::fixtures::executable().expect("G1: set MONKEYSTORY_EXE");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("game data");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("Monkey Cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("start");
    let mut rec = Recording::default();
    let size = (world.room_width, world.room_height);

    let monkey = world
        .live()
        .find(|i| i.object == 0)
        .map(|i| i.id)
        .expect("the cage has the Monkey");
    world.self_id = monkey;
    world.health = 10.0;
    world.room_change = None;

    // The same shape as a monster's damage action: relative, negative.
    world.action_relative = true;
    gmrt::builtins::call(&mut world, "action_set_health", &[Value::Real(-10.0)])
        .expect("the damage action runs");
    assert_eq!(world.health, 0.0, "health reaches zero");
    assert_eq!(
        world.room_change,
        Some(51),
        "Monkey's own 7/9 death chain requested the death room"
    );

    // The room change is the frame boundary: it does not need another event.
    frame(&mut world, &mut rec, &Input::empty(), size).expect("the frame after the death request");
}

/// A bare GML assignment to `health` also runs the runner's variable setter
/// (`orphan_00520ad0`), not just `action_set_health`. The setter dispatches
/// No More Health (7,9) when a positive value crosses to `<= 0`; the port
/// wrote the global directly, so `health = 0` skipped Monkey's death chain.
#[test]
fn a_bare_health_write_to_zero_dispatches_no_more_health() {
    let path = gmdata::fixtures::executable().expect("G1: set MONKEYSTORY_EXE");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("game data");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("Monkey Cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("start");
    let monkey = world
        .live()
        .find(|i| i.object == 0)
        .map(|i| i.id)
        .expect("the cage has the Monkey");
    world.self_id = monkey;
    world.health = 10.0;
    world.room_change = None;

    world
        .instance_set(Who::Self_, "health", None, Value::Real(0.0))
        .expect("the assignment runs");
    assert_eq!(world.health, 0.0, "the assignment wrote the global");
    assert_eq!(
        world.room_change,
        Some(51),
        "Monkey's own 7/9 death chain requested the death room"
    );

    // The runner's setter fires only on the crossing: a write while health is
    // already zero must not dispatch the event a second time.
    world.room_change = None;
    world
        .instance_set(Who::Self_, "health", None, Value::Real(-5.0))
        .expect("the second assignment runs");
    assert_eq!(world.room_change, None, "no second No More Health event");
}

/// `lives = 0` from a positive count is the other variable-setter dispatch
/// (`FUN_00520a3c` -> No More Lives 7,6). Monkey's own 7/6 event moves him,
/// so a direct write that skips the setter leaves the body in place.
#[test]
fn a_bare_lives_write_to_zero_dispatches_no_more_lives() {
    let path = gmdata::fixtures::executable().expect("G1: set MONKEYSTORY_EXE");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("game data");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("Monkey Cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("start");
    let monkey = world
        .live()
        .find(|i| i.object == 0)
        .map(|i| i.id)
        .expect("the cage has the Monkey");
    world.self_id = monkey;
    world.lives = 1.0;
    world.room_change = None;
    let before = {
        let inst = world.get(monkey).expect("the Monkey");
        (inst.x, inst.y)
    };

    world
        .instance_set(Who::Self_, "lives", None, Value::Real(0.0))
        .expect("the assignment runs");
    assert_eq!(world.lives, 0.0, "the assignment wrote the global");
    let after = {
        let inst = world.get(monkey).expect("the Monkey survives the event");
        (inst.x, inst.y)
    };
    assert_ne!(
        after, before,
        "Monkey's own 7/6 No More Lives event moved him"
    );

    // The runner's setter fires only when the old count was positive; a write
    // from zero to negative must not run the event again.
    world.lives = 0.0;
    if let Some(inst) = world.instances.iter_mut().find(|i| i.id == monkey) {
        inst.x = 100.0;
        inst.y = 100.0;
    }
    world
        .instance_set(Who::Self_, "lives", None, Value::Real(-1.0))
        .expect("the second assignment runs");
    let unchanged = world.get(monkey).expect("the Monkey");
    assert_eq!(
        (unchanged.x, unchanged.y),
        (100.0, 100.0),
        "no second No More Lives event"
    );
}
