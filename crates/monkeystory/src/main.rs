//! The playable binary: a window over the ported runtime.
//!
//! Usage: monkeystory [path-to-MonkeyStoryv400.exe] [room-name] [--headless=N]
//!
//! The room is drawn through its first view when it declares one, so the window
//! is the view's port (640x550 for the cage) rather than the whole 1300-pixel
//! room. Room changes from the game's own GML rebuild the world, run the new
//! room's creation code and resize the window to the new port.

mod keys;
mod messages;
mod sweep;

use gmgfx::renderer::{FrameRenderer, ViewRect};
use gmrt::frame::{frame_with_background, FrameBackground, Input};
use gmrt::world::World;
use minifb::{Key, MouseButton, MouseMode, Window, WindowOptions};
use std::time::{Duration, Instant};

/// Where the game's data is. An explicit argument wins; then the app bundle's
/// own copy (`Contents/Resources/gamedata`), then a copy beside the executable,
/// then the one in Downloads, which is where it usually lives on a Mac. The
/// port reads the original executable rather than a converted copy, so this is
/// the one file it needs.
fn exe_path() -> std::path::PathBuf {
    // The first argument that is not a flag: `--headless=30` is not a path, and
    // taking it as one broke every flag-only command line.
    if let Some(arg) = std::env::args().skip(1).find(|a| !a.starts_with("--")) {
        return std::path::PathBuf::from(arg);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for candidate in [
                dir.join("../Resources/gamedata/MonkeyStoryv400.exe"),
                dir.join("gamedata/MonkeyStoryv400.exe"),
                dir.join("MonkeyStoryv400.exe"),
            ] {
                if candidate.exists() {
                    return candidate;
                }
            }
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let downloads = std::path::PathBuf::from(home).join("Downloads/MonkeyStoryv400.exe");
        if downloads.exists() {
            return downloads;
        }
    }
    std::path::PathBuf::from("MonkeyStoryv400.exe")
}

/// A room the binary is currently playing.
struct Scene {
    slot: usize,
    name: String,
    /// The room's display caption (`CRoom`'s caption field), which is what the
    /// game shows on screen. `name` is the resource name and can differ:
    /// "Monkey Cage" is the resource, "Monkey Cage: Nub Hunting Ground" is the
    /// map the player is on.
    caption: String,
    world: World,
    renderer: FrameRenderer,
    room_width: u32,
    room_height: u32,
    /// The window's size: the view's port, or the room when there is no view.
    surface: (u32, u32),
    backgrounds: std::collections::BTreeMap<u32, gmgfx::texture::Texture>,
}

impl Scene {
    fn enter(
        game: &mkboot::Game,
        slot: usize,
        textures: &std::collections::BTreeMap<i32, Vec<gmgfx::texture::Texture>>,
        backgrounds: &std::collections::BTreeMap<u32, gmgfx::texture::Texture>,
        carried: Vec<gmrt::instance::Instance>,
        first_boot: bool,
        audio: &mut Option<Box<dyn gmrt::audio::Backend>>,
        globals: Option<(f64, f64, f64, std::collections::HashMap<String, gmvm::value::Value>)>,
        // The player-facing message host must be in the World before the room's
        // creation code runs: the Inputname room's creation code calls
        // `get_string`, and a host assigned only after `start_with` would have
        // already auto-answered it.
        messages: Option<Box<dyn gmrt::message::MessageHost>>,
    ) -> Result<Scene, Box<dyn std::error::Error>> {
        let room = game
            .rooms
            .get(slot)
            .and_then(|r| r.as_ref())
            .ok_or_else(|| format!("room slot {slot} is empty"))?;
        let mut world = mkboot::world_with(game, room, carried)?;
        // Game Start belongs to the game's first room, not to whichever room a
        // debug launch names. A direct launch into a play room used to dispatch
        // Game Start only to that room's instances, so `Prep` never ran, lives
        // stayed 0, and `draw.bars` flooded the room with the anticheat splash.
        // Build the title's globals first, then enter the requested room with
        // its Create/Room Start but without a second Game Start.
        let mut fresh_boot = first_boot;
        if first_boot {
            let head = game.room_order.first().copied().unwrap_or(0) as usize;
            if slot != head {
                let (lives, score, health, globals) = mkboot::game_globals(game)?;
                world.lives = lives;
                world.score = score;
                world.health = health;
                world.globals = globals;
                fresh_boot = false;
            }
        }
        // `room` is a game-wide variable: room_restart, room_goto_next and
        // room_previous all read it. Without this it stayed None (and read as
        // room 0), so a restart jumped to the title and `next` was always
        // measured from the title's slot.
        world.current_room = Some(slot as i32);
        // The room's Create/Room Start events read the runner's globals. On a
        // room change those must already be the outgoing room's values: Monkey's
        // Room Start only restores health when `lives >= 1`, and `draw.bars`
        // spawns Antihackr when `lives < 1`. Setting them after `start_with`
        // (as the first version did) ran every start event against a fresh
        // world's zeroed globals.
        if let Some((lives, score, health, globals)) = globals {
            world.lives = lives;
            world.score = score;
            world.health = health;
            // `global.hprand` and the other explicit globals belong to the
            // game, not the room, and the incoming room's Create/Room Start
            // events may read them.
            world.globals = globals;
        }
        // The runner's music is a device-level player: it keeps going across a
        // room change, so the same backend is handed to each room's world.
        if let Some(backend) = audio.take() {
            world.audio = backend;
        }
        if let Some(messages) = messages {
            world.messages = messages;
        }
        // The loader's order (`FUN_0053dcf8`): Create events, Game Start on a
        // fresh boot, the room's own creation code, then Room Start. The
        // game's Game Start sets the runner's lives (Prep:
        // `action_set_life 1`), which the anticheat checks read.
        mkboot::start_with(&mut world, room, fresh_boot)?;
        let views = gmrt::view::Views::from_room(room);
        let surface = views.surface(room.width, room.height);
        let mut renderer = FrameRenderer::capture(&world, surface.0, surface.1);
        renderer.textures = textures.clone();
        renderer.fonts = mkboot::fonts(game);
        renderer.view = views.draw_rect().map(|_| ViewRect::of(&views.list[0]));
        // GM8 draw order: clear colour, behind layers, then the draw pass —
        // tiles and instances depth-sorted together by the frame loop.
        renderer.room(room.colour, backgrounds);
        renderer.layers(
            true,
            &room.backgrounds,
            backgrounds,
            (room.width, room.height),
        );
        // Compose the destination's first picture now, before the caller can
        // swap the window. Drawing only the room colour/behind layers here
        // meant a map with no behind layer presented its gray clear colour
        // until the next frame (the reported gray flash between maps). This
        // runs Draw, not Step, so the room's state is not advanced twice.
        let background = FrameBackground {
            colour: room.colour,
            layers: &room.backgrounds,
            room: (room.width, room.height),
        };
        gmrt::frame::draw(&mut world, &mut renderer, (room.width, room.height), Some(&background))?;
        Ok(Scene {
            slot,
            name: room.name.clone(),
            caption: display_caption(&room.name, &room.caption),
            world,
            renderer,
            room_width: room.width,
            room_height: room.height,
            surface,
            backgrounds: backgrounds.clone(),
        })
    }
}


