//! The playable binary: a window over the ported runtime.
//!
//! Usage: monkeystory [path-to-MonkeyStoryv400.exe] [room-name] [--headless=N]
//!
//! The room is drawn through its first view when it declares one, so the window
//! is the view's port (640x550 for the cage) rather than the whole 1300-pixel
//! room. Room changes from the game's own GML rebuild the world, run the new
//! room's creation code and resize the window to the new port.

mod sweep;

use gmgfx::renderer::{FrameRenderer, ViewRect};
use gmrt::frame::{frame, Input};
use gmrt::world::World;
use minifb::{Key, MouseButton, MouseMode, Window, WindowOptions};
use std::time::{Duration, Instant};

fn exe_path() -> std::path::PathBuf {
    std::env::args()
        .nth(1)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("MonkeyStoryv400.exe"))
}

/// A room the binary is currently playing.
struct Scene {
    slot: usize,
    name: String,
    world: World,
    renderer: FrameRenderer,
    room_width: u32,
    room_height: u32,
    /// The window's size: the view's port, or the room when there is no view.
    surface: (u32, u32),
    tiles: Vec<(i64, i64, u32, u32, u32, u32, u32)>,
    backgrounds: std::collections::BTreeMap<u32, gmgfx::texture::Texture>,
}

impl Scene {
    fn enter(
        game: &mkboot::Game,
        slot: usize,
        textures: &std::collections::BTreeMap<i32, Vec<gmgfx::texture::Texture>>,
        backgrounds: &std::collections::BTreeMap<u32, gmgfx::texture::Texture>,
        carried: Vec<gmrt::instance::Instance>,
    ) -> Result<Scene, Box<dyn std::error::Error>> {
        let room = game
            .rooms
            .get(slot)
            .and_then(|r| r.as_ref())
            .ok_or_else(|| format!("room slot {slot} is empty"))?;
        let mut world = mkboot::world_with(game, room, carried)?;
        // The loader's order: Create events, the room's own creation code,
        // then Game Start.
        mkboot::start(&mut world, room)?;
        let views = gmrt::view::Views::from_room(room);
        let surface = views.surface(room.width, room.height);
        let mut renderer = FrameRenderer::capture(&world, surface.0, surface.1);
        renderer.textures = textures.clone();
        renderer.fonts = mkboot::fonts(game);
        renderer.view = views.draw_rect().map(|_| ViewRect::of(&views.list[0]));
        renderer.canvas.fill_gm_colour(room.colour);
        renderer.layers(true, &room.backgrounds, backgrounds, (room.width, room.height));
        renderer.room(room.colour, &mkboot::tiles(room), backgrounds);
        Ok(Scene {
            slot,
            name: room.name.clone(),
            world,
            renderer,
            room_width: room.width,
            room_height: room.height,
            surface,
            tiles: mkboot::tiles(room),
            backgrounds: backgrounds.clone(),
        })
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = exe_path();
    // The game boots into the room order's first entry, not slot 0: the order
    // starts at "Monkey Story" and slot 0 is "Monkey Cage". `FUN_004b0e78`
    // returns `*DAT_006c73f4`, the first entry.
    let mut room_arg = std::env::args().nth(2).unwrap_or_default();
    let mut headless: Option<u32> = None;
    // A headless click, for driving the game's own buttons without a display:
    // `--click=x,y` holds the left button for a few frames at that point.
    let mut click: Option<(f64, f64)> = None;
    let mut typed: Option<String> = None;
    let mut typed_at: Option<usize> = None;
    for arg in std::env::args() {
        if let Some(rest) = arg.strip_prefix("--type=") {
            typed = Some(rest.to_string());
        }
        if let Some(rest) = arg.strip_prefix("--type-at=") {
            typed_at = rest.parse().ok();
        }
    }
    for arg in std::env::args() {
        if let Some(rest) = arg.strip_prefix("--click=") {
            let mut it = rest.split(',');
            if let (Some(x), Some(y)) = (it.next(), it.next()) {
                if let (Ok(x), Ok(y)) = (x.parse(), y.parse()) {
                    click = Some((x, y));
                }
            }
        }
    }
    if let Some(n) = room_arg.strip_prefix("--sweep=").and_then(|n| n.parse().ok()) {
        let (game, _stream) = mkboot::load(&path)?;
        let runs = sweep::sweep(&game, n);
        sweep::report(&runs, n);
        return Ok(());
    }
    if let Some(n) = room_arg.strip_prefix("--headless=").and_then(|n| n.parse().ok()) {
        headless = Some(n);
        room_arg.clear();
    }
    if let Some(n) = std::env::args().nth(3).and_then(|a| a.strip_prefix("--headless=").and_then(|n| n.parse().ok())) {
        headless = Some(n);
    }

    eprintln!("reading {}", path.display());
    let (game, _stream) = mkboot::load(&path)?;
    let textures = mkboot::textures(&game);
    let backgrounds = mkboot::backgrounds(&game);
    let slot = if room_arg.is_empty() {
        game.room_order.first().copied().map(|s| s as usize).unwrap_or(0)
    } else {
        mkboot::room_slot(&game, &room_arg).ok_or_else(|| format!("no room named {room_arg}"))?
    };
    let mut scene = Scene::enter(&game, slot, &textures, &backgrounds, Vec::new())?;
    eprintln!(
        "{}: {}x{}, {} instances, {} objects, {} sprites",
        scene.name, scene.room_width, scene.room_height, scene.world.count(), game.objects.len(), game.sprites.len()
    );

    let mut window = match headless {
        Some(_) => None,
        None => {
            let mut win = Window::new(&scene.name, scene.surface.0 as usize, scene.surface.1 as usize, WindowOptions::default())?;
            win.set_target_fps(30);
            Some(win)
        }
    };

    let mut buffer = vec![0u32; (scene.surface.0 * scene.surface.1) as usize];
    let mut frames_run = 0u32;
    let mut last = Instant::now();

    loop {
        if let Some(win) = window.as_ref() {
            if !win.is_open() || win.is_key_down(Key::Escape) {
                break;
            }
        }
        if let Some(n) = headless {
            if frames_run >= n {
                break;
            }
        }

        // A room change from the game's GML: build the new room, run its
        // creation code, and resize the window to its port.
        if let Some(target) = scene.world.room_change.take() {
            let slot = if target < 0 {
                // room_restart: the same room again.
                scene.slot
            } else {
                target as usize
            };
            // The runner tears the room down (Room End, then every Destroy
            // event) and carries the persistent instances into the new room.
            let _ = mkboot::end_room(&mut scene.world);
            let carried = scene.world.take_persistent();
            match Scene::enter(&game, slot, &textures, &backgrounds, carried) {
                Ok(next) => {
                    scene = next;
                    buffer = vec![0u32; (scene.surface.0 * scene.surface.1) as usize];
                    if let Some(win) = window.as_mut() {
                        win.set_title(&scene.name);
                        let _ = (scene.surface.0, scene.surface.1);
                    }
                }
                Err(e) => eprintln!("room change to {slot} failed: {e}"),
            }
        }

        let mut input = Input::empty();
        if let Some(win) = window.as_ref() {
            for (key, code) in [
                (Key::Left, 37u32),
                (Key::Right, 39),
                (Key::Up, 38),
                (Key::Down, 40),
                (Key::Space, 32),
            ] {
                if win.is_key_down(key) {
                    input.keys.push(code);
                }
            }
            if let Some((x, y)) = win.get_mouse_pos(MouseMode::Discard) {
                input.mouse_x = x as f64;
                input.mouse_y = y as f64;
            }
            for (button, id) in [(MouseButton::Left, 0u32), (MouseButton::Right, 1), (MouseButton::Middle, 2)] {
                if win.get_mouse_down(button) {
                    input.mouse.push(id);
                }
            }
        }
            // A headless typing test: `--type=NAME` types one character per frame
        // from frame 10, which is what a player does at the name prompt.
        if let Some(name) = typed.as_ref() {
            let idx = frames_run as usize;
            let start = typed_at.unwrap_or(10);
            if idx >= start && idx < start + name.len() {
                let ch = name.as_bytes()[idx - start] as u32;
                input.chars.push(ch);
                // A keystroke is also a key: GM's keyboard events carry the
                // virtual key code, which for a letter is its uppercase ASCII.
                input.keys.push((ch as u8).to_ascii_uppercase() as u32);
            }
        }
        if let Some((x, y)) = click {
            // Frames 2..6 hold the button: a press edge on frame 2, a release
            // after, which is what the game's buttons watch for.
            if (2..6).contains(&frames_run) {
                input.mouse_x = x;
                input.mouse_y = y;
                input.mouse.push(0);
            }
        }

        scene.renderer.layers(true, &room_layers(&game, scene.slot), &scene.backgrounds, (scene.room_width, scene.room_height));
        scene.renderer.room(room_colour(&game, scene.slot), &scene.tiles, &scene.backgrounds);
        frame(&mut scene.world, &mut scene.renderer, &input, (scene.room_width, scene.room_height))?;
        scene.renderer.layers(false, &room_layers(&game, scene.slot), &scene.backgrounds, (scene.room_width, scene.room_height));
        frames_run += 1;

        // The canvas is BGRA bytes; minifb wants 0RGB u32.
        let px = &scene.renderer.canvas.pixels;
        for i in 0..buffer.len() {
            let b = px[i * 4] as u32;
            let g = px[i * 4 + 1] as u32;
            let r = px[i * 4 + 2] as u32;
            buffer[i] = (r << 16) | (g << 8) | b;
        }
        if let Some(win) = window.as_mut() {
            win.update_with_buffer(&buffer, scene.surface.0 as usize, scene.surface.1 as usize)?;
        }

        // Pace to the room's own speed, which the runner reads per room.
        let speed = room_speed(&game, scene.slot).max(1) as u64;
        let seat = Duration::from_millis(1000 / speed);
        if last.elapsed() < seat {
            std::thread::sleep(seat - last.elapsed());
        }
        last = Instant::now();
    }

    if headless.is_some() {
        let out = std::env::temp_dir().join("monkeystory_frame.ppm");
        scene.renderer.canvas.save_ppm(out.to_str().unwrap())?;
        eprintln!(
            "{} frames in room {}: {} live instances, written to {}",
            frames_run,
            scene.name,
            scene.world.count(),
            out.display()
        );
    }
    Ok(())
}

fn room_ref(game: &mkboot::Game, slot: usize) -> &gmdata::room::Room {
    game.rooms[slot].as_ref().expect("a live slot")
}

fn room_layers(game: &mkboot::Game, slot: usize) -> Vec<gmdata::room::BackgroundLayer> {
    room_ref(game, slot).backgrounds.clone()
}

fn room_colour(game: &mkboot::Game, slot: usize) -> u32 {
    room_ref(game, slot).colour
}

fn room_speed(game: &mkboot::Game, slot: usize) -> u32 {
    room_ref(game, slot).speed
}
