//! The game-flow click-through, driven by the game's own records:
//! the title's Button (21) at (160,272) — Left Pressed sets an alarm
//! for 15 steps; the alarm (2/0) runs action_another_room to room 19.
//! This test clicks the button, follows the room change, and reports
//! what room 19 contains (the next link in the menu chain).

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;

#[test]
fn click_button_and_follow_room_change() {
    let Some(exe) = gmdata::fixtures::executable() else { return };
    let Ok((game, _stream)) = mkboot::load(&exe) else { return };
    let slot = *game.room_order.first().expect("room order") as usize;
    let Some(room) = game.rooms.get(slot).and_then(|r| r.as_ref()) else { return };
    let Ok(mut world) = mkboot::world(&game, room) else { return };
    mkboot::game_start(&mut world).expect("game start");

    let start_room = (world.current_room.unwrap_or(0));
    let mut max_frame = 0;
    for f in 0..60u32 {
        let mut input = Input::empty();
        // The Button (21) at (160,272), sprite 96 = 32x32: the click at
        // (190,295) is inside its bbox. Press on frames 10-13.
        if (10..14).contains(&f) {
            input.mouse_x = 190.0;
            input.mouse_y = 295.0;
            input.mouse.push(0);
            if f == 10 {
                input.mouse_pressed.push(0);
            }
        }
        let mut r = Recording::default();
        let _ = frame(&mut world, &mut r, &input, (640, 480));
        max_frame = f;
        // The room change is the caller's job (main.rs's handover:
        // end_room, carry the persistents, rebuild into the target).
        if let Some(target) = world.room_change.take() {
            eprintln!("room change requested at frame {f}: -> {target}");
            let target = target.max(0) as usize;
            let _ = mkboot::end_room(&mut world);
            let carried = world.take_persistent();
            let (lives, score, health) = (world.lives, world.score, world.health);
            if let Some(next_room) = game.rooms.get(target).and_then(|r| r.as_ref()) {
                if let Ok(mut next) = mkboot::world_with(&game, next_room, carried) {
                    next.lives = lives;
                    next.score = score;
                    next.health = health;
                    world = next;
                    eprintln!("now in room {target}: {}", game.rooms[target].as_ref().map(|r| r.name.clone()).unwrap_or_default());
                }
            }
        }
        if (world.current_room.unwrap_or(0)) != start_room {
            eprintln!(
                "room changed at frame {f}: {} -> {}",
                start_room,
                world.current_room.unwrap_or(0)
            );
            break;
        }
    }
    let now = world.current_room.unwrap_or(0);
    if now == start_room {
        eprintln!("note: current_room not updated by handover; continuing in the new room");
    }
    // What does the new room hold, and what do its buttons do?
    // Room 19 = InputName: the game's own flow types a name, then
    // confirms. Feed the name's characters and the enter key, and keep
    // clicking any clickable instance between frames.
    let mut clicked = false;
    let name: Vec<u32> = "MONKEY".chars().map(|c| c as u32).collect();
    for f in 60..200u32 {
        let mut input = Input::empty();
        // Type one character every few frames, then enter.
        let fi = f - 60;
        if fi < (name.len() as u32) * 4 {
            let idx = (fi / 4) as usize;
            if fi % 4 == 0 {
                let ch = name[idx];
                input.chars.push(ch);
                input.keys.push(ch);
                input.pressed.push(ch);
            }
        } else if fi < (name.len() as u32) * 4 + 8 {
            input.keys.push(13);
            input.pressed.push(13);
        }
        // Probe clicks at the clickable instances between the typing.
        if fi > (name.len() as u32) * 4 + 8 && (f % 6) < 3 {
            let target = world.instances.iter().find_map(|i| {
                let has_press = game
                    .objects
                    .get(i.object)
                    .and_then(|ro| ro.as_ref())
                    .map(|ro| ro.events.iter().any(|e| e.group == 6 && e.kind == 4))
                    .unwrap_or(false);
                if has_press {
                    Some((i.id, i.x, i.y))
                } else {
                    None
                }
            });
            if let Some((id, x, y)) = target {
                input.mouse_x = x;
                input.mouse_y = y;
                input.mouse.push(0);
                if f % 6 == 0 {
                    input.mouse_pressed.push(0);
                }
            }
        }
        let mut r = Recording::default();
        let _ = frame(&mut world, &mut r, &input, (640, 480));
        if let Some(next_target) = world.room_change.take() {
            eprintln!("room change at frame {f}: -> {next_target}");
            let t = next_target.max(0) as usize;
            let _ = mkboot::end_room(&mut world);
            let carried = world.take_persistent();
            let (lives, score, health) = (world.lives, world.score, world.health);
            if let Some(nr) = game.rooms.get(t).and_then(|r| r.as_ref()) {
                if let Ok(mut next) = mkboot::world_with(&game, nr, carried) {
                    next.lives = lives;
                    next.score = score;
                    next.health = health;
                    world = next;
                    eprintln!("now in room {}: {:?}", t,
                        game.rooms[t].as_ref().map(|r| r.name.clone()).unwrap_or_default());
                }
            }
            clicked = true;
            break;
        }
    }
    let _ = clicked;
    // Report where we are and whether MPUp is live now.
    // Diagnostic: what does room 19 hold, and which events do its
    // objects' records declare?
    for i in &world.instances {
        if let Some(Some(ro)) = game.objects.get(i.object) {
            let evs: Vec<String> = ro
                .events
                .iter()
                .map(|e| format!("{}/{}", e.group, e.kind))
                .collect();
            eprintln!(
                "inst {} '{}' at ({},{}): events {:?}",
                i.id,
                world.objects.get(i.object).map(|o| o.name.clone()).unwrap_or_default(),
                i.x, i.y, evs
            );
        }
    }
    let mpup_obj = world.objects.iter().position(|o| o.name == "MPUp");
    let live = mpup_obj
        .map(|slot| world.instances.iter().filter(|i| i.object == slot).count())
        .unwrap_or(0);
    eprintln!(
        "final room {:?}: MPUp instances live = {}",
        world.current_room.map(|r| game.rooms[r as usize].as_ref().map(|r| r.name.clone()).unwrap_or_default()),
        live
    );
}
