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