/// The room caption is usually the map name, but the town's record reuses the
/// generic "Monkey Cage" caption while its resource is `MonkeyCageCity`. The
/// window then had no town name at all. Keep the authored caption unless it is
/// empty or that generic duplicate; the resource name is the only map identity
/// left in the data.
fn display_caption(name: &str, caption: &str) -> String {
    let caption = caption.trim();
    if caption.is_empty() || (caption == "Monkey Cage" && name != "Monkey Cage") {
        name.to_string()
    } else {
        caption.to_string()
    }
}

/// The window options every window (including the one a room change builds)
/// shares. The window is a normal window: it must not force itself above other
/// applications. minifb's macOS `topmost` flag is off here, and keeping one
/// constructor means a room-change rebuild cannot silently turn it back on.
fn window_options() -> WindowOptions {
    WindowOptions { topmost: false, ..WindowOptions::default() }
}

/// Carry the keys/buttons that are still physically down into the next room's
/// world. The new room must not see them as fresh presses: the Up that enters a
/// portal is still held on the first frame of the destination, and treating it
/// as a new edge there fires the destination's return portal and sends the
/// player straight back (leaving the persistent player beside the room's own
/// copy). Only the held state crosses; the edge lists start empty.
fn held_input(input: &Input) -> Input {
    Input {
        keys: input.keys.clone(),
        mouse: input.mouse.clone(),
        mouse_x: input.mouse_x,
        mouse_y: input.mouse_y,
        ..Input::empty()
    }
}

/// The title bar names both the game and the map, so the map is visible even
/// when the window is not focused. The room name comes from the data, not a
/// hard-coded table.
/// Move the binary's message host out of a world before that world is torn
/// down. `Scene::enter` builds a new `World` with the headless `AutoHost`;
/// taking *that* host after the handover auto-answered every message after the
/// first room change, which made NPC chat and the death panel flash past.
fn carry_messages(world: &mut gmrt::world::World) -> Box<dyn gmrt::message::MessageHost> {
    std::mem::replace(
        &mut world.messages,
        Box::new(gmrt::message::AutoHost::new()),
    )
}

fn window_title(caption: &str) -> String {
    format!("MonkeyStory - {caption}")
}

/// Apply a freshly entered scene to the window: resize it to the room's port
/// and give it that room's caption. Every room change (including the death
/// room and a loaded save) goes through this one path, so a title cannot be
/// left naming the previous map.
fn apply_scene_window(
    window: &std::sync::Arc<parking_lot::Mutex<Option<Box<Window>>>>,
    caption: &str,
    surface: (u32, u32),
    canvas: &gmgfx::canvas::Canvas,
) -> Result<(), Box<dyn std::error::Error>> {
    resize_window(window, caption, surface, canvas)?;
    if let Some(win) = window.lock().as_mut() {
        // Same-size room changes do not rebuild the window, so put the new
        // room's composed canvas into the existing one now. Otherwise the old
        // map remained on screen until the next frame and any repaint during
        // that gap exposed the window backing.
        let preview = present_buffer(canvas, surface);
        let _ = win.update_with_buffer(&preview, surface.0 as usize, surface.1 as usize);
        win.set_title(&window_title(caption));
    }
    Ok(())
}

/// The 0RGB buffer minifb presents, from the canvas's BGRA bytes. `Scene::enter`
/// has already composed the room's clear colour and its behind layers, so this
/// is the first real picture of the destination.
fn present_buffer(canvas: &gmgfx::canvas::Canvas, surface: (u32, u32)) -> Vec<u32> {
    let mut buffer = vec![0u32; (surface.0 * surface.1) as usize];
    for (slot, px) in buffer.iter_mut().zip(canvas.pixels.chunks_exact(4)) {
        let b = px[0] as u32;
        let g = px[1] as u32;
        let r = px[2] as u32;
        *slot = (r << 16) | (g << 8) | b;
    }
    buffer
}

