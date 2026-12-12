//! The skill window's "mp recov" preview must stay on its panel.
//!
//! `mp recov`'s Create makes `precdraw` at its own position. `precdraw`'s Step is
//! `action_move_to(mp recov.x, mp recov.y, relative)`: the editor wrote the
//! object's own absolute position, but the action also carries the relative
//! checkbox. `mp recov.x` is a resource reference, not GML, and is already
//! absolute; adding the caller again moved the preview by one panel width and
//! height every frame until it left the screen. The stat's number and its
//! tooltip then looked blank.
//!
//! Kills: treating a resource-reference argument as a relative offset in
//! `action_move_to`.

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;

fn find(world: &gmrt::world::World, name: &str) -> Option<i32> {
    world
        .live()
        .find(|i| {
            world
                .objects
                .get(i.object)
                .map(|o| o.name == name)
                .unwrap_or(false)
        })
        .map(|i| i.id)
}

#[test]
fn the_mp_recovery_preview_stays_on_its_panel() {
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
    for _ in 0..2 {
        frame(&mut world, &mut Recording::default(), &Input::empty(), size).expect("warm-up");
    }
    frame(
        &mut world,
        &mut Recording::default(),
        &Input {
            pressed: vec![75],
            mouse_x: 230.0,
            mouse_y: 170.0,
            ..Input::empty()
        },
        size,
    )
    .expect("K opens the skill window");

    for _ in 0..8 {
        frame(&mut world, &mut Recording::default(), &Input::empty(), size).expect("skill frames");
    }
    let panel = find(&world, "mp recov").expect("the MP recovery panel exists");
    let preview = find(&world, "precdraw").expect("its preview exists");
    let panel_at = {
        let i = world.get_ref(panel).unwrap();
        (i.x, i.y)
    };
    let preview_at = {
        let i = world.get_ref(preview).unwrap();
        (i.x, i.y)
    };
    assert_eq!(preview_at, panel_at, "the preview starts on the panel");

    for _ in 0..6 {
        frame(&mut world, &mut Recording::default(), &Input::empty(), size).expect("skill frames");
    }
    let after = {
        let i = world.get_ref(preview).unwrap();
        (i.x, i.y)
    };
    assert_eq!(
        after, panel_at,
        "the preview must not add the absolute mp recov.x/y again each frame"
    );
}
