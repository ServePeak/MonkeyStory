//! The teleporter plate, through the game's own Key Press event.
//!
//! `TeleportNEXT` has only event 9/38 (Key Press, Up). It asks
//! `action_if_object(Monkey, 0, 0)` at its own position and, when that is true,
//! calls `action_next_room`. The trigger's mask (`teleshaper`) is a 65x136
//! pixel grid whose ink is only rows 122..135: the plate at the bottom of the
//! door. The port used to use the sprite rectangle for the broad phase and add
//! the mask's bbox `top` when indexing pixels, so the plate was never where the
//! mask said it was and the portal never fired.
//!
//! Kills: broad-phasing the sprite rectangle, or subtracting the mask bbox
//! `left/top` from the pixel index. Either one leaves `teleshaper`'s plate
//! unreachable even though the data and the Key Press event are correct.

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;

#[test]
fn standing_on_the_teleporter_plate_and_pressing_up_changes_room() {
    let path = gmdata::fixtures::executable().expect("G1: set MONKEYSTORY_EXE");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("game data");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("Monkey Cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut w = mkboot::booted_world(&game, room).expect("world");
    w.current_room = Some(cage as i32);
    mkboot::start(&mut w, room).expect("start");
    w.audio = Box::new(gmsnd::backend::NullBackend::new());

    let player = w
        .live()
        .find(|i| i.object == 0)
        .map(|i| i.id)
        .expect("Monkey");
    let tele = w
        .live()
        .find(|i| w.objects[i.object].name == "TeleportNEXT")
        .map(|i| i.id)
        .expect("TeleportNEXT");
    let (tx, ty) = w.get_ref(tele).map(|i| (i.x, i.y)).expect("teleporter");
    // The plate's ink begins at mask top 122; the player's hit box begins at
    // its own mask top 12, so this puts the two ink rows on top of each other.
    {
        let mut p = w.get(player).unwrap();
        p.x = tx;
        p.y = ty + 110.0;
        p.vspeed = 0.0;
    }
    assert!(
        w.meeting_at(tele, tx, ty, 0),
        "the player is on the teleporter plate at ({tx}, {})",
        ty + 110.0
    );

    let mut rec = Recording::default();
    let size = (w.room_width, w.room_height);
    let input = Input {
        pressed: vec![38],
        ..Input::empty()
    };
    frame(&mut w, &mut rec, &input, size).expect("frame");
    assert!(
        w.room_change.is_some(),
        "Up on the plate ran action_next_room (room_change {:?})",
        w.room_change
    );
    assert_ne!(
        w.room_change,
        Some(cage as i32),
        "and it left the Monkey Cage"
    );
}

/// The room the plate asks for is a real, different room, and entering it does
/// not bounce straight back. The old failure report ("the portal teleports to
/// the same map") is killed by checking the destination's name and the target
/// world's `current_room`, not just that `room_change` differs from the source.
#[test]
fn the_portal_enters_the_next_room_not_the_same_one() {
    let path = gmdata::fixtures::executable().expect("G1: set MONKEYSTORY_EXE");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("game data");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("Monkey Cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut w = mkboot::booted_world(&game, room).expect("world");
    w.current_room = Some(cage as i32);
    mkboot::start(&mut w, room).expect("start");
    w.audio = Box::new(gmsnd::backend::NullBackend::new());

    let player = w
        .live()
        .find(|i| i.object == 0)
        .map(|i| i.id)
        .expect("Monkey");
    let tele = w
        .live()
        .find(|i| w.objects[i.object].name == "TeleportNEXT")
        .map(|i| i.id)
        .expect("TeleportNEXT");
    let (tx, ty) = w.get_ref(tele).map(|i| (i.x, i.y)).expect("teleporter");
    {
        let mut p = w.get(player).unwrap();
        p.x = tx;
        p.y = ty + 110.0;
        p.vspeed = 0.0;
    }
    let mut rec = Recording::default();
    let source_size = (w.room_width, w.room_height);
    frame(
        &mut w,
        &mut rec,
        &Input {
            pressed: vec![38],
            ..Input::empty()
        },
        source_size,
    )
    .expect("the teleporter frame");
    let target = w.room_change.expect("the plate asked for a room") as usize;
    let target_room = game.rooms[target].as_ref().expect("the target room");
    assert_eq!(
        target_room.name, "Monkey Cage 2",
        "the room order's next room"
    );
    assert_ne!(target, cage, "and it is not the source slot");

    let _ = mkboot::end_room(&mut w, false);
    let carried = w.take_persistent();
    let mut next = mkboot::world_with(&game, target_room, carried).expect("destination world");
    next.current_room = Some(target as i32);
    mkboot::start_with(&mut next, target_room, false).expect("destination start");
    assert_eq!(
        next.current_room,
        Some(target as i32),
        "the new world knows its room"
    );

    // Standing still in the destination must not warp again: the plate is a
    // Key Press on Up, not a room-start/step trigger.
    let destination_size = (next.room_width, next.room_height);
    for _ in 0..60 {
        frame(&mut next, &mut rec, &Input::empty(), destination_size).expect("destination frame");
    }
    // The destination's spawners have released real enemies, and they are
    // moving rather than frozen against the ledge the teleporter drops onto.
    let enemies: Vec<&gmrt::instance::Instance> = next
        .live()
        .filter(|i| {
            let n = &next.objects[i.object].name;
            n.starts_with("NUB") || n == "Nubv2"
        })
        .collect();
    assert!(!enemies.is_empty(), "the destination spawned enemies");
    assert!(
        enemies.iter().any(|i| i.speed() > 0.0),
        "at least one enemy is moving, not stuck on the platform edge"
    );
    assert_eq!(
        next.current_room,
        Some(target as i32),
        "still in the destination room"
    );
    assert!(next.room_change.is_none(), "and no warp was requested");
}

/// The room entry clears the runner's key table (`FUN_0053dcf8` ->
/// `FUN_00513eb8`). The window still reports the Up that entered the portal as
/// physically down, but the destination must not see it held or pressed until
/// it is released and pressed again; a derived press would fire the return
/// portal that sits where the player arrives.
#[test]
fn the_key_that_entered_the_portal_is_not_held_after_the_room_change() {
    let path = gmdata::fixtures::executable().expect("G1: set MONKEYSTORY_EXE");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("game data");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("Monkey Cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut w = mkboot::booted_world(&game, room).expect("world");
    w.current_room = Some(cage as i32);
    mkboot::start(&mut w, room).expect("start");
    let player = w
        .live()
        .find(|i| i.object == 0)
        .map(|i| i.id)
        .expect("Monkey");
    let tele = w
        .live()
        .find(|i| w.objects[i.object].name == "TeleportNEXT")
        .map(|i| i.id)
        .expect("TeleportNEXT");
    let (tx, ty) = w.get_ref(tele).map(|i| (i.x, i.y)).expect("teleporter");
    {
        let mut p = w.get(player).unwrap();
        p.x = tx;
        p.y = ty + 110.0;
        p.vspeed = 0.0;
    }
    let mut rec = Recording::default();
    let size = (w.room_width, w.room_height);
    let enter = Input {
        keys: vec![38],
        pressed: vec![38],
        ..Input::empty()
    };
    frame(&mut w, &mut rec, &enter, size).expect("enter the portal");
    let target = w.room_change.expect("a destination") as usize;
    let _ = mkboot::end_room(&mut w, false);
    let carried = w.take_persistent();
    let target_room = game.rooms[target].as_ref().expect("the target room");
    let mut next = mkboot::world_with(&game, target_room, carried).expect("destination");
    next.current_room = Some(target as i32);
    mkboot::start_with(&mut next, target_room, false).expect("destination start");

    // The window reports the key as physically held on every destination
    // frame, as it did on the portal frame. The room entry cleared the
    // runner's table, so the handover records that outgoing held state and
    // none of these frames may see it held or pressed.
    let held = Input {
        keys: vec![38],
        ..Input::empty()
    };
    next.stale_held_input(&held);
    let next_size = (next.room_width, next.room_height);
    for _ in 0..8 {
        frame(&mut next, &mut rec, &held, next_size).expect("destination frame");
    }
    assert!(
        !next.key_held(38),
        "the entry key is not held in the new room"
    );
    assert!(!next.key_pressed(38), "and it is not a fresh press");
    assert!(
        next.room_change.is_none(),
        "the held Up did not press the return portal"
    );

    // One more entry by the player, after releasing and pressing Up again, is a
    // real edge and must still return: the room-entry reset must not swallow
    // it.
    frame(&mut next, &mut rec, &Input::empty(), next_size).expect("key released");
    frame(&mut next, &mut rec, &enter, next_size).expect("a real new Up press");
    assert!(
        next.room_change.is_some(),
        "a fresh Up press still uses the portal"
    );
}

/// A carried persistent instance replaces the room's own record of the same
/// object. Returning to the cage must leave one Monkey, not the carried one
/// plus the room's fresh copy.
#[test]
fn a_carried_player_does_not_duplicate_the_rooms_own_monkey() {
    let path = gmdata::fixtures::executable().expect("G1: set MONKEYSTORY_EXE");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("game data");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("Monkey Cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut source = mkboot::booted_world(&game, room).expect("world");
    source.current_room = Some(cage as i32);
    mkboot::start(&mut source, room).expect("start");
    let player = source
        .live()
        .find(|i| i.object == 0)
        .map(|i| i.id)
        .expect("Monkey");
    let carried = source
        .live()
        .find(|i| i.id == player)
        .cloned()
        .expect("the carried instance");

    let next = mkboot::world_with(&game, room, vec![carried]).expect("the room again");
    let monkeys: Vec<_> = next.live().filter(|i| i.object == 0).collect();
    assert_eq!(monkeys.len(), 1, "one persistent player, not a duplicate");
    assert_eq!(monkeys[0].id, player, "and it is the carried instance");
}
