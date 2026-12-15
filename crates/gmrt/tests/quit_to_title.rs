//! Quitting to the title (the menu's Quit entry, which the game
//! implements as `game_restart`) must not carry the cage's
//! persistent HUD objects onto the title screen.
//!
//! The runner's restart (`FUN_0053e4c0` -> `FUN_0053e270(1)` ->
//! `FUN_0053e404`) fires Room End + Game End, drops every
//! persistent copy, zeroes the counters and boots the room order's
//! head fresh with Game Start. A plain room change carries
//! persistent instances; a restart does not.
//!
//! Kills: a shell restart handover that reuses the room-change
//! path and restores Monkey/SCOREKEEP/draw.bars/... into the
//! title world (reported on web: monkey + stat windows drawn on
//! the title, game broken on re-entry).

mod common;

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;

fn live_names(w: &gmrt::world::World) -> Vec<String> {
    w.live().map(|i| w.objects[i.object].name.clone()).collect()
}

fn click(w: &mut gmrt::world::World, rec: &mut Recording, id: i32) {
    let b = w.bbox_of(id).expect("button box");
    let (x, y) = ((b.left + b.right) / 2.0, (b.top + b.bottom) / 2.0);
    let size = (w.room_width, w.room_height);
    let mut input = Input::empty();
    input.mouse_x = x;
    input.mouse_y = y;
    input.mouse.push(0);
    input.mouse_pressed.push(0);
    frame(w, rec, &input, size).expect("click frame");
    frame(w, rec, &Input::empty(), size).expect("settle frame");
}

#[test]
fn quit_to_title_drops_persistent_hud_objects() {
    let game = common::game();
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("Monkey Cage");
    let cage_room = game.rooms[cage].as_ref().unwrap();
    let mut w = mkboot::booted_world(&game, cage_room).expect("world");
    w.current_room = Some(cage as i32);
    mkboot::start(&mut w, cage_room).expect("start");
    w.audio = Box::new(gmsnd::backend::NullBackend::new());
    w.views.enabled = true;
    if let Some(v) = w.views.list.first_mut() {
        v.visible = true;
        v.xview = 100;
        v.yview = 50;
        v.wview = 640;
        v.hview = 480;
        v.object = -1;
    }
    let mut rec = Recording::default();
    let size = (w.room_width, w.room_height);
    for _ in 0..5 {
        frame(&mut w, &mut rec, &Input::empty(), size).expect("frame");
    }
    // Open a stat window too: the reported symptom is its panel
    // surviving onto the title.
    frame(
        &mut w,
        &mut rec,
        &Input {
            pressed: vec![83],
            ..Input::empty()
        },
        size,
    )
    .expect("S");
    for _ in 0..4 {
        frame(&mut w, &mut rec, &Input::empty(), size).expect("Stats alarm");
    }

    let menubutton = w
        .live()
        .find(|i| w.objects[i.object].name == "Menubutton")
        .map(|i| i.id)
        .expect("Menubutton");
    click(&mut w, &mut rec, menubutton);
    let quit = w
        .live()
        .find(|i| w.objects[i.object].name == "quit")
        .map(|i| i.id)
        .expect("quit entry");
    click(&mut w, &mut rec, quit);
    for _ in 0..10 {
        frame(&mut w, &mut rec, &Input::empty(), size).expect("alarm frames");
    }
    assert!(w.restart, "the menu Quit entry requests game_restart");
    assert!(!w.quit, "and not game_end");

    // The shell restart handover (native `restart_scene` shape):
    // Room End + Game End, drop the persistent copies, boot the
    // title fresh with Game Start.
    let _ = mkboot::end_room(&mut w, true);
    let carried = w.take_persistent();
    let head = game.room_order.first().copied().unwrap_or(0) as usize;
    let title = game.rooms[head].as_ref().expect("title room");
    let mut title_world = mkboot::world_with(&game, title, Vec::new()).expect("title world");
    title_world.current_room = Some(head as i32);
    mkboot::start_with(&mut title_world, title, true).expect("title start");

    let names = live_names(&title_world);
    for hud in [
        "Monkey",
        "SCOREKEEP",
        "draw.bars",
        "Getmonkyout",
        "expbarer",
    ] {
        assert!(
            !names.iter().any(|n| n == hud),
            "restart carried {hud} onto the title screen"
        );
    }
    assert!(
        carried.iter().all(|i| i.persistent),
        "the dropped copies were exactly the persistent set"
    );
    assert!(
        !carried.is_empty(),
        "the cage world had persistent objects to drop"
    );
    // And the plain-room-change contrast: those same objects DO
    // carry into a neighbouring room, so the drop above is the
    // restart's doing, not a broken persistent flag.
    let mut next_world = mkboot::world_with(&game, cage_room, carried).expect("cage world");
    let next_names = live_names(&next_world);
    assert!(
        next_names.iter().any(|n| n == "Monkey"),
        "a plain room change still carries the persistent Monkey"
    );
    next_world.current_room = Some(cage as i32);
}
