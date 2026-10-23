//! The playable binary: a window over the ported runtime.
//!
//! Usage: monkeystory [path-to-MonkeyStoryv400.exe] [room-name]
//!
//! The window shows the whole room through the CPU rasterizer, which is the path
//! the tests verify. The frame rate is the runner's, not the monitor's.

mod boot;
mod sweep;

use gmrt::frame::{frame, Input};
use gmgfx::renderer::FrameRenderer;
use minifb::{Key, Window, WindowOptions};
use std::time::{Duration, Instant};

/// The runner's frame rate: 30 Hz, from the room record's speed field.
const FPS: u64 = 30;

fn exe_path() -> std::path::PathBuf {
    std::env::args()
        .nth(1)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("MonkeyStoryv400.exe"))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = exe_path();
    let room_arg = std::env::args().nth(2).unwrap_or_else(|| "Monkey Cage".into());
    if let Some(n) = room_arg.strip_prefix("--sweep=").and_then(|n| n.parse().ok()) {
        let (game, _stream) = boot::load(&path)?;
        let runs = sweep::sweep(&game, n);
        sweep::report(&runs, n);
        return Ok(());
    }
    let room_name = room_arg;
    eprintln!("reading {}", path.display());
    let (game, _stream) = boot::load(&path)?;
    let room = game
        .rooms
        .iter()
        .find(|r| r.name == room_name)
        .ok_or_else(|| format!("no room named {room_name}"))?;
    let (w, h) = (room.width, room.height);
    let mut world = boot::world(&game, room);
    let tex = boot::textures(&game);
    let tiles = boot::tiles(room);
    // Tiles name backgrounds by index; the room's scenery is those rectangles.
    let backgrounds: std::collections::BTreeMap<u32, gmgfx::texture::Texture> = game
        .backgrounds
        .iter()
        .enumerate()
        .map(|(i, b)| (i as u32, gmgfx::texture::Texture {
            width: b.bitmap.width,
            height: b.bitmap.height,
            pixels: b.bitmap.pixels.clone(),
        }))
        .collect();
    eprintln!(
        "{}: {}x{}, {} instances, {} objects, {} sprites",
        room.name, w, h, world.count(), game.objects.len(), game.sprites.len()
    );

    // A headless run proves the loop without a display: N frames, then a PPM.
    let headless: Option<u32> = std::env::args()
        .nth(3)
        .and_then(|a| a.strip_prefix("--headless=").map(|n| n.parse().ok()).flatten());

    let mut window = match headless {
        Some(_) => None,
        None => {
            let mut win = Window::new(&room_name, w as usize, h as usize, WindowOptions::default())?;
            win.set_target_fps(FPS as usize);
            Some(win)
        }
    };

    let mut renderer = FrameRenderer::capture(&world, w, h);
    renderer.textures = tex;
    renderer.canvas.fill_gm_colour(room.colour);
    renderer.room(room.colour, &tiles, &backgrounds);

    let mut buffer = vec![0u32; (w * h) as usize];
    let seat = 1000 / FPS;
    let mut last = Instant::now();
    let mut input = Input::empty();

    let mut frames_run = 0u32;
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
        // Input: arrows and space, mapped to the keys the GML expects.
        input.keys.clear();
        input.pressed.clear();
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
        }

        // The window's keys become the world's key table.
        world.set_input(input.clone());
        // The room is repainted every frame: the canvas persists between frames,
        // so without this the sprites would trail.
        renderer.room(room.colour, &tiles, &backgrounds);
        frame(&mut world, &mut renderer, &input, (w, h))?;
        frames_run += 1;

        // The canvas is BGRA bytes; minifb wants 0RGB u32.
        let px = &renderer.canvas.pixels;
        for i in 0..(w * h) as usize {
            let b = px[i * 4] as u32;
            let g = px[i * 4 + 1] as u32;
            let r = px[i * 4 + 2] as u32;
            buffer[i] = (r << 16) | (g << 8) | b;
        }
        if let Some(win) = window.as_mut() {
            win.update_with_buffer(&buffer, w as usize, h as usize)?;
        }

        // Pace to the runner's rate rather than to the monitor's.
        let elapsed = last.elapsed();
        let seat = Duration::from_millis(seat);
        if elapsed < seat {
            std::thread::sleep(seat - elapsed);
        }
        last = Instant::now();
    }

    if let Some(_) = headless {
        let out = std::env::temp_dir().join("monkeystory_frame.ppm");
        renderer.canvas.save_ppm(out.to_str().unwrap())?;
        eprintln!("{} frames in room {}: {} live instances, written to {}", frames_run, room.name, world.count(), out.display());
    }
    Ok(())
}
