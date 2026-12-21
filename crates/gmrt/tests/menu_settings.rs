//! The Settings entry inside the in-game menu (0.3.1): `settingsgg`
//! is a `Keyconfiggg` sibling spawned by `Menuchoices` alongside
//! `quit` and `Keyconfiggg`, one entry-slot above Keyconfiggg, and
//! clicking it runs its alarm, which writes the `ms_settings_open`
//! global the shells poll to open the panel.
//!
//! Kills: the entry not spawning with the menu, landing at the
//! wrong Y, or its alarm not reaching the global (the panel would
//! never open in-game).

mod common;

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
use gmvm::value::Value;

fn start() -> (gmrt::world::World, Recording) {
    let game = common::game();
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("Monkey Cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut w = mkboot::booted_world(&game, room).expect("world");
    w.current_room = Some(cage as i32);
    w.enable_settings_menu();
    mkboot::start(&mut w, room).expect("start");
    w.audio = Box::new(gmsnd::backend::NullBackend::new());
    w.views.enabled = true;
    let mut rec = Recording::default();
    let size = (w.room_width, w.room_height);
    for _ in 0..5 {
        frame(&mut w, &mut rec, &Input::empty(), size).expect("frame");
    }
    (w, rec)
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
fn settings_entry_spawns_with_menu_and_signals_on_click() {
    let (mut w, mut rec) = start();
    let menubutton = w
        .live()
        .find(|i| w.objects[i.object].name == "Menubutton")
        .map(|i| i.id)
        .expect("Menubutton");
    click(&mut w, &mut rec, menubutton);

    let entry = w
        .live()
        .find(|i| w.objects[i.object].name == "settingsgg")
        .map(|i| i.id)
        .expect("settingsgg spawned by Menuchoices");
    let keyconfig = w
        .live()
        .find(|i| w.objects[i.object].name == "Keyconfiggg")
        .map(|i| i.id)
        .expect("Keyconfiggg");
    let eb = w.bbox_of(entry).expect("entry box");
    let kb = w.bbox_of(keyconfig).expect("keyconfig box");
    assert!(
        (kb.top - eb.top - 26.0).abs() < 1.0,
        "entry sits one 26px slot above Keyconfiggg: entry top {} vs keyconfig {}",
        eb.top,
        kb.top
    );

    click(&mut w, &mut rec, entry);
    let size = (w.room_width, w.room_height);
    for _ in 0..25 {
        frame(&mut w, &mut rec, &Input::empty(), size).expect("alarm frames");
    }
    let signal = w.globals.get("ms_settings_open");
    assert_eq!(
        signal,
        Some(&Value::Real(1.0)),
        "clicking Settings ran its alarm and set ms_settings_open"
    );
    assert!(
        !w.live().any(|i| w.objects[i.object].name == "Menuchoices"),
        "the alarm closed the menu panel like quit does"
    );
}

#[test]
fn title_load_button_signals_slot_picker_when_enabled() {
    let game = common::game();
    let title_slot = *game.room_order.first().expect("title slot") as usize;
    let room = game.rooms[title_slot].as_ref().expect("title room");
    let mut w = mkboot::booted_world(&game, room).expect("world");
    w.current_room = Some(title_slot as i32);
    w.enable_settings_menu();
    mkboot::start(&mut w, room).expect("start");
    w.audio = Box::new(gmsnd::backend::NullBackend::new());
    let mut rec = Recording::default();
    let size = (w.room_width, w.room_height);
    for _ in 0..3 {
        frame(&mut w, &mut rec, &Input::empty(), size).expect("frame");
    }
    let loader = w
        .live()
        .find(|i| w.objects[i.object].name == "Load")
        .map(|i| i.id)
        .expect("Load button");
    click(&mut w, &mut rec, loader);
    for _ in 0..25 {
        frame(&mut w, &mut rec, &Input::empty(), size).expect("alarm frame");
    }
    assert_eq!(
        w.globals.get("ms_load_slots_open"),
        Some(&Value::Real(1.0)),
        "clicking Title Load with settings enabled signals ms_load_slots_open"
    );
    assert!(!w.dialog_pending(), "no Username prompt opened");
}
