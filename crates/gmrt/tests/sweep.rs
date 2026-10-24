//! Every room, started and stepped with input.
//!
//! The scene tests check the game's opening and the action tests check the
//! actions one at a time. This is the wide probe: it starts each of the game's
//! rooms and drives it with a rotating input script, so the events that only
//! fire in a later map — the teleporters, the monsters, the shops — are
//! exercised too. Any behaviour the runtime cannot do shows up here by name.

use gmdata::fixtures::executable;
use gmrt::frame::{frame, Input};
use gmrt::render::Recording;

fn load() -> Option<(mkboot::Game, gmdata::stream::Stream)> {
    let path = executable()?;
    let (game, stream) = mkboot::load(std::path::Path::new(&path)).ok()?;
    Some((game, stream))
}

/// A rotating script: walk each way, then press the keys the game binds.
fn script(frame: usize) -> Input {
    const KEYS: [u32; 8] = [37, 39, 38, 40, 32, 90, 88, 13];
    let key = KEYS[(frame / 4) % KEYS.len()];
    let held = if frame % 8 < 6 { vec![key] } else { vec![] };
    let pressed = if frame % 4 == 0 { vec![key] } else { vec![] };
    let button = if frame % 7 == 0 { vec![0] } else { vec![] };
    Input {
        keys: held,
        pressed,
        mouse: button.clone(),
        mouse_pressed: button,
        mouse_x: 200.0 + (frame % 5) as f64 * 30.0,
        mouse_y: 150.0 + (frame % 3) as f64 * 40.0,
        ..Input::empty()
    }
}

/// How many frames each room runs. A room takes about a fifth of a second per
/// frame, so the default stays modest and the long probe is an environment
/// variable away: `MONKEYSTORY_SWEEP_FRAMES=60`.
fn frames_per_room() -> usize {
    std::env::var("MONKEYSTORY_SWEEP_FRAMES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(6)
}

#[test]
fn every_room_runs_the_scripted_input() {
    let Some((game, _stream)) = load() else { return };
    let frames = frames_per_room();
    let mut failures: Vec<(String, String)> = Vec::new();
    let mut rooms = 0;
    let mut warped = 0;
    for (slot, room) in game.rooms.iter().enumerate() {
        let Some(room) = room else { continue };
        let mut world = mkboot::world(&game, room).expect("a world");
        world.current_room = Some(slot as i32);
        // The loader's order for a room: Create events, the room's creation
        // code, then Room Start.
        mkboot::start(&mut world, room).expect("the room starts");
        let mut recording = Recording::default();
        for f in 0..frames {
            match frame(&mut world, &mut recording, &script(f), (room.width, room.height)) {
                Ok(()) => {}
                Err(e) => {
                    failures.push((format!("{slot} ({}) frame {f}", room.name), e.to_string()));
                    break;
                }
            }
            // The probe is per room: a warp asked for mid-run is noted and
            // cleared rather than followed, because the frame after it belongs
            // to the next room's own probe.
            if world.room_change.take().is_some() {
                warped += 1;
            }
        }
        rooms += 1;
    }
    assert!(rooms > 70, "the game's rooms were probed: {rooms}");
    assert!(failures.is_empty(), "rooms with a missing behaviour: {failures:#?}");
    eprintln!("sweep: {rooms} rooms, {frames} frames each, {warped} warps asked for");
}

/// The same probe with the *room start* events only: proves every room's create
/// code and instance construction runs, independent of input.
#[test]
fn every_room_starts() {
    let Some((game, _stream)) = load() else { return };
    let mut failures: Vec<String> = Vec::new();
    let mut rooms = 0;
    for (slot, room) in game.rooms.iter().enumerate() {
        let Some(room) = room else { continue };
        match mkboot::world(&game, room) {
            Ok(mut world) => {
                world.current_room = Some(slot as i32);
                if let Err(e) = mkboot::start(&mut world, room) {
                    failures.push(format!("{slot} ({}): {e}", room.name));
                    rooms += 1;
                    continue;
                }
                let mut recording = Recording::default();
                if let Err(e) = frame(&mut world, &mut recording, &Input::empty(), (room.width, room.height)) {
                    failures.push(format!("{slot} ({}): {e}", room.name));
                }
            }
            Err(e) => failures.push(format!("{slot} ({}): {e}", room.name)),
        }
        rooms += 1;
    }
    assert_eq!(rooms, 78, "the game's rooms");
    assert!(failures.is_empty(), "rooms that do not start: {failures:#?}");
}

/// Every key event the game binds, dispatched in every room.
///
/// A room's commands live in Key Press events (the teleporters, the menus, the
/// skill keys), so this walks the whole keyboard through all 78 rooms without
/// waiting for frames: 36 keys against 78 rooms is what a long play session
/// would reach, in a few seconds.
#[test]
fn every_room_runs_every_bound_key() {
    let Some((game, _stream)) = load() else { return };
    // The bound (family, key) pairs, from the objects' own event lists.
    let mut bound: std::collections::BTreeSet<(u32, i32)> = Default::default();
    for o in game.objects.iter().flatten() {
        for e in &o.events {
            if matches!(e.group, 5 | 9 | 10) {
                bound.insert((e.group, e.kind));
            }
        }
    }
    assert!(bound.len() > 30, "the game binds a keyboard: {}", bound.len());

    let mut failures: Vec<String> = Vec::new();
    let mut dispatched = 0;
    for (slot, room) in game.rooms.iter().enumerate() {
        let Some(room) = room else { continue };
        let mut world = mkboot::world(&game, room).expect("a world");
        world.current_room = Some(slot as i32);
        if let Err(e) = mkboot::start(&mut world, room) {
            failures.push(format!("{slot} ({}): start: {e}", room.name));
            continue;
        }
        for (group, key) in &bound {
            let ids: Vec<i32> = world.live().map(|i| i.id).collect();
            for id in ids {
                if let Err(e) = world.dispatch_event(id, *group, *key as u32) {
                    failures.push(format!("{slot} ({}): key {key} family {group}: {e}", room.name));
                    break;
                }
                dispatched += 1;
            }
            // A key handler may have asked for a room change or ended the game;
            // the probe keeps going with what is left of the room.
            world.room_change = None;
            world.quit = false;
        }
    }
    assert!(failures.is_empty(), "keys with a missing behaviour: {failures:#?}");
    eprintln!("key probe: {dispatched} event dispatches");
}

/// How many views the rooms actually use.
///
/// The front end draws through the first view; GameMaker would draw through
/// every visible one, each into its own port. If a room enabled two, the port
/// would be missing a picture, so the assumption is asserted rather than
/// assumed: the data has to keep it true.
#[test]
fn no_room_draws_through_more_than_one_view() {
    let Some((game, _stream)) = load() else { return };
    let mut multi: Vec<String> = Vec::new();
    let mut enabled = 0;
    for (slot, room) in game.rooms.iter().enumerate() {
        let Some(room) = room else { continue };
        let visible = room.views.iter().filter(|v| v.visible).count();
        if visible > 1 {
            multi.push(format!("{slot} ({}) has {visible} visible views", room.name));
        }
        if visible == 1 {
            enabled += 1;
        }
    }
    assert!(multi.is_empty(), "rooms the front end would half-draw: {multi:?}");
    assert!(enabled > 50, "rooms that do draw through a view: {enabled}");
}
