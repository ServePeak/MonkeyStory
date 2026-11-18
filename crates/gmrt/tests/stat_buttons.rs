//! Stat buttons when the player has no ability points.
//!
//! The Stats window's Step creates its eight stat buttons when their object is
//! absent, and each button's Step kills itself when `AP < 1`. The runner walks
//! objects in order and reads each object's instance list at that object's
//! turn, so the buttons created by `Stats` (object 53) are reached later in the
//! same Step phase by their own objects (56..63), see `AP = 0`, and die before
//! the Draw phase. They therefore stay hidden — not flashing on alternate
//! frames.
//!
//! Kills: snapshotting all instance ids before the Step phase. With a snapshot,
//! the newly created buttons miss that frame's Step, survive to Draw, and then
//! alternate visible/hidden every frame as `Stats` recreates what the previous
//! frame's buttons killed.

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;

#[test]
fn stat_buttons_do_not_flash_when_ability_points_are_zero() {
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

    // S opens Stats (object 0 Key Press 83 schedules Alarm 6).
    let mut rec = Recording::default();
    let size = (world.room_width, world.room_height);
    frame(&mut world, &mut rec, &Input { pressed: vec![83], ..Input::empty() }, size).expect("open stats");
    for _ in 0..4 {
        frame(&mut world, &mut rec, &Input::empty(), size).expect("Stats' alarm");
    }
    assert!(world.live().any(|i| world.objects[i.object].name == "Stats"), "Stats opened");

    let monkey = world.live().find(|i| i.object == 0).map(|i| i.id).expect("Monkey");
    // REPRESSION1ST's own Alarm 0 has already set AP = 0 for a new character.
    assert_eq!(
        world.get_ref(monkey).and_then(|i| i.vars.get("AP")),
        Some(&gmvm::value::Value::Real(0.0)),
        "a new character has no ability points"
    );

    let button_objects: Vec<usize> = world
        .objects
        .iter()
        .enumerate()
        .filter(|(_, o)| o.name == "avoidup")
        .map(|(i, _)| i)
        .collect();
    assert_eq!(button_objects.len(), 1, "the stat-button object exists");

    for f in 0..12 {
        frame(&mut world, &mut rec, &Input::empty(), size).expect("a frame");
        for object in &button_objects {
            assert!(
                !world.live().any(|i| i.object == *object),
                "frame {f}: the AP-gated button is not left alive at Draw time"
            );
        }
    }
}
