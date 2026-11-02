//! Throwaway probe: the fresh-game path — boot the title, click PLAY
//! (Button 21 at (160,272)), follow every room change, answer the prompts,
//! and dump each room's objects/instances plus the Monkey's stat variables.

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;

fn main_state(world: &gmrt::world::World) -> String {
    let mut parts = vec![];
    let monkey = world.live().find(|i| {
        world
            .objects
            .get(i.object)
            .map(|o| o.name == "Monkey")
            .unwrap_or(false)
    });
    if let Some(m) = monkey {
        for v in [
            "health", "score", "maxhp", "basemaxhp", "MAXMP", "MP", "fakehp", "fakemp",
            "LEVEL", "levelcp", "exp",
        ] {
            if let Some(x) = m.vars.get(v) {
                parts.push(format!("{}={:?}", v, x));
            }
        }
        parts.push(format!("health_field={}", world.health));
        parts.push(format!("score_field={}", world.score));
    } else {
        parts.push("no Monkey".into());
    }
    parts.join(" ")
}

#[test]
fn probe_the_fresh_flow() {
    let path = gmdata::fixtures::executable().expect("the real exe is present");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("the game loads");
    let mut world = {
        let room = game.rooms[game.room_order[0] as usize].as_ref().expect("title");
        let mut w = mkboot::world(&game, room).expect("world");
        w.current_room = Some(game.room_order[0] as i32);
        w
    };
    let host = gmrt::message::ScriptedHost::new(vec![1, 1, 1, 1, 1, 1, 1, 1]);
    world.messages = Box::new(host.clone());
    let names: Vec<String> = world
        .instances
        .iter()
        .map(|i| format!("{}={}", i.object, world.objects.get(i.object).map(|o| o.name.clone()).unwrap_or_default()))
        .collect();
    eprintln!("TITLE OBJECTS: {names:?}");
    let dir = std::env::temp_dir().join("monkeystory-probe");
    let _ = std::fs::create_dir_all(&dir);
    world.audio_dir = dir;

    let mut visited: Vec<String> = vec![];
    let mut clicked_rooms: Vec<i32> = vec![];
    for f in 0..600u32 {
        let mut input = Input::empty();
        // Press Enter periodically: name/menu screens advance on vk_enter.
        if f % 25 == 5 {
            input.keys.push(13);
            input.pressed.push(13);
        }
        // Also type a name's first letters once.
        if f == 12 || f == 14 {
            input.chars.push('o' as u32);
        }
        // Click once per room: find a button-ish instance with a Left Pressed
        // event and click its center.
        if f % 30 == 10 && !clicked_rooms.contains(&world.current_room.unwrap_or(-1)) {
            clicked_rooms.push(world.current_room.unwrap_or(-1));
            if let Some(btn) = world.instances.iter().find(|i| {
                world
                    .objects
                    .get(i.object)
                    .map(|o| o.name.to_lowercase().contains("button") || o.name == "Load")
                    .unwrap_or(false)
            }) {
                eprintln!(
                    "f={f} room={} clicking {} at ({},{})",
                    world.current_room.unwrap_or(-1),
                    world.objects.get(btn.object).map(|o| o.name.clone()).unwrap_or_default(),
                    btn.x,
                    btn.y
                );
                input.mouse_x = btn.x + 2.0;
                input.mouse_y = btn.y + 2.0;
                input.mouse.push(0);
            }
        }
        let mut r = Recording::default();
        let _ = frame(&mut world, &mut r, &input, (640, 480));
        if let Some(next) = world.room_change.take() {
            let idx = next as usize;
            let room = game.rooms[idx].as_ref().expect("room");
            eprintln!("f={f} ROOM CHANGE -> {} (idx {idx})", room.name);
            let mut w2 = mkboot::world(&game, room).expect("world");
            w2.current_room = Some(next);
            w2.messages = Box::new(host.clone());
            w2.audio_dir = std::env::temp_dir().join("monkeystory-probe");
            world = w2;
            visited.push(room.name.clone());
            let names: Vec<String> = world
                .instances
                .iter()
                .map(|i| world.objects.get(i.object).map(|o| o.name.clone()).unwrap_or_default())
                .collect();
            eprintln!("  objects: {names:?}");
            eprintln!("  state: {}", main_state(&world));
        }
    }
    eprintln!("visited: {visited:?}");
    eprintln!("final: {}", main_state(&world));
}
