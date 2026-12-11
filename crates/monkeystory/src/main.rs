//! The playable binary: a window over the ported runtime.
//!
//! Usage: monkeystory [path-to-MonkeyStoryv400.exe] [room-name] [--headless=N] [--load=save-name]
//!
//! `--load=NAME` issues the game's own `game_load` after boot, so a scenario
//! save made by `gmrt/examples/scenario_probe.rs` can drive the real front end.
//!
//! The room is drawn through its first view when it declares one, so the window
//! is the view's port (640x550 for the cage) rather than the whole 1300-pixel
//! room. Room changes from the game's own GML rebuild the world, run the new
//! room's creation code and resize the window to the new port.

mod debug_hud;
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
/// then the one in Downloads, which is where it usually lives on a Mac.
/// Either the extracted gamedata tree (preferred) or the original executable
/// inside/near it works.
fn exe_path() -> std::path::PathBuf {
    // The first argument that is not a flag: `--headless=30` is not a path, and
    // taking it as one broke every flag-only command line.
    if let Some(arg) = std::env::args().skip(1).find(|a| !a.starts_with("--")) {
        return std::path::PathBuf::from(arg);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for candidate in [
                // Extracted tree first (docs/gamedata-tree.md): no PE
                // container decode, duplicate payloads already shared. A
                // directory only counts when it is actually a tree
                // (index.bin) — an empty/mis-nested gamedata/ must not
                // shadow the exe fallback below.
                dir.join("../Resources/gamedata"),
                dir.join("gamedata"),
                dir.join("../Resources/gamedata/MonkeyStoryv400.exe"),
                dir.join("gamedata/MonkeyStoryv400.exe"),
                dir.join("MonkeyStoryv400.exe"),
            ] {
                let is_tree = candidate.is_dir()
                    && (candidate.join("index.bin").is_file()
                        || candidate.join("gamedata/index.bin").is_file());
                if candidate.is_file() || is_tree {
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
    backgrounds: std::sync::Arc<gmgfx::texture::BackgroundTable>,
}

impl Scene {
    fn enter(
        game: &mkboot::Game,
        slot: usize,
        textures: &std::sync::Arc<gmgfx::texture::SpriteTable>,
        backgrounds: &std::sync::Arc<gmgfx::texture::BackgroundTable>,
        carried: Vec<gmrt::instance::Instance>,
        first_boot: bool,
        audio: &mut Option<Box<dyn gmrt::audio::Backend>>,
        globals: Option<(f64, f64, f64, std::collections::HashMap<String, gmvm::value::Value>, u32)>,
        draw: Option<gmrt::draw::State>,
        messages: Option<Box<dyn gmrt::message::MessageHost>>,
    ) -> Result<Scene, Box<dyn std::error::Error>> {
        Self::enter_with(
            game, slot, textures, backgrounds, carried, first_boot, audio, globals, draw, messages, None, None,
        )
    }

    /// The same entry, reusing the outgoing room's canvas allocation (E2): a
    /// door between two rooms used to allocate and zero another 1.17 MB
    /// surface.
    #[allow(clippy::too_many_arguments)]
    fn enter_reusing(
        game: &mkboot::Game,
        slot: usize,
        textures: &std::sync::Arc<gmgfx::texture::SpriteTable>,
        backgrounds: &std::sync::Arc<gmgfx::texture::BackgroundTable>,
        carried: Vec<gmrt::instance::Instance>,
        first_boot: bool,
        audio: &mut Option<Box<dyn gmrt::audio::Backend>>,
        globals: Option<(f64, f64, f64, std::collections::HashMap<String, gmvm::value::Value>, u32)>,
        draw: Option<gmrt::draw::State>,
        messages: Option<Box<dyn gmrt::message::MessageHost>>,
        canvas: gmgfx::canvas::Canvas,
    ) -> Result<Scene, Box<dyn std::error::Error>> {
        Self::enter_with(
            game, slot, textures, backgrounds, carried, first_boot, audio, globals, draw, messages, None,
            Some(canvas),
        )
    }

    /// A `game_load` handover. The runner's reload state (`-300` ->
    /// `FUN_0053e51c` -> `FUN_004e58c5`) rebuilds the saved room straight from
    /// the dump: it dispatches no Room End, runs no room creation code and no
    /// Create/Room Start, and carries no instance in from the room being left.
    /// Entering the room normally and applying the dump afterwards runs all of
    /// them, and their side effects survive the dump.
    fn enter_loaded(
        game: &mkboot::Game,
        slot: usize,
        textures: &std::sync::Arc<gmgfx::texture::SpriteTable>,
        backgrounds: &std::sync::Arc<gmgfx::texture::BackgroundTable>,
        save: gmrt::save::Save,
        rng: u32,
        draw: Option<gmrt::draw::State>,
        audio: &mut Option<Box<dyn gmrt::audio::Backend>>,
        messages: Option<Box<dyn gmrt::message::MessageHost>>,
    ) -> Result<Scene, Box<dyn std::error::Error>> {
        Self::enter_with(
            game, slot, textures, backgrounds, Vec::new(), false, audio, None, draw, messages, Some((save, rng)), None,
        )
    }

    /// `enter_loaded`, reusing the outgoing room's canvas (E2).
    #[allow(clippy::too_many_arguments)]
    fn enter_loaded_reusing(
        game: &mkboot::Game,
        slot: usize,
        textures: &std::sync::Arc<gmgfx::texture::SpriteTable>,
        backgrounds: &std::sync::Arc<gmgfx::texture::BackgroundTable>,
        save: gmrt::save::Save,
        rng: u32,
        draw: Option<gmrt::draw::State>,
        audio: &mut Option<Box<dyn gmrt::audio::Backend>>,
        messages: Option<Box<dyn gmrt::message::MessageHost>>,
        canvas: gmgfx::canvas::Canvas,
    ) -> Result<Scene, Box<dyn std::error::Error>> {
        Self::enter_with(
            game, slot, textures, backgrounds, Vec::new(), false, audio, None, draw, messages,
            Some((save, rng)), Some(canvas),
        )
    }

    fn enter_with(
        game: &mkboot::Game,
        slot: usize,
        textures: &std::sync::Arc<gmgfx::texture::SpriteTable>,
        backgrounds: &std::sync::Arc<gmgfx::texture::BackgroundTable>,
        carried: Vec<gmrt::instance::Instance>,
        first_boot: bool,
        audio: &mut Option<Box<dyn gmrt::audio::Backend>>,
        globals: Option<(f64, f64, f64, std::collections::HashMap<String, gmvm::value::Value>, u32)>,
        draw: Option<gmrt::draw::State>,
        // The player-facing message host must be in the World before the room's
        // creation code runs: the Inputname room's creation code calls
        // `get_string`, and a host assigned only after `start_with` would have
        // already auto-answered it.
        messages: Option<Box<dyn gmrt::message::MessageHost>>,
        load: Option<(gmrt::save::Save, u32)>,
        canvas: Option<gmgfx::canvas::Canvas>,
    ) -> Result<Scene, Box<dyn std::error::Error>> {
        let room = game
            .rooms
            .get(slot)
            .and_then(|r| r.as_ref())
            .ok_or_else(|| format!("room slot {slot} is empty"))?;
        let mut world = mkboot::world_with(game, room, carried)?;
        // `room` is a game-wide variable: room_restart, room_goto_next and
        // room_previous all read it. Without this it stayed None (and read as
        // room 0), so a restart jumped to the title and `next` was always
        // measured from the title's slot.
        world.current_room = Some(slot as i32);
        // The runner's draw state is process-global: colour, font, alignment
        // and alpha are the same globals that survive a frame, and neither a
        // room entry nor `game_load` writes them. This World is new, so carry
        // the outgoing values in before Create/Room Start can read them.
        if let Some(draw) = draw {
            world.draw.state = draw;
        }
        // The runner's music is a device-level player: it keeps going across a
        // room change, so the same backend is handed to each room's world.
        if let Some(backend) = audio.take() {
            world.audio = backend;
        }
        if let Some(messages) = messages {
            world.messages = messages;
        }
        if let Some((save, rng)) = load {
            // DAT_00589008 is process-global and the reload path
            // (`FUN_004e5b10`, `FUN_0053e51c` -> `FUN_004e58c5`) never writes
            // it; the MSAV has no RNG field, so a load keeps the live sequence.
            world.rng = rng;
            // The reload path (`FUN_0053e51c` -> `FUN_004e58c5`) rebuilds the
            // saved room from its own dump: no Room End, no room creation
            // code, no Create/Room Start. Running them and applying the dump
            // afterwards leaves their side effects (music, spawns, messages)
            // in a scene the runner restores silently.
            let save_room = save.room;
            world.pending_load = Some(save);
            if !world.apply_pending_load() {
                return Err(format!("the save names room {save_room}, not {slot}").into());
            }
        } else {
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
            // The room's Create/Room Start events read the runner's globals. On a
            // room change those must already be the outgoing room's values: Monkey's
            // Room Start only restores health when `lives >= 1`, and `draw.bars`
            // spawns Antihackr when `lives < 1`. Setting them after `start_with`
            // (as the first version did) ran every start event against a fresh
            // world's zeroed globals.
            if let Some((lives, score, health, globals, rng)) = globals {
                world.lives = lives;
                world.score = score;
                world.health = health;
                // DAT_00589008 is a process-global LCG: the runner never resets
                // it on a room change, so a fresh World's rng=0 made the first
                // dice roll in every room a guaranteed success. Seed it before
                // Create/Room Start, which can call `random` themselves.
                world.rng = rng;
                // `global.hprand` and the other explicit globals belong to the
                // game, not the room, and the incoming room's Create/Room Start
                // events may read them.
                world.globals = globals;
            }
            // The loader's order (`FUN_0053dcf8`): Create events, Game Start on a
            // fresh boot, the room's own creation code, then Room Start. The
            // game's Game Start sets the runner's lives (Prep:
            // `action_set_life 1`), which the anticheat checks read.
            mkboot::start_with(&mut world, room, fresh_boot)?;
        }
        let views = gmrt::view::Views::from_room(room);
        let surface = views.surface(room.width, room.height);
        let mut renderer = match canvas {
            Some(canvas) => {
                let mut reused = FrameRenderer::blank();
                reused.canvas = canvas;
                reused.capture_into(&world, surface.0, surface.1);
                reused
            }
            None => FrameRenderer::capture(&world, surface.0, surface.1),
        };
        // Share the decoded sprite map: cloning it copied 121 MB of pixels on
        // every room change, which is what made a map transition spike memory.
        renderer.textures = std::sync::Arc::clone(textures);
        renderer.fonts = mkboot::fonts(game);
        renderer.view = views.draw_rect().map(|_| ViewRect::of(&views.list[0]));
        // GM8 draw order: clear colour, behind layers, then the draw pass —
        // tiles and instances depth-sorted together by the frame loop.
        renderer.room(room.colour, backgrounds);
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
            backgrounds: std::sync::Arc::clone(backgrounds),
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

/// The runner's `game_restart` handover (`FUN_0053e810` reads -200 and runs
/// `FUN_0053e4c0` -> `FUN_0053e404`). The teardown is `FUN_0053e270(1)`:
/// Room End and Game End to every live instance, unlike a room change's
/// `FUN_0053e270(0)`, which fires only Room End. It then frees every room and
/// drops the persistent copies it collected; `FUN_0053e404` zeroes the
/// score/lives/health globals, reseeds the RNG and reloads the room order's
/// head with `FUN_0053dcf8(first, 1)` — a fresh boot, Game Start included.
/// The -200 path never writes the draw globals, so they cross the restart the
/// same way they cross a room change.
fn restart_scene(
    game: &mkboot::Game,
    world: &mut gmrt::world::World,
    textures: &std::sync::Arc<gmgfx::texture::SpriteTable>,
    backgrounds: &std::sync::Arc<gmgfx::texture::BackgroundTable>,
    audio: &mut Option<Box<dyn gmrt::audio::Backend>>,
    messages: Option<Box<dyn gmrt::message::MessageHost>>,
) -> Result<Scene, Box<dyn std::error::Error>> {
    let _ = mkboot::end_room(world, true);
    let _ = world.take_persistent();
    // `FUN_0053e404` calls `FUN_00403364`, reseeding from the clock. The
    // port's deterministic boot uses seed 0, so a fresh World (rng 0) is the
    // equivalent restart; the sequence starts over either way.
    *audio = Some(world.audio_for_handover());
    let draw = world.draw.state.clone();
    let first = game.room_order.first().copied().unwrap_or(0) as usize;
    Scene::enter(game, first, textures, backgrounds, Vec::new(), true, audio, None, Some(draw), messages)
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
        metal_view_draw(win);
        win.set_title(&window_title(caption));
    }
    Ok(())
}

/// The 0RGB buffer minifb presents, from the canvas's BGRA bytes. `Scene::enter`
/// has already composed the room's clear colour and its behind layers, so this
/// is the first real picture of the destination.
fn present_buffer(canvas: &gmgfx::canvas::Canvas, surface: (u32, u32)) -> Vec<u32> {
    let mut buffer = vec![0u32; (surface.0 * surface.1) as usize];
    gmgfx::canvas::bgra_to_0rgb(&canvas.pixels, &mut buffer, surface.0 as usize);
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

/// Cap minifb's Metal view to the presentation rate.
///
/// minifb 0.28 builds an `MTKView` for the macOS window and lets its display
/// link run at the screen's rate (60 Hz, or higher on ProMotion), independent
/// of `set_target_fps`. That method only throttles event polling, so the game
/// loop can step at the room's 30 Hz while the display presents at 60. The
/// MTKView is the only subview of minifb's content view; set its preferred
/// rate directly. Selector support is checked so this is safe if minifb
/// changes its view hierarchy.
/// Pass 23 (A6): tell the MTKView's layer that frames arrive one at a
/// time, not in batches, and that its drawable lives only for the draw.
/// `presentsWithTransaction = NO` removes the implicit transaction
/// coalescing CAMetalLayer otherwise applies between `draw` and the
/// display link (extra latency, no benefit for a paused on-demand view);
/// `framebufferOnly = YES` (the MTKView default) lets the driver keep the
/// drawable in tile memory. Both are layer properties set through KVC
/// (`setValue:forKey:`) so a missing layer is a no-op, guarded by
/// `respondsToSelector:` like the other Metal helpers. Set once at window
/// creation, next to `cap_metal_view_fps`. Unverifiable off macOS (the
/// Linux VM cannot compile this), labelled as such in the pass-23 docs.
#[cfg(target_os = "macos")]
fn metal_layer_on_demand(win: &Window) {
    use std::ffi::{c_char, c_void};

    #[link(name = "objc")]
    extern "C" {
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
        fn objc_getClass(name: *const c_char) -> *mut c_void;
    }

    type IdMsg = unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void;
    type IdStrMsg = unsafe extern "C" fn(*mut c_void, *mut c_void, *const c_char) -> *mut c_void;
    type BoolStrMsg = unsafe extern "C" fn(*mut c_void, *mut c_void, i8) -> *mut c_void;
    type BoolRetMsg = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i8;
    type VoidTwoId = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void);

    unsafe {
        let view = metal_view(win);
        if view.is_null() {
            return;
        }
        let send_id: IdMsg = std::mem::transmute(objc_msgSend as *const ());
        let send_id_str: IdStrMsg = std::mem::transmute(objc_msgSend as *const ());
        let send_bool_ret: BoolRetMsg = std::mem::transmute(objc_msgSend as *const ());
        let send_bool_class: BoolStrMsg = std::mem::transmute(objc_msgSend as *const ());
        let send_void_two: VoidTwoId = std::mem::transmute(objc_msgSend as *const ());
        let sel = |name: &[u8]| sel_registerName(name.as_ptr() as *const c_char);
        let layer = send_id(view, sel(b"layer\0"));
        if layer.is_null() {
            eprintln!("metal: MTKView has no layer; A6 flags skipped");
            return;
        }
        let set_value = sel(b"setValue:forKey:\0");
        if send_bool_ret(layer, sel(b"respondsToSelector:\0"), set_value) == 0 {
            return;
        }
        let ns_class = objc_getClass(b"NSString\0".as_ptr() as *const c_char);
        let num_class = objc_getClass(b"NSNumber\0".as_ptr() as *const c_char);
        if ns_class.is_null() || num_class.is_null() {
            return;
        }
        let number_with_bool = sel(b"numberWithBool:\0");
        let yes = send_bool_class(num_class, number_with_bool, 1);
        let no = send_bool_class(num_class, number_with_bool, 0);
        if yes.is_null() || no.is_null() {
            return;
        }
        let string_sel = sel(b"stringWithUTF8String:\0");
        let mk_key = |name: *const c_char| send_id_str(ns_class, string_sel, name);
        let tx_key = mk_key(b"presentsWithTransaction\0".as_ptr() as *const c_char);
        let fb_key = mk_key(b"framebufferOnly\0".as_ptr() as *const c_char);
        if tx_key.is_null() || fb_key.is_null() {
            return;
        }
        send_void_two(layer, set_value, no, tx_key);
        send_void_two(layer, set_value, yes, fb_key);
        eprintln!("metal: A6 layer flags set (presentsWithTransaction=NO, framebufferOnly=YES)");
    }
}

#[cfg(target_os = "macos")]
fn cap_metal_view_fps(win: &Window, fps: i64) {
    use std::ffi::{c_char, c_void};

    #[link(name = "objc")]
    extern "C" {
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
    }

    type BoolMsg = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i8;
    type VoidMsg = unsafe extern "C" fn(*mut c_void, *mut c_void, i64);

    unsafe {
        let view = metal_view(win);
        if view.is_null() {
            return;
        }
        let send_bool: BoolMsg = std::mem::transmute(objc_msgSend as *const ());
        let send_void: VoidMsg = std::mem::transmute(objc_msgSend as *const ());
        let sel = |name: &[u8]| sel_registerName(name.as_ptr() as *const c_char);
        let set_sel = sel(b"setPreferredFramesPerSecond:\0");
        if send_bool(view, sel(b"respondsToSelector:\0"), set_sel) != 0 {
            send_void(view, set_sel, fps);
        }
    }
}

/// The `MTKView` minifb presents the window through, or null when the view
/// hierarchy is not the one minifb 0.28 builds. The content view it makes is a
/// plain `NSView` whose only subview is the Metal view; that subview is the one
/// that owns the display link and does the drawing.
#[cfg(target_os = "macos")]
fn metal_view(win: &Window) -> *mut std::ffi::c_void {
    use std::ffi::{c_char, c_void};

    #[link(name = "objc")]
    extern "C" {
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
    }

    type IdMsg = unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void;
    type CountMsg = unsafe extern "C" fn(*mut c_void, *mut c_void) -> usize;
    type IndexMsg = unsafe extern "C" fn(*mut c_void, *mut c_void, usize) -> *mut c_void;
    type BoolMsg = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i8;

    unsafe {
        let window = win.get_window_handle();
        if window.is_null() {
            return std::ptr::null_mut();
        }
        let send_id: IdMsg = std::mem::transmute(objc_msgSend as *const ());
        let send_count: CountMsg = std::mem::transmute(objc_msgSend as *const ());
        let send_index: IndexMsg = std::mem::transmute(objc_msgSend as *const ());
        let send_bool: BoolMsg = std::mem::transmute(objc_msgSend as *const ());
        let sel = |name: &[u8]| sel_registerName(name.as_ptr() as *const c_char);

        let content = send_id(window, sel(b"contentView\0"));
        if content.is_null() {
            return std::ptr::null_mut();
        }
        let subviews = send_id(content, sel(b"subviews\0"));
        if subviews.is_null() {
            return std::ptr::null_mut();
        }
        let count = send_count(subviews, sel(b"count\0"));
        let responds = sel(b"respondsToSelector:\0");
        // Only an `MTKView` answers `setPaused:`, which is what tells the Metal
        // view apart from any other subview minifb or AppKit may add.
        let paused = sel(b"setPaused:\0");
        for i in 0..count {
            let view = send_index(subviews, sel(b"objectAtIndex:\0"), i);
            if !view.is_null() && send_bool(view, responds, paused) != 0 {
                return view;
            }
        }
        std::ptr::null_mut()
    }
}

/// Stop the Metal view redrawing frames that are already on screen.
///
/// The game steps at the room's own speed (30), so the display link used to
/// re-upload and blit a buffer that had not changed on every other refresh:
/// `update_with_buffer` only stores the buffer pointer and marks the view, and
/// the link redraws whatever is there. Pausing the view and sending it `draw`
/// once after each present leaves one upload and one blit per produced frame.
/// The picture cannot change, because the draws this removes were of the pixels
/// already on screen.
///
/// `MONKEYSTORY_METAL_DISPLAY_LINK=1` leaves the view running at the screen
/// rate, in case a paused view ever fails to paint on some machine: that mode
/// pays for the redundant draws but repaints unconditionally.
#[cfg(target_os = "macos")]
fn metal_view_on_demand(win: &Window) {
    use std::ffi::{c_char, c_void};

    #[link(name = "objc")]
    extern "C" {
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
    }

    type VoidBoolMsg = unsafe extern "C" fn(*mut c_void, *mut c_void, i8);
    type BoolGet = unsafe extern "C" fn(*mut c_void, *mut c_void) -> i8;
    type IdGet = unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void;
    type I64Get = unsafe extern "C" fn(*mut c_void, *mut c_void) -> i64;

    if std::env::var_os("MONKEYSTORY_METAL_DISPLAY_LINK").is_some() {
        eprintln!("metal: display link left running (MONKEYSTORY_METAL_DISPLAY_LINK)");
        return;
    }
    unsafe {
        let view = metal_view(win);
        if view.is_null() {
            // The window is not the one minifb 0.28 builds. Say so: this is
            // the difference between "redraws were cut" and "redraws are
            // still at the screen rate", which cannot be seen from outside.
            eprintln!("metal: no MTKView on this window; the display link still redraws");
            return;
        }
        let send: VoidBoolMsg = std::mem::transmute(objc_msgSend as *const ());
        let send_bool: BoolGet = std::mem::transmute(objc_msgSend as *const ());
        let send_id: IdGet = std::mem::transmute(objc_msgSend as *const ());
        let send_i64: I64Get = std::mem::transmute(objc_msgSend as *const ());
        let sel = |name: &[u8]| sel_registerName(name.as_ptr() as *const c_char);
        send(view, sel(b"setPaused:\0"), 1);
        let class = send_id(view, sel(b"className\0"));
        let utf8 = if class.is_null() {
            std::ptr::null()
        } else {
            send_id(class, sel(b"UTF8String\0")) as *const c_char
        };
        let name = if utf8.is_null() {
            "?".to_string()
        } else {
            std::ffi::CStr::from_ptr(utf8).to_string_lossy().into_owned()
        };
        // `isPaused` is read back rather than assumed: a selector that did not
        // take leaves the link running, and the window would otherwise look
        // exactly like a paused one from the outside.
        eprintln!(
            "metal: {name} paused={} preferredFps={}: one upload and one draw per produced frame",
            send_bool(view, sel(b"isPaused\0")),
            send_i64(view, sel(b"preferredFramesPerSecond\0")),
        );
    }
}

/// Draw the paused Metal view once, after a new buffer has been handed to the
/// window. `MTKView` requires `paused` for an immediate `draw`; a view that was
/// never paused ignores the extra draw harmlessly.
#[cfg(target_os = "macos")]
fn metal_view_draw(win: &Window) -> bool {
    use std::ffi::{c_char, c_void};

    #[link(name = "objc")]
    extern "C" {
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
    }

    type VoidMsg = unsafe extern "C" fn(*mut c_void, *mut c_void);
    type IdMsg = unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void;

    unsafe {
        let view = metal_view(win);
        if view.is_null() {
            // No MTKView to draw into (a minifb hierarchy change): the display
            // link is presumably still running and will present the buffer
            // itself, so there is nothing to lose.
            return true;
        }
        // A paused MTKView only paints when it has a drawable; right after
        // window creation `currentDrawable` can still be nil, and minifb's
        // `drawInMTKView` then returns without presenting (its render pass
        // descriptor is nil). Report that as a lost draw so the caller does
        // not record the fingerprint as presented: with the A3/pass-23
        // skips armed, a lost first present was never retried and the
        // window stayed blank at the title forever (audio fine, `--debug`
        // unaffected because it disarms the skips and re-presents).
        let send_id: IdMsg = std::mem::transmute(objc_msgSend as *const ());
        if send_id(view, sel_registerName(b"currentDrawable\0".as_ptr() as *const c_char)).is_null()
        {
            return false;
        }
        let send: VoidMsg = std::mem::transmute(objc_msgSend as *const ());
        send(view, sel_registerName(b"draw\0".as_ptr() as *const c_char));
        true
    }
}

#[cfg(not(target_os = "macos"))]
fn metal_layer_on_demand(_win: &Window) {}

#[cfg(not(target_os = "macos"))]
fn cap_metal_view_fps(_win: &Window, _fps: i64) {}

#[cfg(not(target_os = "macos"))]
fn metal_view_on_demand(_win: &Window) {}

#[cfg(not(target_os = "macos"))]
fn metal_view_draw(_win: &Window) -> bool {
    // No paused Metal view off macOS: the platform present always lands.
    true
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
    metal_view_draw(&win);
    // The loop below steps at the room's own speed (30), as the original
    // does, and presents each new frame once: see `metal_view_on_demand`.
    // `set_target_fps` only throttles event polling, and the display-link cap
    // stays for the mode where the view is left running at the screen rate.
    win.set_target_fps(60);
    cap_metal_view_fps(&win, 60);
    metal_layer_on_demand(&win);
    metal_view_on_demand(&win);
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

/// Tag the main thread QOS_CLASS_USER_INTERACTIVE (pass 22, verified
/// against Codebuff deep-research rank 5): on Apple Silicon this keeps the
/// simulation/present thread on performance cores and out of App Nap /
/// CLPC downclocking during the ~20 ms idle tail of each 33 ms frame.
/// pthread_set_qos_class_self_np is a direct libc call; the failure mode
/// of calling it (EPERM after pthread_setschedparam, which this process
/// never does) is ignored. Main thread only: the rayon pools gate
/// themselves per pass 19, and the report's worker tagging is left to the
/// Mac profiling session.
#[cfg(target_os = "macos")]
fn claim_user_interactive_qos() {
    extern "C" {
        fn pthread_set_qos_class_self_np(qos_class: i32, relative_priority: i32) -> i32;
    }
    // QOS_CLASS_USER_INTERACTIVE
    unsafe {
        let _ = pthread_set_qos_class_self_np(0x21, 0);
    }
}

#[cfg(not(target_os = "macos"))]
fn claim_user_interactive_qos() {}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    claim_user_interactive_qos();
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
    let mut load_save: Option<String> = None;
    let mut frames_dir: Option<String> = None;
    let mut frames_every: u32 = 1;
    let mut keymap = false;
    let mut debug = false;
    let mut logstats = false;
    let mut sweep: Option<u32> = None;
    let mut positional: Vec<String> = Vec::new();
    for arg in std::env::args().skip(1) {
        if let Some(rest) = arg.strip_prefix("--headless=") {
            headless = Some(rest.parse().map_err(|e| format!("--headless={rest}: {e}"))?);
        } else if let Some(rest) = arg.strip_prefix("--png=") {
            let mut it = rest.splitn(2, ':');
            let path = it.next().unwrap_or_default().to_string();
            let scale = match it.next() {
                Some(v) => v.parse().map_err(|e| format!("--png scale {v}: {e}"))?,
                None => 1,
            };
            png = Some((path, scale));
        } else if let Some(rest) = arg.strip_prefix("--message-shot=") {
            message_shot = Some(rest.to_string());
        } else if let Some(rest) = arg.strip_prefix("--type=") {
            typed = Some(rest.to_string());
        } else if let Some(rest) = arg.strip_prefix("--type-at=") {
            typed_at = Some(rest.parse().map_err(|e| format!("--type-at={rest}: {e}"))?);
        } else if let Some(rest) = arg.strip_prefix("--click-at=") {
            let (frame, point) = rest.split_once(':').ok_or_else(|| format!("--click-at={rest}: expected frame:x,y"))?;
            let mut xy = point.split(',');
            let (x, y) = match (xy.next(), xy.next()) {
                (Some(x), Some(y)) => (
                    x.parse::<f64>().map_err(|e| format!("--click-at x {x}: {e}"))?,
                    y.parse::<f64>().map_err(|e| format!("--click-at y {y}: {e}"))?,
                ),
                _ => return Err(format!("--click-at={rest}: expected frame:x,y").into()),
            };
            let frame = frame.parse::<u32>().map_err(|e| format!("--click-at frame {frame}: {e}"))?;
            scripted_clicks.push((frame, x, y));
        } else if let Some(rest) = arg.strip_prefix("--hold=") {
            let parts: Vec<&str> = rest.split(':').collect();
            if parts.len() != 3 {
                return Err(format!("--hold={rest}: expected key:from:to").into());
            }
            scripted_holds.push((
                parts[0].parse::<u32>().map_err(|e| format!("--hold key: {e}"))?,
                parts[1].parse::<u32>().map_err(|e| format!("--hold from: {e}"))?,
                parts[2].parse::<u32>().map_err(|e| format!("--hold to: {e}"))?,
            ));
        } else if let Some(rest) = arg.strip_prefix("--click=") {
            let (x, y) = rest.split_once(',').ok_or_else(|| format!("--click={rest}: expected x,y"))?;
            click = Some((
                x.parse::<f64>().map_err(|e| format!("--click x: {e}"))?,
                y.parse::<f64>().map_err(|e| format!("--click y: {e}"))?,
            ));
        } else if let Some(rest) = arg.strip_prefix("--load=") {
            // Drive a save scenario through the real binary: boot the title,
            // issue the game's own `game_load`, and let the loop's room-change
            // path apply the dump exactly as a player's Load click would.
            load_save = Some(rest.to_string());
        } else if let Some(rest) = arg.strip_prefix("--sweep=") {
            sweep = Some(rest.parse().map_err(|e| format!("--sweep={rest}: {e}"))?);
        } else if let Some(rest) = arg.strip_prefix("--frames-dir=") {
            frames_dir = Some(rest.to_string());
        } else if let Some(rest) = arg.strip_prefix("--frames-every=") {
            frames_every = rest.parse::<u32>().map_err(|e| format!("--frames-every={rest}: {e}"))?.max(1);
        } else if arg == "--keymap" {
            keymap = true;
        } else if arg == "--debug" {
            debug = true;
        } else if arg == "--logstats" {
            logstats = true;
        } else if !arg.starts_with("--") {
            positional.push(arg);
        } else {
            // A mistyped harness flag used to fall through to the windowed
            // path and hang forever. Fail at the command line instead.
            return Err(format!("unknown argument: {arg}").into());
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
        // E4: the container is released record by record as it decodes.
        let game = mkboot::load_path(&path)?;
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
        // E4: the container is released record by record as it decodes.
        let game = mkboot::load_path(&path)?;
        let runs = sweep::sweep(&game, n);
        sweep::report(&runs, n);
        return Ok(());
    }

    eprintln!("reading {}", path.display());
    // E4: the container is released record by record as it decodes, so the raw
    // payloads never sit beside the decoded game.
    let mut game = mkboot::load_path(&path)?;
    let textures = std::sync::Arc::new(mkboot::textures(&game).into());
    let backgrounds = std::sync::Arc::new(mkboot::backgrounds(&game).into());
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
    let mut scene = Scene::enter(&game, slot, &textures, &backgrounds, Vec::new(), true, &mut audio, None, None, None)?;
    // The first scene built the world and warmed every per-game cache; the
    // runtime now works from the shared texture/sound tables, so Game's own
    // payload references can go (see `Game::shed_payloads`).
    game.shed_payloads();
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
            // 30 game steps per second, one presented frame each: see the
            // note on `metal_view_on_demand`.
            win.set_target_fps(60);
            cap_metal_view_fps(&win, 60);
    metal_layer_on_demand(&win);
            // Present the title's already-composed canvas before pausing the
            // view, exactly like `resize_window`'s preview: `Scene::enter`
            // composed it, and a paused view's first manual `draw` can race
            // the window's first drawable (nil -> lost draw -> blank window
            // once the A3/pass-23 skips take over). Pre-pause, the display
            // link picks the buffer up unconditionally.
            {
                let preview = present_buffer(&scene.renderer.canvas, scene.surface);
                let _ = win.update_with_buffer(&preview, scene.surface.0 as usize, scene.surface.1 as usize);
            }
            metal_view_on_demand(&win);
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
        backgrounds: std::sync::Arc::clone(&backgrounds),
        style: std::sync::Arc::new(parking_lot::Mutex::new(gmrt::message::Style::default())),
    };
    scene.world.messages = Box::new(messages::WindowHost::new(shared.clone()));
    if let Some(name) = load_save {
        let answer = gmrt::builtins::call(
            &mut scene.world,
            "game_load",
            &[gmvm::value::Value::Str(name.as_str().into())],
        )?;
        eprintln!("loading {name}: {answer:?}, room change {:?}", scene.world.room_change);
        if scene.world.pending_load.is_none() {
            return Err(format!("--load={name}: no save was found in {}", scene.world.audio_dir.display()).into());
        }
    }
    let window = &shared.window;
    let mut frames_run = 0u32;
    // The game steps at the room's own speed; the deadline carries forward
    // rather than being re-based on "now" every iteration. Re-basing let each
    // sleep's overshoot accumulate, which walked the 30 Hz writes across the
    // display's 16.7 ms refresh grid: some frames landed on the grid and were
    // shown for two refreshes, others fell just past it and lasted three.
    let mut next_step = Instant::now();
    let mut prev_mouse_down = [false; 3];

    // One input buffer for the whole run: `clear()` keeps the eight small
    // tables' capacity between frames; building a fresh `Input` reallocated
    // all eight every step.
    let mut input = Input::empty();
    // `--debug`: the overlay sampler. Enabling phase timing here (rather
    // than via the environment) is what makes the phase lines appear;
    // the HUD module documents exactly what each number is and is not.
    let mut hud = if debug {
        gmrt::timing::enable();
        Some(debug_hud::Hud::new())
    } else {
        None
    };
    // `--logstats`: the same sampler's stderr line every 500 ms, but no
    // overlay stamp. Because `hud` stays `None`, both the pass-23
    // pre-raster skip and the pass-21 A3 skip stay armed -- `--debug`
    // disarms them (a skip would freeze the stamped numbers), which
    // makes the `--debug` line useless for measuring the idle-title win.
    // This mode exists to measure exactly that win without Activity
    // Monitor: cpu%/rss/sim/present/skip come from the same getrusage
    // sampler the overlay uses.
    let mut stats_hud = if logstats && !debug {
        gmrt::timing::enable();
        Some(debug_hud::Hud::new())
    } else {
        None
    };
    // A3 (pass 21): the fingerprint of the last canvas actually uploaded,
    // and the surface it was uploaded at. The title room's composed canvas
    // is byte-identical between idle frames (99.7% of 300 settled frames on
    // the VM probe; Monkey Cage 0%, it always animates), so re-converting
    // and re-uploading the same pixels every 1/30 s is pure waste there.
    // Skipped only when the overlay is off -- the `--debug` HUD stamps the
    // buffer after conversion, so its numbers would freeze -- and a room
    // change clears it (the buffer is resized/cleared there), forcing the
    // new room's first picture through. The fingerprint itself costs
    // ~0.3-0.5 ms on the VM at these sizes; the cage pays it on every frame
    // and never skips, a few percent of its present, for the title idle
    // win. Input still pumps every iteration above regardless.
    let mut last_presented: Option<(u64, (u32, u32))> = None;
    // When the last present actually landed on screen. Bounded self-heal:
    // even an identical frame is re-presented once a second, so a lost
    // draw can never blank the window for longer than that.
    let mut last_present_instant = Instant::now();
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
                    // A silent skip stranded the player in the old room with
                    // the pending warp already consumed. The room table is
                    // sparse, so an invalid target is a real error (G1), not
                    // something to log and carry on from.
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!("room change to {slot} failed: that room slot is empty"),
                    )
                    .into());
                } else {
                    // A loaded save travels with the handover. The runner keeps
                    // one room-state word, so a warp and a `game_load` cannot
                    // both be pending: the later request replaces the earlier.
                    // The dump applies only when it names the room being
                    // entered; a warp requested after the load wins and the
                    // dump is dropped.
                    let pending_load = scene.world.pending_load.take();
                    let loaded = pending_load.filter(|save| save.room == slot as i32);
                    // The new room's entry reset cleared the runner's tables
                    // (`FUN_00513eb8`); whatever the outgoing room still held
                    // down is stale there until it is released and pressed
                    // again. Carry that state to the new world below.
                    let outgoing_input = scene.world.input.clone();
                    // The message host belongs to the binary, not to a room.
                    // `Scene::enter` builds a fresh World with the headless
                    // AutoHost; taking that one instead of the old host turned
                    // every message after the first room change into an instant
                    // auto-answer (NPC chat and the death panel flashed past).
                    let carried_messages = carry_messages(&mut scene.world);
                    // The runner's draw state is process-global; a new room's
                    // World starts at the defaults unless it is carried.
                    let draw = scene.world.draw.state.clone();
                    let next = if let Some(save) = loaded {
                        // The reload path rebuilds the room from the dump; see
                        // `Scene::enter_loaded`.
                        audio = Some(scene.world.audio_for_handover());
                        // E2: hand the outgoing canvas over instead of letting the
                        // new scene allocate and zero another full surface. A
                        // failed entry restores a buffer of the scene's own size.
                        let canvas = std::mem::replace(
                            &mut scene.renderer.canvas,
                            gmgfx::canvas::Canvas::new(0, 0),
                        );
                        match Scene::enter_loaded_reusing(
                            &game, slot, &textures, &backgrounds, save, scene.world.rng, Some(draw),
                            &mut audio, Some(carried_messages), canvas,
                        ) {
                            Ok(next) => Ok(next),
                            Err(e) => {
                                scene.renderer.canvas =
                                    gmgfx::canvas::Canvas::new(scene.surface.0, scene.surface.1);
                                Err(e)
                            }
                        }
                    } else {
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
                        let rng = scene.world.rng;
                        audio = Some(scene.world.audio_for_handover());
                        let canvas = std::mem::replace(
                            &mut scene.renderer.canvas,
                            gmgfx::canvas::Canvas::new(0, 0),
                        );
                        Scene::enter_reusing(&game, slot, &textures, &backgrounds, carried, false, &mut audio, Some((lives, score, health, globals, rng)), Some(draw), Some(carried_messages), canvas)
                            .map_err(|e| {
                                scene.renderer.canvas =
                                    gmgfx::canvas::Canvas::new(scene.surface.0, scene.surface.1);
                                e
                            })
                            .map(|mut next| {
                                // `enter` already seeded these before Create/Room Start;
                                // keep the assignment for clarity and for callers that
                                // change globals while the scene is being built.
                                next.world.lives = lives;
                                next.world.score = score;
                                next.world.health = health;
                                next
                            })
                    };
                    match next {
                        Ok(next) => {
                            scene = next;
                            scene.world.stale_held_input(&outgoing_input);
                            *shared.size.lock() = scene.surface;
                            last_presented = None;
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
            // Restart is a room change too: keep the player-facing host, and
            // treat the keys still down as stale in the first room.
            let outgoing_input = scene.world.input.clone();
            let carried_messages = carry_messages(&mut scene.world);
            let first = game.room_order.first().copied().unwrap_or(0) as usize;
            match restart_scene(&game, &mut scene.world, &textures, &backgrounds, &mut audio, Some(carried_messages)) {
                Ok(next) => {
                    scene = next;
                    scene.world.stale_held_input(&outgoing_input);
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

        input.clear();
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
            // Iterate characters, not UTF-8 bytes: a non-ASCII name used to
            // type two garbage glyphs for `é` and advance the cursor by five.
            if let Some(ch) = idx.checked_sub(start).and_then(|i| name.chars().nth(i)) {
                let code = ch as u32;
                input.chars.push(code);
                // A keystroke is also a key: GM's keyboard events carry the
                // virtual key code, which for a letter is its uppercase ASCII.
                if ch.is_ascii() {
                    input.keys.push((ch as u8).to_ascii_uppercase() as u32);
                }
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
        let work_started = Instant::now();
        let colour = room.colour;
        // The layers stay borrowed from the game's room record (E3): cloning
        // them every frame allocated a fresh vector to draw and immediately
        // drop.
        // No per-frame clear fill here: `present` inside the frame fills the
        // clear colour and draws the behind layers, so filling again here
        // was a second full-canvas pass every frame. A frame that warps
        // before presentation returns without composing the canvas, though,
        // so it still needs the fill (then the foreground layers below paint
        // over it) rather than presenting the previous frame. `frame_presented`
        // distinguishes that from a warp after presentation (Animation End),
        // whose finished picture must be kept. The background textures were
        // installed once by `Scene::enter`'s `room()` call.
        let background = FrameBackground {
            colour,
            layers: &room.backgrounds,
            room: (scene.room_width, scene.room_height),
        };
        // Pass 23 pre-raster skip, armed only with the HUD overlay off
        // (mirrors the A3 fingerprint gate below: HUD stamps are display-
        // only post-present work, never baked into the signature, so a
        // skip under --debug would freeze the numbers). Set every frame
        // so toggling the overlay takes effect immediately.
        scene.world.skip_signature = hud.is_none();
        frame_with_background(
            &mut scene.world,
            &mut scene.renderer,
            &input,
            (scene.room_width, scene.room_height),
            Some(background),
        )?;
        if scene.world.frame_skipped {
            // Pass 23: canvas already holds this exact frame (foreground
            // layers included from the rasterised frame).
        } else if !scene.world.frame_presented {
            scene.renderer.canvas.fill_gm_colour(colour);
        }
        if !scene.world.frame_skipped {
            scene.renderer.layers(
            false,
            &room.backgrounds,
            &scene.backgrounds,
            (scene.room_width, scene.room_height),
            );
        }
        frames_run += 1;

        // A parity run's frame series: every Nth frame lands in frames_dir
        // as frame_%04d.png, so the differential diff has a per-frame record.
        if let Some(dir) = frames_dir.as_ref() {
            if frames_run % frames_every == 0 {
                let path = format!("{dir}/frame_{:04}.png", frames_run);
                let _ = scene.renderer.canvas.save_png(&path, 1);
            }
        }

        // A3 skip (pass 21): with the overlay off, a canvas byte-identical
        // to the one already uploaded at this surface size needs neither
        // the BGRA->0RGB conversion nor the window upload. The fingerprint
        // is computed once here and reused to record the present below, so
        // a changed frame pays it once (cage: every frame) and an unchanged
        // frame (title idle: ~99.7% settled) pays only the hash.
        let presented_fp = if hud.is_none() {
            Some((scene.renderer.canvas.fingerprint(), scene.surface))
        } else {
            None
        };
        let skip_present = presented_fp.is_some()
            && last_presented == presented_fp
            && last_present_instant.elapsed() < Duration::from_millis(1000);
        let mut presented = false;
        if !skip_present {
            // The canvas is BGRA bytes; minifb wants 0RGB u32.
            let px = &scene.renderer.canvas.pixels;
            {
                let mut buffer = shared.buffer.lock();
                gmgfx::canvas::bgra_to_0rgb(px, &mut buffer, scene.surface.0 as usize);
            }
            // Stamp the cached `--debug` HUD lines (from the previous tick's
            // window roll) onto this frame's buffer, before the present.
            // Every frame, before the present, is what keeps the overlay
            // visible -- the old shape ticked after the present and
            // presented a stamped clone as a second present, which the next
            // clean present erased one frame later ("drawn over
            // constantly"). One tick per frame, after the present, keeps
            // the work/present accounting exactly as it was; the stamped
            // lines refresh within one frame of a roll.
            if let Some(h) = hud.as_ref() {
                let mut buffer = shared.buffer.lock();
                h.stamp(&mut buffer, scene.surface.0 as usize, scene.surface.1 as usize);
            }
            let mut window_mutex = window.lock();
            if let Some(win) = window_mutex.as_mut() {
                let buffer = shared.buffer.lock();
                win.update_with_buffer(&buffer, scene.surface.0 as usize, scene.surface.1 as usize)?;
                if metal_view_draw(win) {
                    presented = true;
                } else {
                    // Lost first draw (no drawable yet, blank-screen bug):
                    // leave `last_presented` unset so the next frame presents
                    // again instead of skipping into a permanent blank.
                    eprintln!("metal: present draw lost (no drawable); retrying next frame");
                }
            }
            if presented {
                last_presented = presented_fp;
                last_present_instant = Instant::now();
            }
        } else {
            presented = true;
        }
        // A pass-23 raster skip (frame_skipped) also lands in A3's
        // skip_present (the canvas is unchanged, so its fingerprint is
        // unchanged), so either flag means this iteration painted nothing.
        let skipped_frame = scene.world.frame_skipped || skip_present;
        if let Some(h) = hud.as_mut() {
            h.tick(work_started.elapsed(), presented, scene.world.count(), scene.world.draw.ops.len() + scene.world.draw.overlay.len(), skipped_frame);
        } else if let Some(h) = stats_hud.as_mut() {
            h.tick(work_started.elapsed(), presented, scene.world.count(), scene.world.draw.ops.len() + scene.world.draw.overlay.len(), skipped_frame);
        }

        // Pace to the room's own speed, which the runner reads per room.
        //
        // Whole milliseconds are not a step: 1000/30 truncated to 33 ms runs
        // the game at 30.3 steps a second instead of 30, and that 1% excess
        // beats against the 60 Hz display -- two steps take 66 ms instead of
        // the 66.67 ms of two refreshes, so roughly every 25 frames one is
        // shown for three refreshes. Nanoseconds keep the seat exactly 1/30 s.
        // The deadline accumulates, so with an exact seat the write phase
        // relative to the refresh grid holds at two refreshes per frame.
        let speed = room.speed.max(1) as u64;
        let seat = Duration::from_nanos(1_000_000_000 / speed);
        next_step += seat;
        let now = Instant::now();
        if now < next_step {
            std::thread::sleep(next_step - now);
        } else if now - next_step >= seat {
            // A frame that ran long -- a room change, a message box -- re-anchors
            // the deadline instead of stepping twice to catch up.
            next_step = now;
        }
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
        display_caption, is_new_press, present_buffer, restart_scene, room_ref, window_options,
        window_title, Scene,
    };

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

    /// Kills: rebuilding the destination World with `rng = 0`. The runner's
    /// LCG is process-global, so resetting it made the first `action_if_dice`
    /// roll in every new room a guaranteed success.
    #[test]
    fn a_room_change_carries_the_random_state() {
        let path = gmdata::fixtures::executable().expect("fixture present (G1: no vacuous skips)");
        let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("the game");
        let slot = *game.room_order.first().expect("room order") as usize;
        let room = game.rooms[slot].as_ref().expect("the title room");
        let mut from = mkboot::booted_world(&game, room).expect("a world");
        from.rng = 0x1234_5678;
        let textures: std::sync::Arc<gmgfx::texture::SpriteTable> =
            std::sync::Arc::new(std::collections::BTreeMap::<
                i32,
                Vec<gmgfx::texture::Texture>,
            >::new().into());
        let backgrounds: std::sync::Arc<gmgfx::texture::BackgroundTable> =
            std::sync::Arc::new(
                std::collections::BTreeMap::<u32, gmgfx::texture::Texture>::new().into(),
            );
        let mut audio = None;
        let scene = Scene::enter(
            &game, slot, &textures, &backgrounds, Vec::new(), false, &mut audio,
            Some((from.lives, from.score, from.health, from.globals.clone(), from.rng)), None, None,
        ).expect("the destination scene");
        assert_eq!(scene.world.rng, 0x1234_5678);
    }

    /// Kills: treating a restart as a plain room change. The runner's
    /// `FUN_0053e4c0` calls `FUN_0053e270(1)`, which fires Room End *and*
    /// Game End before every room is freed, and `FUN_0053e404` never writes
    /// the draw globals; a restart therefore keeps the outgoing draw state.
    #[test]
    fn a_restart_fires_game_end_and_keeps_the_draw_state() {
        use gmdata::object::{Action, Event, Object};
        let path = gmdata::fixtures::executable().expect("fixture present (G1: no vacuous skips)");
        let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("the game");
        let object = |name: &str, events: Vec<Event>| Object {
            name: name.into(), f04: 0, f08: false, f09: true, f0c: 0,
            f10: false, f14: u32::MAX, f18: u32::MAX, events,
        };
        let create = |object: u32| Action {
            f04: 0, f08: 0, f0c: 0, bool16: false, bool20: false, bool24: false,
            invert: false, field28: 0, name: "action_create_object".into(),
            code: String::new(), field36: 0, int_params: vec![object],
            field72: u32::MAX, relative: false, negate: false, str_params: vec![],
        };
        let mut old = gmrt::world::World::default();
        old.objects.push(gmrt::world::ObjectDef::from_record(
            "restarting".into(),
            &object("restarting", vec![Event { group: 7, kind: 3, actions: vec![create(1)] }]),
            0.0,
        ));
        old.objects.push(gmrt::world::ObjectDef::from_record(
            "game_end_marker".into(),
            &object("game_end_marker", vec![]),
            0.0,
        ));
        old.sprites.insert(0, gmrt::world::SpriteInfo {
            width: 8.0, height: 8.0, xorigin: 4.0, yorigin: 4.0, masks: vec![], frames: 1,
        });
        old.current_room = Some(0);
        old.create(0);
        old.draw.state.colour = 0x0012_3456;
        old.draw.state.alpha = 0.25;
        old.draw.state.font = 5;
        old.draw.state.halign = 2;
        old.draw.state.valign = 1;
        let textures: std::sync::Arc<gmgfx::texture::SpriteTable> =
            std::sync::Arc::new(std::collections::BTreeMap::<
                i32,
                Vec<gmgfx::texture::Texture>,
            >::new().into());
        let backgrounds: std::sync::Arc<gmgfx::texture::BackgroundTable> =
            std::sync::Arc::new(
                std::collections::BTreeMap::<u32, gmgfx::texture::Texture>::new().into(),
            );
        let mut audio = None;
        let scene = restart_scene(&game, &mut old, &textures, &backgrounds, &mut audio, None)
            .expect("the restarted scene");
        assert!(
            old.live().any(|i| i.object == 1),
            "the restart teardown did not fire Game End (7,3)"
        );
        assert_eq!(scene.world.draw.state.colour, 0x0012_3456, "colour");
        assert_eq!(scene.world.draw.state.alpha, 0.25, "alpha");
        assert_eq!(scene.world.draw.state.font, 5, "font");
        assert_eq!(
            (scene.world.draw.state.halign, scene.world.draw.state.valign),
            (2, 1),
            "alignment"
        );
    }

    /// Kills: rebuilding the destination World with `DrawList::default()`.
    /// The runner's draw state (`DAT_0058d344`/`DAT_0058d348`, font and
    /// alignment) is process-global: room entry and `game_load` never write
    /// it, so the outgoing room's last `draw_set_*` values are live in the
    /// next one.
    #[test]
    fn a_room_change_carries_the_draw_state() {
        let path = gmdata::fixtures::executable().expect("fixture present (G1: no vacuous skips)");
        let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("the game");
        let slot = *game.room_order.first().expect("room order") as usize;
        let room = game.rooms[slot].as_ref().expect("the title room");
        let mut from = mkboot::booted_world(&game, room).expect("a world");
        from.draw.state.colour = 0x0012_3456;
        from.draw.state.alpha = 0.25;
        from.draw.state.font = 5;
        from.draw.state.halign = 2;
        from.draw.state.valign = 1;
        let textures: std::sync::Arc<gmgfx::texture::SpriteTable> =
            std::sync::Arc::new(std::collections::BTreeMap::<
                i32,
                Vec<gmgfx::texture::Texture>,
            >::new().into());
        let backgrounds: std::sync::Arc<gmgfx::texture::BackgroundTable> =
            std::sync::Arc::new(
                std::collections::BTreeMap::<u32, gmgfx::texture::Texture>::new().into(),
            );
        let mut audio = None;
        let scene = Scene::enter(
            &game, slot, &textures, &backgrounds, Vec::new(), false, &mut audio,
            Some((from.lives, from.score, from.health, from.globals.clone(), from.rng)),
            Some(from.draw.state.clone()), None,
        ).expect("the destination scene");
        assert_eq!(scene.world.draw.state.colour, 0x0012_3456, "colour");
        assert_eq!(scene.world.draw.state.alpha, 0.25, "alpha");
        assert_eq!(scene.world.draw.state.font, 5, "font");
        assert_eq!(
            (scene.world.draw.state.halign, scene.world.draw.state.valign),
            (2, 1),
            "alignment"
        );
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

    /// Kills: entering the saved room normally before applying the dump. The
    /// runner's reload state (`-300` -> `FUN_0053e51c` -> `FUN_004e58c5`)
    /// rebuilds the saved room from its own instance list and runs no room
    /// creation code, no Create and no Room Start. The cage's creation code
    /// starts its BGM, so entering it first leaves a sound the save never asked
    /// for.
    #[test]
    fn loading_a_save_does_not_run_the_rooms_creation_code() {
        let path = gmdata::fixtures::executable().expect("fixture present (G1: no vacuous skips)");
        let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("the game");
        let slot = mkboot::room_slot(&game, "Monkey Cage").expect("the cage");
        let room = game.rooms[slot].as_ref().expect("the cage room");
        assert!(room.creation_code.contains("sound_loop"), "fixture: the room starts its music");
        let textures: std::sync::Arc<gmgfx::texture::SpriteTable> =
            std::sync::Arc::new(std::collections::BTreeMap::<
                i32,
                Vec<gmgfx::texture::Texture>,
            >::new().into());
        let backgrounds: std::sync::Arc<gmgfx::texture::BackgroundTable> =
            std::sync::Arc::new(
                std::collections::BTreeMap::<u32, gmgfx::texture::Texture>::new().into(),
            );
        let recorder = gmrt::audio::NullBackend::new();
        let mut audio: Option<Box<dyn gmrt::audio::Backend>> = Some(Box::new(recorder.clone()));
        let save = gmrt::save::Save {
            game_id: game.game_id,
            room: slot as i32,
            transition: 0,
            score: 0.0,
            lives: 1.0,
            health: 100.0,
            frame: 0,
            globals: Vec::new(),
            trailing: [777, 888],
            room_count: 1,
            instances: Vec::new(),
            named_globals: Vec::new(),
            instance_state: Vec::new(),
            string_globals: Vec::new(),
            string_vars: Vec::new(),
        };
        let scene = Scene::enter_loaded(&game, slot, &textures, &backgrounds, save, 0x5EED_1234, None, &mut audio, None)
            .expect("the loaded scene");
        assert_eq!(scene.world.current_room, Some(slot as i32));
        assert_eq!(
            scene.world.rng, 0x5EED_1234,
            "the live LCG state must survive game_load"
        );
        assert!(
            recorder.calls().is_empty(),
            "the room's creation code ran during the load: {:?}",
            recorder.calls()
        );
    }

}
