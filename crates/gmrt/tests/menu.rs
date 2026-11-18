//! The in-game menu, clicked through the real button masks.
//!
//! The menu is not a UI overlay drawn by one object: `Menubutton` is a normal
//! instance at the bottom right, and clicking it creates `Menuchoices`, `quit`
//! and `Keyconfiggg` at their own positions. The port's mouse hit test used to
//! stop at the sprite rectangle, so clicks on the visible button's transparent
//! corners missed; the menu buttons are also placed `view_xview+559`, not at a
//! hard-coded screen coordinate. This test clicks the mask boxes the world
//! computes and asserts the menu object's own `state` variable changes.
//!
//! Kills: a mouse hit test that stops at the sprite rectangle, and hard-coded
//! screen coordinates that ignore `view_xview[0]`/`view_yview[0]`.

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
use gmvm::value::Value;

fn start() -> (gmrt::world::World, Recording) {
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
    // Put the camera somewhere other than the room origin. The menu's own
    // Step places every button at `view_xview[0]+559`, so hard-coded room
    // coordinates or a missing view offset would put the buttons under a
    // different point than this test clicks.
    w.views.enabled = true;
    if let Some(v) = w.views.list.first_mut() {
        v.visible = true;
        v.xview = 100;
        v.yview = 50;
        v.wview = 640;
        v.hview = 480;
        v.object = -1;
    }
    let rec = Recording::default();
    let size = (w.room_width, w.room_height);
    let mut rec = rec;
    for _ in 0..5 {
        frame(&mut w, &mut rec, &Input::empty(), size).expect("frame");
    }
    (w, rec)
}

fn click(w: &mut gmrt::world::World, rec: &mut Recording, id: i32) {
    let b = w.bbox_of(id).expect("button box");
    let (x, y) = ((b.left + b.right) / 2.0, (b.top + b.bottom) / 2.0);
    let size = (w.room_width, w.room_height);
    for f in 0..3 {
        let mut input = Input::empty();
        input.mouse_x = x;
        input.mouse_y = y;
        if f == 0 {
            input.mouse.push(0);
            input.mouse_pressed.push(0);
        }
        frame(w, rec, &input, size).expect("click frame");
        if f == 0 {
            // The next frames let the menu's Step position its children.
            frame(w, rec, &Input::empty(), size).expect("settle frame");
        }
    }
}

#[test]
fn the_menu_button_opens_the_menu_and_key_config_is_clickable() {
    let (mut w, mut rec) = start();
    let menubutton = w
        .live()
        .find(|i| w.objects[i.object].name == "Menubutton")
        .map(|i| i.id)
        .expect("Menubutton");
    click(&mut w, &mut rec, menubutton);
    let keyconfig = w
        .live()
        .find(|i| w.objects[i.object].name == "Keyconfiggg")
        .map(|i| i.id)
        .expect("Keyconfiggg spawned by Menuchoices");
    assert!(
        w.live().any(|i| w.objects[i.object].name == "Menuchoices"),
        "the menu panel is live"
    );
    assert!(
        w.live().any(|i| w.objects[i.object].name == "quit"),
        "the quit entry is live"
    );
    click(&mut w, &mut rec, keyconfig);
    let state = w
        .get_ref(keyconfig)
        .and_then(|i| i.vars.get("state"))
        .and_then(|v| match v {
            Value::Real(n) => Some(*n),
            _ => None,
        });
    assert_eq!(state, Some(1.0), "clicking Key Config ran its Mouse event");
}
