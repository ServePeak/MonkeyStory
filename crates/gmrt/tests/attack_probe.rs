//! Throwaway: reproduce the attack test setup, diff Monkey vars + instance
//! census across the one Ctrl frame.

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;

#[test]
fn probe_attack_frame_mp_delta() {
    let exe = gmdata::fixtures::executable().expect("exe present");
    let (game, _s) = mkboot::load(std::path::Path::new(&exe)).expect("loads");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("cage");
    let room = game.rooms[cage].as_ref().unwrap().clone();
    let mut world = mkboot::world(&game, &room).expect("world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, &room).expect("start");

    let existing = world.live().find(|i| i.object == 0).map(|i| i.id);
    let player = match existing {
        Some(id) => id,
        None => world.create(0),
    };
    world.self_id = player;
    for (name, value) in [
        ("MP", 300.0),
        ("cooldown", 0.0),
        ("onrope", 0.0),
        ("Lowercost", 0.0),
        ("MAXMP", 300.0),
        ("petlevel", 1.0),
    ] {
        world.get(player).unwrap().vars.insert(name.into(), gmvm::value::Value::Real(value));
    }

    let mp_before = world.get_ref(player).unwrap().vars.get("MP").cloned();
    eprintln!("MP before: {mp_before:?}");
    let mut names: Vec<String> = world
        .live()
        .filter_map(|i| world.objects.get(i.object).map(|o| o.name.clone()))
        .collect();
    names.sort();
    names.dedup();
    eprintln!("CAGE OBJECTS: {names:?}");
    eprintln!(
        "kaioken={:?} spdboo={:?} atk={:?}",
        world.get_ref(player).unwrap().vars.get("kaioken"),
        world.get_ref(player).unwrap().vars.get("spdboo"),
        world.get_ref(player).unwrap().vars.get("atk")
    );

    let size = (world.room_width, world.room_height);
    let input = Input { pressed: vec![17], ..Input::empty() };
    let mut r = Recording::default();
    frame(&mut world, &mut r, &input, size).expect("frame");

    let after = world.get_ref(player).unwrap();
    eprintln!("MP after: {:?}", after.vars.get("MP"));
    // Print every var that changed.
    let before_vars: Vec<(String, gmvm::value::Value)> = vec![];
    let _ = before_vars;
    let mut entries: Vec<_> = after.vars.iter().collect();
    entries.sort_by(|a, b| a.0.cmp(b.0));
    for (k, v) in entries {
        if k.to_lowercase().contains("mp") || k.contains("cost") || k.contains("cool") {
            eprintln!("after {k} = {v:?}");
        }
    }
}
