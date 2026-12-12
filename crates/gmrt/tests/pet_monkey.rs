//! The pet icon must put the pet on the Monkey, not at the icon's position.
//!
//! `Getmonkyout`'s Left Button event creates object 490 at `Monkey.x,
//! Monkey.y`. The action also carries the relative checkbox, but the two
//! arguments are qualified references, not offsets. Adding the icon's own
//! position put the pet at `(638, 394.5)` when the icon sat at `(600, 10)`:
//! only two pixels of its 32-pixel sprite were inside the view, so the pet
//! looked absent.
//!
//! Kills: applying the relative flag to a qualified `Monkey.x/y` argument.

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;

#[test]
fn clicking_the_pet_icon_spawns_the_pet_on_the_monkey() {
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

    let icon = world
        .live()
        .find(|i| {
            world
                .objects
                .get(i.object)
                .map(|o| o.name == "Getmonkyout")
                .unwrap_or(false)
        })
        .map(|i| i.id)
        .expect("the pet icon is in the room");
    let b = world.bbox_of(icon).expect("the icon has a box");
    let (mx, my) = ((b.left + b.right) / 2.0, (b.top + b.bottom) / 2.0);
    frame(
        &mut world,
        &mut Recording::default(),
        &Input {
            mouse: vec![0],
            mouse_pressed: vec![0],
            mouse_x: mx,
            mouse_y: my,
            ..Input::empty()
        },
        size,
    )
    .expect("click the pet icon");

    let monkey = world
        .live()
        .find(|i| i.object == 0)
        .map(|i| (i.x, i.y))
        .expect("the Monkey");
    let pet = world
        .live()
        .find(|i| {
            world
                .objects
                .get(i.object)
                .map(|o| o.name == "PetMonkey")
                .unwrap_or(false)
        })
        .map(|i| (i.x, i.y, i.visible))
        .expect("the click created the pet");
    assert!(pet.2, "the pet is visible");
    assert!(
        (pet.0 - monkey.0).abs() <= 1.0 && (pet.1 - monkey.1).abs() <= 1.0,
        "the pet spawns on the Monkey {monkey:?}, not at the icon: got {pet:?}"
    );
}
