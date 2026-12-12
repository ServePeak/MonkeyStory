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
    frame(
        &mut world,
        &mut rec,
        &Input {
            pressed: vec![83],
            ..Input::empty()
        },
        size,
    )
    .expect("open stats");
    for _ in 0..4 {
        frame(&mut world, &mut rec, &Input::empty(), size).expect("Stats' alarm");
    }
    assert!(
        world
            .live()
            .any(|i| world.objects[i.object].name == "Stats"),
        "Stats opened"
    );

    let monkey = world
        .live()
        .find(|i| i.object == 0)
        .map(|i| i.id)
        .expect("Monkey");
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

/// The stat drawer must already be on the window the first frame the window is
/// visible. `Stats` moves itself in End Step from its drag handle, after the
/// drawer's Step copied the old root position; without a settle pass the
/// numbers are drawn for one frame at the mouse-spawn point, then snap to the
/// window — the reported "stat numbers flash in from another spot".
///
/// Kills: running the children's Step before the root's End Step and then
/// drawing immediately, with no carry for the root's move.
#[test]
fn the_stat_numbers_are_on_the_window_on_its_first_frame() {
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

    // Open Stats at a point other than its fixed view position, so a one-frame
    // lag is visible rather than hidden by the two positions coinciding.
    frame(
        &mut world,
        &mut rec,
        &Input {
            pressed: vec![83],
            mouse_x: 230.0,
            mouse_y: 170.0,
            ..Input::empty()
        },
        size,
    )
    .expect("open stats");
    let mut checked = None;
    for f in 0..8 {
        frame(&mut world, &mut rec, &Input::empty(), size).expect("a frame");
        let stats = world
            .live()
            .find(|i| world.objects[i.object].name == "Stats")
            .map(|i| (i.id, i.x, i.y));
        let Some((sid, sx, sy)) = stats else { continue };
        let drawer = world
            .live()
            .find(|i| world.objects[i.object].name == "stat drawer")
            .map(|i| (i.x, i.y))
            .expect("the stat drawer was created with Stats");
        assert_eq!(
            drawer,
            (sx, sy),
            "frame {f}: the drawer is on Stats #{sid} from its first drawn frame"
        );
        let close = world
            .live()
            .find(|i| world.objects[i.object].name == "closestats")
            .map(|i| (i.x, i.y))
            .expect("the close button was created with Stats");
        assert_eq!(
            close,
            (sx + 156.0, sy + 6.0),
            "frame {f}: the close button is on Stats too"
        );
        checked = Some(f);
        break;
    }
    assert!(checked.is_some(), "Stats appeared");
}

/// The Stats window follows its invisible drag handle (object 873,
/// `statsbarthi`). `visible` is a drawing flag in the runner, not a hit-test
/// flag; filtering invisible instances out of the mouse hit list left the
/// window locked at its initial view position.
#[test]
fn dragging_the_stats_handle_moves_the_window() {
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
    frame(
        &mut world,
        &mut rec,
        &Input {
            pressed: vec![83],
            ..Input::empty()
        },
        size,
    )
    .expect("open stats");
    for _ in 0..5 {
        frame(&mut world, &mut rec, &Input::empty(), size).expect("Stats' alarm");
    }
    let handle = world
        .live()
        .find(|i| world.objects[i.object].name == "statsbarthi")
        .map(|i| (i.x, i.y))
        .expect("the invisible drag handle");
    let start = world
        .live()
        .find(|i| world.objects[i.object].name == "Stats")
        .map(|i| (i.x, i.y))
        .expect("Stats opened");
    let (bx, by) = (handle.0 + 20.0, handle.1 + 10.0);
    let press = Input {
        mouse_x: bx,
        mouse_y: by,
        mouse: vec![0],
        mouse_pressed: vec![0],
        ..Input::empty()
    };
    frame(&mut world, &mut rec, &press, size).expect("press the handle");
    for k in 1..=5 {
        let input = Input {
            mouse_x: bx + 10.0 * k as f64,
            mouse_y: by + 4.0 * k as f64,
            mouse: vec![0],
            ..Input::empty()
        };
        frame(&mut world, &mut rec, &input, size).expect("drag");
    }
    let moved = world
        .live()
        .find(|i| world.objects[i.object].name == "Stats")
        .map(|i| (i.x, i.y))
        .expect("Stats still open");
    assert_eq!(
        moved,
        (bx + 50.0, by + 20.0),
        "Stats follows the mouse pointer"
    );
    assert_ne!(moved, start, "it moved away from its initial position");
}

/// Stats is created by Monkey's Alarm 6 at `mouse_x, mouse_y`, like the
/// Inventory and skill tables. Its handle used to jump it back to the fixed
/// 200,200 default on the next Step, so it always appeared in the same place.
#[test]
fn the_stats_window_opens_where_the_mouse_is() {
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
    let size = (world.room_width, world.room_height);
    let mouse = |pressed: Vec<u32>| Input {
        mouse_x: 320.0,
        mouse_y: 240.0,
        pressed,
        ..Input::empty()
    };
    let mut rec = Recording::default();
    frame(&mut world, &mut rec, &mouse(vec![83]), size).expect("open stats");
    for _ in 0..4 {
        frame(&mut world, &mut rec, &mouse(vec![]), size).expect("Stats' alarm");
    }
    let stats = world
        .live()
        .find(|i| world.objects[i.object].name == "Stats")
        .map(|i| (i.x, i.y))
        .expect("Stats opened");
    let view = world
        .views
        .list
        .first()
        .map(|v| (v.xview as f64, v.yview as f64))
        .unwrap_or((0.0, 0.0));
    assert_eq!(stats, (320.0, 240.0), "Stats opens under the mouse");
    // The handle remembers the view-relative spawn, not the old 200,200.
    let monkey = world.live().find(|i| i.object == 0).expect("Monkey");
    assert_eq!(
        monkey.vars.get("xper"),
        Some(&gmvm::value::Value::Real(320.0 - view.0))
    );
    assert_eq!(
        monkey.vars.get("yper"),
        Some(&gmvm::value::Value::Real(240.0 - view.1))
    );
}
