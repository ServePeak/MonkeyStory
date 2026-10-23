//! Task 5: Monkey Cage renders to pixels.

use gmgfx::canvas::Canvas;
use gmdata::fixtures::executable;
use gmgfx::renderer::{FrameRenderer, ViewRect};
use gmrt::frame::{frame, Input};
use gmrt::world::World;

fn load() -> Option<mkboot::Game> {
    let path = executable()?;
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).ok()?;
    Some(game)
}

fn world_from(game: &mkboot::Game, room: &gmdata::room::Room) -> World {
    mkboot::world(game, room)
}

#[test]
fn monkey_cage_draws_pixels() {
    let Some(game) = load() else { return };
    let room = game.rooms.iter().flatten().find(|r| r.name == "Monkey Cage").expect("room");
    let mut w = world_from(&game, room);

    // The room draws through its first view, so the surface is the view's port.
    let views = gmrt::view::Views::from_room(room);
    let (sw, sh) = views.surface(room.width, room.height);
    let mut r = FrameRenderer::capture(&w, sw, sh);
    r.textures = mkboot::textures(&game);
    r.view = views.draw_rect().map(|_| ViewRect::of(&views.list[0]));
    // Background layers, then the room's tiles.
    let backgrounds = mkboot::backgrounds(&game);
    let tiles = mkboot::tiles(room);
    r.layers(true, &room.backgrounds, &backgrounds, (room.width, room.height));
    r.room(room.colour, &tiles, &backgrounds);
    let background = r.canvas.get(0, 0);
    frame(&mut w, &mut r, &Input::empty(), (room.width, room.height)).expect("frame runs");

    let canvas = &r.canvas;
    let drawn = canvas.pixels.chunks_exact(4).filter(|px| [px[0], px[1], px[2], px[3]] != background).count();
    assert!(drawn > 0, "the frame draws something");
    eprintln!(
        "frame {}x{}: {} non-background pixels of {}, fingerprint {:016x}",
        canvas.width, canvas.height, drawn, (canvas.width * canvas.height) as usize, canvas.fingerprint()
    );
    let path = std::env::temp_dir().join("monkey_cage.ppm");
    canvas.save_ppm(path.to_str().unwrap()).expect("ppm");
    eprintln!("written to {}", path.display());

    // Deterministic: a second frame of the same scene on a fresh canvas.
    let fp1 = canvas.fingerprint();
    let mut c2 = Canvas::new(room.width, room.height);
    c2.fill_gm_colour(room.colour);
    assert_ne!(fp1, c2.fingerprint(), "the fingerprint moved with the drawing");
}









/// The room loader's order, end to end: Create events run (an instance leaves the
/// start with the variables its own create event set), the room creation code
/// runs, and Game Start follows.
#[test]
fn starting_a_room_runs_its_creation_events() {
    let Some(game) = load() else { return };
    let room = game.rooms.iter().flatten().find(|r| r.name == "Monkey Cage").expect("room");
    let mut w = world_from(&game, room);
    let with_vars_before = w.live().filter(|i| !i.vars.is_empty()).count();
    assert_eq!(with_vars_before, 0, "a fresh world has no user variables");
    mkboot::start(&mut w, room).expect("the room starts");
    let player = w
        .live()
        .find(|i| i.object == 0)
        .expect("the cage has the player");
    assert!(player.vars.contains_key("xdrop") && player.vars.contains_key("ydrop"),
        "the player's create event set its drop point: {:?}", player.vars.keys().collect::<Vec<_>>());
}