/// Show or hide the native macOS window while its first buffer is prepared.
/// minifb 0.28 has no hidden-create option: `Window::new` immediately orders
/// the NSWindow on screen, so the new room's replacement window flashed its
/// default gray backing before `update_with_buffer` put the composed canvas
/// into it. On macOS `get_window_handle()` is the `OSXWindow*`; ask AppKit to
/// order it out until the buffer is ready. Other platforms have no such flash
/// here, so this is a no-op there.
#[cfg(target_os = "macos")]
fn set_native_window_visible(win: &Window, visible: bool) {
    use std::ffi::{c_char, c_void};
    #[link(name = "objc")]
    extern "C" {
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
    }
    type VoidSend = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void);
    unsafe {
        let handle = win.get_window_handle();
        if handle.is_null() {
            return;
        }
        let selector: &[u8] = if visible {
            b"makeKeyAndOrderFront:\0"
        } else {
            b"orderOut:\0"
        };
        let sel = sel_registerName(selector.as_ptr() as *const c_char);
        let send: VoidSend = std::mem::transmute(objc_msgSend as *const ());
        send(handle, sel, std::ptr::null_mut());
    }
}

#[cfg(not(target_os = "macos"))]
fn set_native_window_visible(_win: &Window, _visible: bool) {}

/// Re-create the window when a room change gives the game a different
/// viewport. minifb has no `set_size`, so a new window is built at the new
/// surface size and then swapped in. A headless run has no window and is left
/// alone; a failed rebuild keeps the old window instead of ending the game.
fn resize_window(
    window: &std::sync::Arc<parking_lot::Mutex<Option<Box<Window>>>>,
    title: &str,
    surface: (u32, u32),
    canvas: &gmgfx::canvas::Canvas,
) -> Result<(), Box<dyn std::error::Error>> {
    let current = window.lock().as_ref().map(|w| w.get_size());
    let wanted = (surface.0 as usize, surface.1 as usize);
    // No window is a headless run; the same size needs no rebuild. In both
    // cases the caller still sets the title.
    if current.is_none() || current == Some(wanted) {
        return Ok(());
    }
    // Build the replacement BEFORE dropping the old window. minifb's X11
    // backend closes its display connection with the last window; dropping
    // first made the new `Window::new` fail with "XOpenDisplay failed", which
    // exited the process on any room-size change (leaving the death screen was
    // the reliable one). If creation still fails, keep the old window rather
    // than aborting the game: the next frame's buffer may be a different size,
    // and minifb scales it, but the player keeps playing.
    let mut win = match Window::new(&window_title(title), wanted.0, wanted.1, window_options()) {
        Ok(win) => Box::new(win),
        Err(e) => {
            eprintln!("could not resize the window to {wanted:?}: {e}; keeping the old one");
            return Ok(());
        }
    };
    // Keep the freshly created native window off screen until its destination
    // picture is in the buffer. Hiding after `Window::new` is the first moment
    // minifb gives us; the old window remains visible behind it.
    set_native_window_visible(&win, false);
    // A newly created window shows its own uninitialised background until the
    // first present. Put the destination's already-composed room/background
    // into it before swapping it in, so the transition does not flash a gray
    // frame. minifb has no resize, so this is the closest equivalent to the
    // runner resizing the existing window in place.
    let preview = present_buffer(canvas, surface);
    // Keep the Window in a Box. minifb's macOS callback stores a raw pointer
    // to the `Window` itself (`mfb_set_key_callback(..., transmute(self), ...)`),
    // so moving the struct after the first present left AppKit calling a
    // stale key_callback pointer. The crash was a keyDown after a room change,
    // reading 0x21 through the freed stack copy. A Boxed address is stable
    // across the Option and Mutex moves.
    if let Err(e) = win.update_with_buffer(&preview, wanted.0, wanted.1) {
        eprintln!("could not present the first frame of the next room: {e}");
    }
    win.set_target_fps(60);
    // The game draws its own cursor (object 125); show only that one.
    win.set_cursor_visibility(false);
    set_native_window_visible(&win, true);
    // Build the new window first, then replace the old one in one move. The
    // old native window is closed by `Window::drop`; keeping it around (as an
    // "offscreen" retired window) left the previous map's title and message
    // frame visible as an extra OS window.
    *window.lock() = Some(win);
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The game boots into the room order's first entry, not slot 0: the order
    // starts at "Monkey Story" and slot 0 is "Monkey Cage". `FUN_004b0e78`
    // returns `*DAT_006c73f4`, the first entry.
    // The first non-flag argument is the game data's path, the second is the
    // room to start in; flags are read wherever they appear. Parsing the flags
    // from skip(2) made every flag-only command line a silent no-op —
    // `--sweep=3` with no path fell into the windowed path and hung.
    let mut headless: Option<u32> = None;
    let mut png: Option<(String, u32)> = None;
    let mut click: Option<(f64, f64)> = None;
    let mut typed: Option<String> = None;
    let mut typed_at: Option<usize> = None;
    let mut message_shot: Option<String> = None;
    let mut scripted_clicks: Vec<(u32, f64, f64)> = Vec::new();
    let mut scripted_holds: Vec<(u32, u32, u32)> = Vec::new();
    let mut frames_dir: Option<String> = None;
    let mut frames_every: u32 = 1;
    let mut keymap = false;
    let mut sweep: Option<u32> = None;
    let mut positional: Vec<String> = Vec::new();
    for arg in std::env::args().skip(1) {
        if let Some(rest) = arg.strip_prefix("--headless=") {
            headless = rest.parse().ok();
        } else if let Some(rest) = arg.strip_prefix("--png=") {
            let mut it = rest.splitn(2, ':');
            let path = it.next().unwrap_or_default().to_string();
            let scale = it.next().and_then(|v| v.parse().ok()).unwrap_or(1);
            png = Some((path, scale));
        } else if let Some(rest) = arg.strip_prefix("--message-shot=") {
            message_shot = Some(rest.to_string());
        } else if let Some(rest) = arg.strip_prefix("--type=") {
            typed = Some(rest.to_string());
        } else if let Some(rest) = arg.strip_prefix("--type-at=") {
            typed_at = rest.parse().ok();
        } else if let Some(rest) = arg.strip_prefix("--click-at=") {
            let mut parts = rest.splitn(2, ':');
            if let (Some(frame), Some(point)) = (parts.next(), parts.next()) {
                let mut xy = point.split(',');
                if let (Some(x), Some(y), Ok(frame)) = (xy.next(), xy.next(), frame.parse::<u32>())
                {
                    if let (Ok(x), Ok(y)) = (x.parse(), y.parse()) {
                        scripted_clicks.push((frame, x, y));
                    }
                }
            }
        } else if let Some(rest) = arg.strip_prefix("--hold=") {
            let parts: Vec<&str> = rest.split(':').collect();
            if parts.len() == 3 {
                if let (Ok(key), Ok(from), Ok(to)) =
                    (parts[0].parse(), parts[1].parse(), parts[2].parse())
                {
                    scripted_holds.push((key, from, to));
                }
            }
        } else if let Some(rest) = arg.strip_prefix("--click=") {
            let mut it = rest.split(',');
            if let (Some(x), Some(y)) = (it.next(), it.next()) {
                if let (Ok(x), Ok(y)) = (x.parse(), y.parse()) {
                    click = Some((x, y));
                }
            }
        } else if let Some(rest) = arg.strip_prefix("--sweep=") {
            sweep = rest.parse().ok();
        } else if let Some(rest) = arg.strip_prefix("--frames-dir=") {
            frames_dir = Some(rest.to_string());
        } else if let Some(rest) = arg.strip_prefix("--frames-every=") {
            frames_every = rest.parse().unwrap_or(1).max(1);
        } else if arg == "--keymap" {
            keymap = true;
        } else if !arg.starts_with("--") {
            positional.push(arg);
        }
    }
    let path = match positional.first() {
        Some(p) => std::path::PathBuf::from(p),
        None => exe_path(),
    };
    let room_arg = positional.get(1).cloned().unwrap_or_default();
    // `--script=FILE`: a JSON trace of scripted input, one object per line or
    // a single array. Entries: {"frame":N,"click":[x,y]}, {"frame":N,"key":
    // "RIGHT","until":M}. The same trace drives both sides of a parity run:
    // this port headlessly, the original under Wine through a replay driver.
    if let Some(path) = std::env::args().find(|a| a.starts_with("--script=")) {
        let file = path.trim_start_matches("--script=");
        let text = std::fs::read_to_string(file)?;
        let json = text.trim_start_matches(char::is_whitespace);
        for cap in json.split('{').skip(1) {
            let obj = &cap[..cap.find('}').unwrap_or(cap.len())];
            let num = |key: &str| -> Option<u32> {
                let idx = obj.find(&format!("\"{key}\""))?;
                let rest = &obj[idx..];
                let digits: String = rest.chars().skip_while(|c| !c.is_ascii_digit() && *c != '-').take_while(|c| c.is_ascii_digit() || *c == '-').collect();
                digits.parse().ok()
            };
            let frame = num("frame");
            let Some(frame) = frame else { continue };
            if let Some(click) = obj.contains("\"click\"").then_some(()) {
                // "click":[x,y]
                if let Some(arr) = obj.split("\"click\"").nth(1).and_then(|s| s.split('[').nth(1)).and_then(|s| s.split(']').next()) {
                    let nums: Vec<f64> = arr.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                    if nums.len() == 2 {
                        scripted_clicks.push((frame, nums[0], nums[1]));
                    }
                }
                let _ = click;
            }
            if obj.contains("\"key\"") {
                if let Some(name) = obj.split("\"key\"").nth(1).and_then(|s| s.split('"').nth(1)) {
                    if let Some((_, vk)) = keys::TABLE.iter().find(|(k, _)| format!("{k:?}").eq_ignore_ascii_case(name)) {
                        let until = num("until").unwrap_or(frame + 1);
                        scripted_holds.push((*vk, frame, until));
                    }
                }
            }
        }
    }
    // `--keymap`: the keys the game's events bind, against the front end's
    // table. A bound key with no entry is a key that silently does nothing.
    if keymap {
        let (game, _stream) = mkboot::load(&path)?;
        let mut bound: std::collections::BTreeMap<u32, usize> = std::collections::BTreeMap::new();
        for o in game.objects.iter().flatten() {
            for e in &o.events {
                if matches!(e.group, 5 | 9 | 10) {
                    *bound.entry(e.kind as u32).or_insert(0) += 1;
                }
            }
        }
        let mapped: std::collections::BTreeSet<u32> =
            keys::TABLE.iter().map(|(_, vk)| *vk).collect();
        let mut unbound = Vec::new();
        for (code, count) in &bound {
            if code == &0 {
                continue;
            }
            let front_end = if mapped.contains(code) { "yes" } else { "NO" };
            if front_end == "NO" {
                unbound.push(*code);
            }
            println!("{code}\t{count}\t{front_end}");
        }
        println!(
            "# {} keys bound, {} mapped by the front end",
            bound.len(),
            mapped.len()
        );
        if !unbound.is_empty() {
            eprintln!("keys the game binds but the front end cannot send: {unbound:?}");
            return Ok(());
        }
        return Ok(());
    }
    if let Some(n) = sweep {
        let (game, _stream) = mkboot::load(&path)?;
        let runs = sweep::sweep(&game, n);
        sweep::report(&runs, n);
        return Ok(());
    }

    eprintln!("reading {}", path.display());
    let (game, _stream) = mkboot::load(&path)?;
    let textures = mkboot::textures(&game);
    let backgrounds = mkboot::backgrounds(&game);
    let slot = if room_arg.is_empty() {
        game.room_order
            .first()
            .copied()
            .map(|s| s as usize)
            .unwrap_or(0)
    } else {
        mkboot::room_slot(&game, &room_arg).ok_or_else(|| format!("no room named {room_arg}"))?
    };
    // A real output device when the platform has one; the runtime then plays
    // the game's music and effects instead of recording that it was asked to.
    #[cfg(feature = "real")]
    let mut audio: Option<Box<dyn gmrt::audio::Backend>> = match gmsnd::backend_rodio::RodioBackend::new() {
        Some(backend) => {
            eprintln!("audio: an output device was opened");
            Some(Box::new(backend))
        }
        None => {
            eprintln!("audio: no output device; sounds are recorded, not played");
            None
        }
    };
    #[cfg(not(feature = "real"))]
    let mut audio: Option<Box<dyn gmrt::audio::Backend>> = {
        eprintln!("audio: built without the rodio backend; sounds are recorded, not played");
        None
    };
    let mut scene = Scene::enter(&game, slot, &textures, &backgrounds, Vec::new(), true, &mut audio, None, None)?;
    eprintln!(
        "{}: {}x{}, {} instances, {} objects, {} sprites",
        scene.name,
        scene.room_width,
        scene.room_height,
        scene.world.count(),
        game.objects.len(),
        game.sprites.len()
    );

    let window = match headless {
        Some(_) => None,
        None => {
            let mut win = Box::new(Window::new(
                &window_title(&scene.caption),
                scene.surface.0 as usize,
                scene.surface.1 as usize,
                window_options(),
            )?);
            win.set_target_fps(60);
            // The game draws its own cursor (object 125); the OS pointer would
            // otherwise sit on top of it.
            win.set_cursor_visibility(false);
            Some(win)
        }
    };
    // The message host draws into the same buffer and presents through the same
    // window, because it is called from inside the frame that is running.
    let shared = messages::Shared {
        window: std::sync::Arc::new(parking_lot::Mutex::new(window)),
        buffer: std::sync::Arc::new(parking_lot::Mutex::new(vec![
            0u32;
            (scene.surface.0 * scene.surface.1)
                as usize
        ])),
        size: std::sync::Arc::new(parking_lot::Mutex::new(scene.surface)),
        shot: std::sync::Arc::new(parking_lot::Mutex::new(message_shot)),
        fonts: std::sync::Arc::new(mkboot::fonts(&game)),
        backgrounds: std::sync::Arc::new(backgrounds.clone()),
        style: std::sync::Arc::new(parking_lot::Mutex::new(gmrt::message::Style::default())),
    };
    scene.world.messages = Box::new(messages::WindowHost::new(shared.clone()));
    let window = &shared.window;
    let mut frames_run = 0u32;
    let mut last = Instant::now();
    let mut prev_mouse_down = [false; 3];

    loop {
        {
            let window = window.lock();
            if let Some(win) = window.as_ref() {
                // Escape belongs to the game: it closes an open window, or
                // reaches the game's own Escape binding when none is open. It
                // must not end the process; the window's own close control does
                // that.
                if !win.is_open() {
                    break;
                }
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
                // Do not tear the current room down for a target the room table
                // does not contain. The table is sparse; a bad `room_goto` must be
                // reported, not turned into a half-destroyed scene whose next
                // draw asks for a room that is not there.
                if !room_is_live(&game, slot) {
                    eprintln!("room change to {slot} skipped: that room slot is empty");
                } else {
                    // A loaded save travels with the handover. `game_load` could only
                    // set the target room; its instance dump is applied after the new
                    // room's own Create/Room Start, so the save wins over the room's
                    // defaults.
                    let pending_load = scene.world.pending_load.take();
                    let carried_input = held_input(&scene.world.input);
                    // The message host belongs to the binary, not to a room.
                    // `Scene::enter` builds a fresh World with the headless
                    // AutoHost; taking that one instead of the old host turned
                    // every message after the first room change into an instant
                    // auto-answer (NPC chat and the death panel flashed past).
                    let carried_messages = carry_messages(&mut scene.world);
                    // The runner tears the room down (Room End, then every Destroy
                    // event) and carries the persistent instances into the new room.
                    let _ = mkboot::end_room(&mut scene.world, false);
                    let carried = scene.world.take_persistent();
                    // The runner's globals persist across room changes: lives, score
                    // and health belong to the game, not the room. Losing them reset
                    // lives to 0, which opened the game's own anticheat gates (a
                    // fresh `lives` reads 0, and `if lives < 1` is its hacked-lives
                    // check) and rickrolled the room.
                    let (lives, score, health) = (scene.world.lives, scene.world.score, scene.world.health);
                    let globals = scene.world.globals.clone();
                    audio = Some(scene.world.audio_for_handover());
                    match Scene::enter(&game, slot, &textures, &backgrounds, carried, false, &mut audio, Some((lives, score, health, globals)), Some(carried_messages)) {
                        Ok(mut next) => {
                            // `enter` already seeded these before Create/Room Start;
                            // keep the assignment for clarity and for callers that
                            // change globals while the scene is being built.
                            next.world.lives = lives;
                            next.world.score = score;
                            next.world.health = health;
                            if let Some(save) = pending_load {
                                next.world.pending_load = Some(save);
                                next.world.apply_pending_load();
                            }
                            scene = next;
                            scene.world.input = carried_input;
                            *shared.size.lock() = scene.surface;
                            shared.buffer.lock().clear();
                            shared
                                .buffer
                                .lock()
                                .resize((scene.surface.0 * scene.surface.1) as usize, 0);
                            apply_scene_window(window, &scene.caption, scene.surface, &scene.renderer.canvas)?;
                        }
                        Err(e) => eprintln!("room change to {slot} failed: {e}"),
                    }
                }
        }

        // `game_restart`/`action_restart_game`: start over from the first
        // room with fresh globals. This used to set `world.restart` and then
        // nothing in the binary ever read it, so the game's Restart button did
        // nothing.
        if scene.world.restart {
            scene.world.restart = false;
            let carried_input = held_input(&scene.world.input);
            // Restart is a room change too: keep the player-facing host.
            let carried_messages = carry_messages(&mut scene.world);
            let _ = mkboot::end_room(&mut scene.world, false);
            let _ = scene.world.take_persistent();
            audio = Some(scene.world.audio_for_handover());
            let first = game.room_order.first().copied().unwrap_or(0) as usize;
            match Scene::enter(&game, first, &textures, &backgrounds, Vec::new(), true, &mut audio, None, Some(carried_messages)) {
                Ok(next) => {
                    scene = next;
                    scene.world.input = carried_input;
                    *shared.size.lock() = scene.surface;
                    shared.buffer.lock().clear();
                    shared
                        .buffer
                        .lock()
                        .resize((scene.surface.0 * scene.surface.1) as usize, 0);
                    // Keep the physical mouse state: clearing it made a Restart
                    // click look like a fresh press in the title room.
                    apply_scene_window(window, &scene.caption, scene.surface, &scene.renderer.canvas)?;
                }
                Err(e) => eprintln!("game restart to room {first} failed: {e}"),
            }
        }
        // `game_end`/`action_end_game`: fire Game End and close the window.
        // The flag was likewise only written, never consumed, so Quit did
        // nothing in the port.
        if scene.world.quit {
            let _ = mkboot::end_room(&mut scene.world, true);
            break;
        }

        // The frame follows the camera after the Draw events and presents the
        // list through it. Keep the renderer's rect in sync for mouse mapping,
        // including a frame that warped before presentation.
        scene.renderer.view = scene.world.views.draw_rect()
            .map(|_| ViewRect::of(&scene.world.views.list[0]));

        let mut input = Input::empty();
        // The window is locked only long enough to read it: the frame that
        // follows may show a message box, and the host takes the same lock.
        {
            let window_guard = window.lock();
            if let Some(win) = window_guard.as_ref() {
                // Every key the game binds, not a handful: the game's own events
                // use the whole keyboard (arrows, letters, function keys, numpad,
                // insert/delete/home/end/page keys), and `--keymap` prints the
                // table against them.
                for key in win.get_keys() {
                    if let Some(code) = keys::vk_code(key) {
                        input.keys.push(code);
                    }
                }
                // The window knows the edges itself, and passes them on. A
                // key that is already in the held list is not a new edge even
                // when minifb reports it as pressed: on macOS `get_keys()`
                // starts reporting the key one update before its
                // `get_keys_pressed` edge, and the frame loop ALSO derives an
                // edge from the held list. Passing both fired every key press
                // twice; on Escape that toggled the menu open and straight
                // shut again. A genuinely tapped key that is already released
                // is not in `held`, so it still gets its edge.
                let held = input.keys.clone();
                let shift = win.is_key_down(Key::LeftShift) || win.is_key_down(Key::RightShift);
                for key in win.get_keys_pressed(minifb::KeyRepeat::No) {
                    if let Some(code) = keys::vk_code(key) {
                        if is_new_press(&held, code) {
                            input.pressed.push(code);
                        }
                    }
                    if let Some(ch) = keys::typed_char(key, shift) {
                        input.chars.push(ch as u32);
                    }
                }
                for key in win.get_keys_released() {
                    if let Some(code) = keys::vk_code(key) {
                        input.released.push(code);
                    }
                }
                if let Some((x, y)) = win.get_mouse_pos(MouseMode::Discard) {
                    // Window pixels -> world coordinates through the view's
                    // inverse, so the game's mouse events see room coords the
                    // way GM's own mouse_x/mouse_y do.
                    let (wx, wy) = match scene.renderer.view.as_ref() {
                        Some(v) => (
                            (x as f64 - v.px) / v.sx + v.x as f64,
                            (y as f64 - v.py) / v.sy + v.y as f64,
                        ),
                        None => (x as f64, y as f64),
                    };
                    input.mouse_x = wx;
                    input.mouse_y = wy;
                }
                if let Some((_, y)) = win.get_scroll_wheel() {
                    if y > 0.0 {
                        input.wheel_up = true;
                    } else if y < 0.0 {
                        input.wheel_down = true;
                    }
                }
                let mut down = [false; 3];
                for (button, id) in [
                    (MouseButton::Left, 0usize),
                    (MouseButton::Right, 1),
                    (MouseButton::Middle, 2),
                ] {
                    if win.get_mouse_down(button) {
                        input.mouse.push(id as u32);
                        down[id] = true;
                    }
                }
                // minifb exposes only the level, not the edges, so the press/
                // release edges are computed here against the previous frame —
                // the same set the scripted harness feeds, and what the game's
                // buttons (Left Pressed, kind 4) listen for.
                for id in 0..3 {
                    if down[id] && !prev_mouse_down[id] {
                        input.mouse_pressed.push(id as u32);
                    }
                    if !down[id] && prev_mouse_down[id] {
                        input.mouse_released.push(id as u32);
                    }
                    prev_mouse_down[id] = down[id];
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
            // after, which is what the game's buttons watch for. The click's
            // coordinates are canvas-space; the view's inverse maps them to
            // the room coords the game's mouse events read.
            if (2..6).contains(&frames_run) {
                let (wx, wy) = match scene.renderer.view.as_ref() {
                    Some(v) => ((x - v.px) / v.sx + v.x as f64, (y - v.py) / v.sy + v.y as f64),
                    None => (x, y),
                };
                input.mouse_x = wx;
                input.mouse_y = wy;
                input.mouse.push(0);
            }
        }
        // The scripted player: clicks at their frames, and keys held over a range
        // of frames, which is how the game's own movement and menus are driven.
        for (frame, x, y) in &scripted_clicks {
            if (*frame..frame + 4).contains(&frames_run) {
                let (wx, wy) = match scene.renderer.view.as_ref() {
                    Some(v) => ((*x - v.px) / v.sx + v.x as f64, (*y - v.py) / v.sy + v.y as f64),
                    None => (*x, *y),
                };
                input.mouse_x = wx;
                input.mouse_y = wy;
                input.mouse.push(0);
                if frames_run == *frame {
                    input.mouse_pressed.push(0);
                }
            }
        }
        for (key, from, to) in &scripted_holds {
            if (*from..*to).contains(&frames_run) {
                input.keys.push(*key);
                if frames_run == *from {
                    input.pressed.push(*key);
                }
            } else if frames_run == *to {
                input.released.push(*key);
            }
        }

        // GM8 draw order: clear colour, behind layers, then the frame's draw
        // ops (tiles ride inside the frame's draw pass, depth-sorted). The
        // behind layers are handed to the frame instead of drawn here: they
        // must use the camera the frame follows, not the one left over from
        // the previous frame.
        //
        // The room table is sparse, so repair a stale slot by the scene's name
        // before it reaches the room lookup. This is the path the crash report
        // hit: an empty slot reached `game.rooms[slot].as_ref().expect(...)`.
        if game.rooms.get(scene.slot).and_then(|r| r.as_ref()).is_none() {
            if let Some(live) = game
                .rooms
                .iter()
                .position(|r| r.as_ref().map(|r| r.name == scene.name).unwrap_or(false))
            {
                eprintln!(
                    "room slot {} is empty; continuing in {live} ({})",
                    scene.slot, scene.name
                );
                scene.slot = live;
            }
        }
        let room = room_ref(&game, scene.slot, &scene.name);
        let colour = room.colour;
        let layers = room.backgrounds.clone();
        scene.renderer.room(colour, &scene.backgrounds);
        let background = FrameBackground {
            colour,
            layers: &layers,
            room: (scene.room_width, scene.room_height),
        };
        frame_with_background(
            &mut scene.world,
            &mut scene.renderer,
            &input,
            (scene.room_width, scene.room_height),
            Some(background),
        )?;
        scene.renderer.layers(
            false,
            &layers,
            &scene.backgrounds,
            (scene.room_width, scene.room_height),
        );
        frames_run += 1;

        // A parity run's frame series: every Nth frame lands in frames_dir
        // as frame_%04d.png, so the differential diff has a per-frame record.
        if let Some(dir) = frames_dir.as_ref() {
            if frames_run % frames_every == 0 {
                let path = format!("{dir}/frame_{:04}.png", frames_run);
                let _ = scene.renderer.canvas.save_png(&path, 1);
            }
        }

        // The canvas is BGRA bytes; minifb wants 0RGB u32.
        let px = &scene.renderer.canvas.pixels;
        {
            let mut buffer = shared.buffer.lock();
            for i in 0..buffer.len() {
                let b = px[i * 4] as u32;
                let g = px[i * 4 + 1] as u32;
                let r = px[i * 4 + 2] as u32;
                buffer[i] = (r << 16) | (g << 8) | b;
            }
        }
        let mut window_mutex = window.lock();
        if let Some(win) = window_mutex.as_mut() {
            let buffer = shared.buffer.lock();
            win.update_with_buffer(&buffer, scene.surface.0 as usize, scene.surface.1 as usize)?;
        }

        // Pace to the room's own speed, which the runner reads per room.
        let speed = room.speed.max(1) as u64;
        let seat = Duration::from_millis(1000 / speed);
        if last.elapsed() < seat {
            std::thread::sleep(seat - last.elapsed());
        }
        last = Instant::now();
    }

    if let Some((path, scale)) = png.as_ref() {
        scene.renderer.canvas.save_png(path, *scale)?;
        eprintln!("wrote {path} at {scale}x");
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

/// The room the current scene is playing. The room table is sparse (the
/// shipped data has empty slots), so a slot is only an index, not a promise:
/// fall back to the scene's own name, then to any live room, instead of
/// panicking through `expect` on an empty slot. A bad slot in `Scene` must not
/// take the process down after the game has already started.
fn room_ref<'a>(game: &'a mkboot::Game, slot: usize, name: &str) -> &'a gmdata::room::Room {
    game.rooms
        .get(slot)
        .and_then(|r| r.as_ref())
        .or_else(|| game.rooms.iter().flatten().find(|r| r.name == name))
        .or_else(|| game.rooms.iter().flatten().next())
        .expect("the game has no rooms")
}

/// Is there a room in this table slot? The table is sparse, so a valid index
/// is not the same thing as a live room.
fn room_is_live(game: &mkboot::Game, slot: usize) -> bool {
    game.rooms.get(slot).and_then(|r| r.as_ref()).is_some()
}

/// Is this reported key press a new edge? A key that is already in the held
/// list is not: `frame::set_input` derives that edge from the held list itself.
/// minifb reports `get_keys()` a frame before `get_keys_pressed()` on macOS, so
/// accepting both fired every keystroke twice; on Escape that ran the menu
/// toggle open and straight shut again. A tapped key that is already released
/// is absent from the held list, so its edge survives.
fn is_new_press(held: &[u32], code: u32) -> bool {
    !held.contains(&code)
}

#[cfg(test)]
mod tests {
    use super::{
        display_caption, held_input, is_new_press, present_buffer, room_ref, window_options,
        window_title,
    };
    use gmrt::frame::Input;

    /// Kills: letting a newly created room window show its own uninitialised
    /// (gray) backing until the next frame. `Scene::enter` has already drawn
    /// the destination's clear colour and behind layers; that canvas is what
    /// the replacement window must present before it is swapped in.
    #[test]
    fn the_replacement_window_starts_with_the_rooms_picture() {
        let mut canvas = gmgfx::canvas::Canvas::new(2, 1);
        // Canvas is BGRA: blue, green.
        canvas.pixels[0..8].copy_from_slice(&[255, 0, 0, 255, 0, 255, 0, 255]);
        let buffer = present_buffer(&canvas, (2, 1));
        assert_eq!(buffer, vec![0x0000_00ff, 0x0000_ff00]);
    }

    /// Kills: indexing `game.rooms[slot]` and unwrapping the Option. The room
    /// table is sparse (8 of the shipped 86 slots are empty), so a scene whose
    /// slot no longer names a room took the process down with
    /// `Option::expect` before it could fall back. The scene's name is the
    /// identity that survives; the slot is only a hint.
    #[test]
    fn an_empty_room_slot_uses_the_scenes_room_instead_of_panicking() {
        let path = gmdata::fixtures::executable().expect("fixture present (G1: no vacuous skips)");
        let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("the game");
        let gap = game
            .rooms
            .iter()
            .position(|r| r.is_none())
            .expect("the shipped room table has empty slots");
        let chosen = room_ref(&game, gap, "Monkey Cage");
        assert_eq!(chosen.name, "Monkey Cage");
        assert!(!super::room_is_live(&game, gap));
        let live = game.rooms.iter().position(|r| r.is_some()).expect("a live room");
        assert!(super::room_is_live(&game, live));
    }

    /// Kills: a room change or restart rebuilding the window with a different
    /// z-order policy. This build is a normal window, not an always-on-top
    /// overlay.
    #[test]
    fn every_window_is_created_as_a_normal_window() {
        assert!(!window_options().topmost);
    }

    /// Kills: a title that names only the game, or only the map.
    #[test]
    fn the_title_names_the_game_and_the_map() {
        assert_eq!(
            window_title("Monkey Cage: Nub Hunting Ground"),
            "MonkeyStory - Monkey Cage: Nub Hunting Ground"
        );
    }

    /// Kills: rebuilding the next room with an empty input state, so the Up
    /// key that is still physically held on the portal frame became a fresh
    /// press in the destination and fired its return portal.
    #[test]
    fn a_held_key_crosses_a_room_without_its_press_edge() {
        let held = Input {
            keys: vec![38],
            pressed: vec![38],
            released: vec![39],
            mouse: vec![0],
            mouse_pressed: vec![0],
            mouse_released: vec![1],
            mouse_x: 320.0,
            mouse_y: 240.0,
            ..Input::empty()
        };
        let carried = held_input(&held);
        assert_eq!(carried.keys, vec![38], "the held key survives");
        assert_eq!(carried.mouse, vec![0], "the held button survives");
        assert_eq!((carried.mouse_x, carried.mouse_y), (320.0, 240.0));
        assert!(carried.pressed.is_empty(), "but it is not a new press");
        assert!(carried.released.is_empty(), "nor a release");
        assert!(carried.mouse_pressed.is_empty());
        assert!(carried.mouse_released.is_empty());
    }

    /// Kills: accepting both minifb's delayed `get_keys_pressed` edge and the
    /// edge the runtime derives from the held list, which opened the menu and
    /// immediately closed it on a single Escape press.
    #[test]
    fn a_held_key_does_not_get_a_second_press_edge() {
        assert!(!is_new_press(&[27], 27), "held Escape is not a second press");
        assert!(!is_new_press(&[39], 39), "held Right is not a second press");
        assert!(is_new_press(&[], 27), "a tapped Escape still gets its edge");
        assert!(is_new_press(&[39], 27), "another held key does not mask Escape");
    }
    /// Kills: taking the message host from the *new* room (which is always the
    /// headless AutoHost) instead of carrying the window host out of the old
    /// one. After the first portal, NPC chat and the death panel answered
    /// themselves and disappeared before the player could see them.
    #[test]
    fn the_player_message_host_survives_a_room_change() {
        let mut old = gmrt::world::World::default();
        old.messages = Box::new(gmrt::message::ScriptedHost::new(vec![2]));
        let carried = super::carry_messages(&mut old);
        // The old world got a headless host, and the carried one still has the
        // player's scripted answer.
        assert_eq!(
            old.messages.ask(&gmrt::message::Message::message("old")),
            gmrt::message::Answer::button(1),
            "the torn-down room gets a headless host"
        );
        let mut new = gmrt::world::World::default();
        new.messages = carried;
        assert_eq!(
            new.messages.ask(&gmrt::message::Message::message("new")),
            gmrt::message::Answer::button(2),
            "the player-facing host crosses into the next room"
        );
    }


    /// Kills: using a room caption the data itself reuses. The town's record
    /// says "Monkey Cage", so the title bar never showed the town's name;
    /// its resource name is `MonkeyCageCity`.
    #[test]
    fn a_generic_caption_falls_back_to_the_room_name() {
        assert_eq!(display_caption("MonkeyCageCity", "Monkey Cage"), "MonkeyCageCity");
        assert_eq!(
            display_caption("Monkey Cage", "Monkey Cage: Nub Hunting Ground"),
            "Monkey Cage: Nub Hunting Ground"
        );
        assert_eq!(display_caption("MonkeyWood", "Monkey Wood"), "Monkey Wood");
    }

}
