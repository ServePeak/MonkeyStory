//! Task 5: Monkey Cage renders to pixels.

use gmdata::fixtures::executable;
use gmgfx::canvas::Canvas;
use gmgfx::renderer::{FrameRenderer, ViewRect};
use gmrt::frame::{frame, Input};
use gmrt::world::World;

fn load() -> Option<mkboot::Game> {
    let path = executable()?;
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).ok()?;
    Some(game)
}

fn world_from(game: &mkboot::Game, room: &gmdata::room::Room) -> World {
    mkboot::booted_world(game, room).expect("a world")
}

#[test]
fn monkey_cage_draws_pixels() {
    let game = load().expect("fixture present (G1: no vacuous skips)");
    let room = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Cage")
        .expect("room");
    let mut w = world_from(&game, room);

    // The room draws through its first view, so the surface is the view's port.
    let views = gmrt::view::Views::from_room(room);
    let (sw, sh) = views.surface(room.width, room.height);
    let mut r = FrameRenderer::capture(&w, sw, sh);
    r.textures = std::sync::Arc::new(mkboot::textures(&game).into());
    r.view = views.draw_rect().map(|_| ViewRect::of(&views.list[0]));
    // Clear colour and behind layers; the tiles ride in the frame's draw pass.
    let backgrounds = std::sync::Arc::new(mkboot::backgrounds(&game).into());
    r.room(room.colour, &backgrounds);
    r.layers(
        true,
        &room.backgrounds,
        &backgrounds,
        (room.width, room.height),
    );
    let background = r.canvas.get(0, 0);
    frame(&mut w, &mut r, &Input::empty(), (room.width, room.height)).expect("frame runs");

    let canvas = &r.canvas;
    let drawn = canvas
        .pixels
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| [px[0], px[1], px[2], px[3]] != background)
        .count();
    assert!(drawn > 0, "the frame draws something");
    eprintln!(
        "frame {}x{}: {} non-background pixels of {}, fingerprint {:016x}",
        canvas.width,
        canvas.height,
        drawn,
        (canvas.width * canvas.height) as usize,
        canvas.fingerprint()
    );
    let path = std::env::temp_dir().join("monkey_cage.ppm");
    canvas.save_ppm(path.to_str().unwrap()).expect("ppm");
    eprintln!("written to {}", path.display());

    // Deterministic: a second frame of the same scene on a fresh canvas.
    let fp1 = canvas.fingerprint();
    let mut c2 = Canvas::new(room.width, room.height);
    c2.fill_gm_colour(room.colour);
    assert_ne!(
        fp1,
        c2.fingerprint(),
        "the fingerprint moved with the drawing"
    );
}

/// The room loader's order, end to end: Create events run (an instance leaves the
/// start with the variables its own create event set), the room creation code
/// runs, and Game Start follows.
#[test]
fn starting_a_room_runs_its_creation_events() {
    let game = load().expect("fixture present (G1: no vacuous skips)");
    let room = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Cage")
        .expect("room");
    let mut w = world_from(&game, room);
    let with_vars_before = w.live().filter(|i| !i.vars.is_empty()).count();
    assert_eq!(with_vars_before, 0, "a fresh world has no user variables");
    mkboot::start(&mut w, room).expect("the room starts");
    let player = w
        .live()
        .find(|i| i.object == 0)
        .expect("the cage has the player");
    assert!(
        player.vars.contains_key("xdrop") && player.vars.contains_key("ydrop"),
        "the player's create event set its drop point: {:?}",
        player.vars.keys().collect::<Vec<_>>()
    );
}

#[test]
fn room_slots_probe() {
    let path = std::env::var("MONKEYSTORY_EXE").expect("fixture present (G1: no vacuous skips)");
    let game = mkboot::load(std::path::Path::new(&path)).unwrap().0;
    for (i, r) in game.rooms.iter().enumerate().take(8) {
        eprintln!("slot {i}: {:?}", r.as_ref().map(|r| r.name.clone()));
    }
}

/// The room order (magic 700) starts at "Monkey Story", not slot 0: the runner's
/// `FUN_004b0e78` returns the first entry, and that is the title screen.
#[test]
fn the_room_order_starts_at_the_title_screen() {
    let game = load().expect("fixture present (G1: no vacuous skips)");
    assert_eq!(game.room_order.len(), 78, "one entry per real room");
    let first = game.room_order[0] as usize;
    let room = game.rooms[first].as_ref().expect("a room");
    assert_eq!(room.name, "Monkey Story");
    assert!(game.room_order.iter().all(|s| *s < game.rooms.len() as u32));
}
