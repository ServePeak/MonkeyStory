//! Reproduce the desktop shell's boot order without a window: load the game
//! (tree or exe), build the texture/background tables, enter the title room
//! (world + Create/Game Start/Room Start + first composed draw), and take
//! one more step+draw. This is the sequence that hung after the audio line
//! when a lazy texture deadlocked in `resolved_storage`.
//! Usage: first_frame_probe [path] [room-slot]

use std::time::Instant;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = args
        .first()
        .cloned()
        .unwrap_or_else(|| "gamedata".to_string());
    let slot: usize = args
        .get(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or_else(|| 1);

    let t0 = Instant::now();
    eprintln!("loading {path} ...");
    let game = mkboot::load_path(std::path::Path::new(&path))?;
    eprintln!("loaded in {:?}; building tables ...", t0.elapsed());

    let textures = std::sync::Arc::new(mkboot::textures(&game).into());
    let backgrounds = std::sync::Arc::new(mkboot::backgrounds(&game).into());
    eprintln!("tables built; entering room slot {slot} ...");

    let room = game
        .rooms
        .get(slot)
        .and_then(|r| r.as_ref())
        .ok_or_else(|| format!("room slot {slot} is empty"))?;
    let mut world = mkboot::world_with(&game, room, Vec::new())?;
    world.current_room = Some(slot as i32);
    mkboot::start_with(&mut world, room, true)?;

    let mut renderer = gmgfx::renderer::FrameRenderer::capture(&world, room.width, room.height);
    renderer.textures = std::sync::Arc::clone(&textures);
    renderer.fonts = mkboot::fonts(&game);
    renderer.room(room.colour, &backgrounds);
    let background = gmrt::frame::FrameBackground {
        colour: room.colour,
        layers: &room.backgrounds,
        room: (room.width, room.height),
    };
    eprintln!("composing first draw ...");
    let t1 = Instant::now();
    gmrt::frame::draw(
        &mut world,
        &mut renderer,
        (room.width, room.height),
        Some(&background),
    )?;
    eprintln!("first draw done in {:?}; stepping ...", t1.elapsed());

    let mut input = gmrt::frame::Input::empty();
    let t2 = Instant::now();
    gmrt::frame::frame_with_background(
        &mut world,
        &mut renderer,
        &mut input,
        (room.width, room.height),
        Some(background),
    )?;
    eprintln!(
        "step+draw done in {:?}; instances={}",
        t2.elapsed(),
        world.count()
    );

    // Sanity: the composed canvas is not blank.
    let px = &renderer.canvas.pixels;
    let nonzero = px
        .iter()
        .take(1_000_000)
        .step_by(997)
        .filter(|&&b| b != 0)
        .count();
    println!(
        "FIRST_FRAME_OK instances={} sampled_nonzero={}/{}",
        world.count(),
        nonzero,
        px.iter().take(1_000_000).step_by(997).count()
    );
    Ok(())
}
