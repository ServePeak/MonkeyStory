//! The playable binary: a window over the ported runtime.
//!
//! Usage: monkeystory [gamedata-path] [room-name]  (embedded pack when built with MONKEYSTORY_PACK; path = tree dir, .pack file, or exe) [--headless=N] [--load=save-name] [--resolution=1x|2x|dynamic]
//!
//! `--resolution` (and F8 in game) cycle the presentation scale:
//! 1x/Dynamic at the surface size, 2x at double. The sim surface and
//! mouse coordinates never change; only the painted size does.
//!
//! `--load=NAME` issues the game's own `game_load` after boot, so a scenario
//! save made by `gmrt/examples/scenario_probe.rs` can drive the real front end.
//!
//! The room is drawn through its first view when it declares one, so the window
//! is the view's port (640x550 for the cage) rather than the whole 1300-pixel
//! room. Room changes from the game's own GML rebuild the world, run the new
//! room's creation code and resize the window to the new port.

// Windows is a GUI-subsystem binary: double-clicking the exe must not
// spawn a console window next to the game. `windows_console_for_log_flags`
// below re-attaches the parent console (or redirects to a log file) when
// the run actually wants stderr/stdout, so --debug/--logstats and the
// harness flags keep working from a terminal.
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod debug_hud;
mod drive;
mod keys;
mod messages;
mod sweep;

/// Single-owner control for in-game cloud jobs. Closing the browser tab
/// is invisible to the loopback listener, so a worker can sit in the
/// sign-in wait for its full deadline; a retry press must cancel that
/// wait (the worker polls the flag every 10 ms) and own the next job
/// instead of racing a second worker (field report: click after
/// closing the tab looked lost for up to 3 minutes). `generation`
/// stops a superseded worker from clearing the new owner's busy state.
#[derive(Default)]
struct CloudControl {
    state: parking_lot::Mutex<(u64, Option<std::sync::Arc<std::sync::atomic::AtomicBool>>)>,
    status: parking_lot::Mutex<String>,
}

impl CloudControl {
    /// Start a job: cancel any running one, take ownership, publish the
    /// status. Returns this job's cancel flag and generation.
    fn begin(&self, status: &str) -> (std::sync::Arc<std::sync::atomic::AtomicBool>, u64) {
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let mut state = self.state.lock();
        if let Some(prev) = &state.1 {
            prev.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        state.0 += 1;
        state.1 = Some(std::sync::Arc::clone(&cancel));
        let generation = state.0;
        drop(state);
        *self.status.lock() = status.to_string();
        (cancel, generation)
    }

    /// Clear busy state only if `generation` still owns it (a cancelled
    /// worker finishing late must not unbusy its replacement).
    fn finish(&self, generation: u64, status: &str) {
        let mut state = self.state.lock();
        if state.0 == generation {
            state.1 = None;
            *self.status.lock() = status.to_string();
        }
    }

    fn is_busy(&self) -> bool {
        self.state.lock().1.is_some()
    }

    fn status(&self) -> String {
        self.status.lock().clone()
    }
}

/// The window title the player actually sees, with any cloud status
/// appended. Feedback only on stderr is invisible in the GUI exe, which
/// is how a retry press read as a lost click.
fn displayed_title(caption: &str, cloud_status: &str) -> String {
    let base = window_title(caption);
    if cloud_status.is_empty() {
        base
    } else {
        format!("{base} — {cloud_status}")
    }
}

/// Async cloud events for the desktop 3-slot Settings UI.
enum DesktopCloudEvent {
    SlotsForUpload {
        local_slot: u8,
        result: Result<gmrt::slots::CloudSlotBank, String>,
    },
    SlotsForDownload(Result<gmrt::slots::CloudSlotBank, String>),
    Uploaded {
        local_slot: u8,
        cloud_slot: u8,
        result: Result<String, String>,
    },
}

/// Interactive desktop slot/cloud/compare state (kept separate from `World`
/// so headless/parity runs never allocate or touch it).
#[derive(Default)]
struct DesktopSlotState {
    active_slot: u8,
    pending_import_bytes: Option<Vec<u8>>,
    pending_import_summary: Option<gmrt::save::SaveSummary>,
    pending_import_slot: u8,
    last_copy_code: String,
    cloud_bank: gmrt::slots::CloudSlotBank,
    cloud_rx: Option<std::sync::mpsc::Receiver<DesktopCloudEvent>>,
    cloud_cancel: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
}

impl DesktopSlotState {
    fn cancel_cloud(&mut self) {
        if let Some(c) = self.cloud_cancel.take() {
            c.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        self.cloud_rx = None;
    }

    fn spawn_fetch(&mut self, upload_for_local_slot: Option<u8>) {
        self.cancel_cloud();
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let cancel_bg = std::sync::Arc::clone(&cancel);
        let (tx, rx) = std::sync::mpsc::channel();
        self.cloud_cancel = Some(cancel);
        self.cloud_rx = Some(rx);
        std::thread::spawn(move || {
            let res = drive::fetch_cloud_slots_cancellable(&cancel_bg).map_err(|e| e.to_string());
            let ev = match upload_for_local_slot {
                Some(local_slot) => DesktopCloudEvent::SlotsForUpload {
                    local_slot,
                    result: res,
                },
                None => DesktopCloudEvent::SlotsForDownload(res),
            };
            let _ = tx.send(ev);
        });
    }

    fn spawn_upload(
        &mut self,
        local_slot: u8,
        cloud_slot: u8,
        existing_write_id: Option<String>,
        bytes: Vec<u8>,
    ) {
        self.cancel_cloud();
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let cancel_bg = std::sync::Arc::clone(&cancel);
        let (tx, rx) = std::sync::mpsc::channel();
        self.cloud_cancel = Some(cancel);
        self.cloud_rx = Some(rx);
        std::thread::spawn(move || {
            let res = drive::upload_slot_cancellable(
                cloud_slot,
                existing_write_id.as_deref(),
                &bytes,
                &cancel_bg,
            )
            .map_err(|e| e.to_string());
            let _ = tx.send(DesktopCloudEvent::Uploaded {
                local_slot,
                cloud_slot,
                result: res,
            });
        });
    }
}

fn desktop_is_on_title(game: &mkboot::Game, scene: &Scene) -> bool {
    let first = game.room_order.first().copied().unwrap_or(0) as usize;
    scene.slot == first || scene.name == "Monkey Story" || scene.name == "Inputname"
}

fn desktop_open_local_picker(
    settings: &mut gmrt::settings::Settings,
    dir: &std::path::Path,
    active_slot: u8,
    flow: gmrt::settings::SlotPickerFlow,
    status: impl Into<String>,
) {
    let summaries = gmrt::slots::read_local_summaries(dir);
    settings.show_slot_picker(
        flow,
        summaries,
        active_slot,
        status,
        gmrt::save::wall_now_ms(),
    );
}

/// Run a Drive cloud op off the frame loop (sign-in can wait on the
/// browser; the game must not freeze for it). A press while a job is
/// running cancels that job and starts fresh. Errors are reported
/// here only — a failed cloud op never takes the game down.
fn spawn_cloud(control: &std::sync::Arc<CloudControl>, up: bool) {
    let verb = if up { "uploading" } else { "downloading" };
    let (cancel, generation) = control.begin(&format!("cloud: {verb}… (press again to cancel)"));
    let control = std::sync::Arc::clone(control);
    std::thread::spawn(move || {
        let result = (|| -> Result<String, Box<dyn std::error::Error>> {
            let dir = gmrt::world::persistent_data_dir();
            if up {
                let slot = gmrt::save::newest_slot(&dir)
                    .ok_or_else(|| format!("no save in {} to upload", dir.display()))?;
                let bytes = gmrt::save::read_bytes_at(&dir.join(&slot))?
                    .ok_or_else(|| format!("no save in slot {slot:?}"))?;
                let id = drive::upload_cancellable(&bytes, &cancel)?;
                Ok(format!(
                    "cloud: uploaded slot {slot} ({} bytes) as {id}",
                    bytes.len()
                ))
            } else {
                let Some(bytes) = drive::download_cancellable(&cancel)? else {
                    return Ok("cloud: no cloud save found — upload one first".to_string());
                };
                if gmrt::save::from_bytes(&bytes).is_none() {
                    return Err("the cloud file is not a valid save".into());
                }
                let slot =
                    gmrt::save::newest_slot(&dir).unwrap_or_else(|| "cloud.msav".to_string());
                gmrt::save::write_bytes_at(&dir.join(&slot), &bytes)?;
                Ok(format!(
                    "cloud: downloaded {} bytes -> slot {slot}",
                    bytes.len()
                ))
            }
        })();
        let message = match result {
            Ok(msg) => msg,
            Err(e) => format!("cloud: {e}"),
        };
        eprintln!("{message}");
        control.finish(generation, &message);
    });
}

use gmgfx::renderer::{FrameRenderer, ViewRect};
use gmrt::frame::{frame_with_background, FrameBackground, Input};
use gmrt::world::World;
use minifb::{Key, MouseButton, MouseMode, Scale, Window, WindowOptions};
use std::time::{Duration, Instant};

/// Beside-the-exe candidate paths for dev builds without an embedded
/// pack: an extracted tree first (docs/gamedata-tree.md), then the
/// original exe. Release binaries embed the pack and never reach this.
fn search_paths() -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for candidate in [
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
                    out.push(candidate);
                }
            }
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let downloads = std::path::PathBuf::from(home).join("Downloads/MonkeyStoryv400.exe");
        if downloads.exists() {
            out.push(downloads);
        }
    }
    out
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
        globals: Option<(
            f64,
            f64,
            f64,
            std::collections::HashMap<String, gmvm::value::Value>,
            u32,
        )>,
        draw: Option<gmrt::draw::State>,
        messages: Option<Box<dyn gmrt::message::MessageHost>>,
        settings_enabled: bool,
    ) -> Result<Scene, Box<dyn std::error::Error>> {
        Self::enter_with(
            game,
            slot,
            textures,
            backgrounds,
            carried,
            first_boot,
            audio,
            globals,
            draw,
            messages,
            None,
            None,
            settings_enabled,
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
        globals: Option<(
            f64,
            f64,
            f64,
            std::collections::HashMap<String, gmvm::value::Value>,
            u32,
        )>,
        draw: Option<gmrt::draw::State>,
        messages: Option<Box<dyn gmrt::message::MessageHost>>,
        canvas: gmgfx::canvas::Canvas,
        settings_enabled: bool,
    ) -> Result<Scene, Box<dyn std::error::Error>> {
        Self::enter_with(
            game,
            slot,
            textures,
            backgrounds,
            carried,
            first_boot,
            audio,
            globals,
            draw,
            messages,
            None,
            Some(canvas),
            settings_enabled,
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
        settings_enabled: bool,
    ) -> Result<Scene, Box<dyn std::error::Error>> {
        Self::enter_with(
            game,
            slot,
            textures,
            backgrounds,
            Vec::new(),
            false,
            audio,
            None,
            draw,
            messages,
            Some((save, rng)),
            None,
            settings_enabled,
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
        settings_enabled: bool,
    ) -> Result<Scene, Box<dyn std::error::Error>> {
        Self::enter_with(
            game,
            slot,
            textures,
            backgrounds,
            Vec::new(),
            false,
            audio,
            None,
            draw,
            messages,
            Some((save, rng)),
            Some(canvas),
            settings_enabled,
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
        globals: Option<(
            f64,
            f64,
            f64,
            std::collections::HashMap<String, gmvm::value::Value>,
            u32,
        )>,
        draw: Option<gmrt::draw::State>,
        // The player-facing message host must be in the World before the room's
        // creation code runs: the Inputname room's creation code calls
        // `get_string`, and a host assigned only after `start_with` would have
        // already auto-answered it.
        messages: Option<Box<dyn gmrt::message::MessageHost>>,
        load: Option<(gmrt::save::Save, u32)>,
        canvas: Option<gmgfx::canvas::Canvas>,
        settings_enabled: bool,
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
        // Settings lives inside the game menu (0.3.1): inject its
        // entry before any Create/Room Start runs. Interactive runs
        // only; headless/parity worlds stay byte-identical.
        if settings_enabled {
            world.enable_settings_menu();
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
        gmrt::frame::draw(
            &mut world,
            &mut renderer,
            (room.width, room.height),
            Some(&background),
        )?;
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
    WindowOptions {
        topmost: false,
        ..WindowOptions::default()
    }
}

/// Presentation resolution mode (1x/2x/Dynamic, `gmrt::resolution`):
/// the minifb integer window scale for a mode. Dynamic and 1x both
/// create the window at the surface size (minifb `Scale::X1`): there
/// is no second, divergent "fit" path on native — the user's window
/// manager / OS display scaling owns the on-screen size, exactly as
/// in HunterStory after its cleanup. 2x asks minifb for `Scale::X2`;
/// `get_mouse_pos` then already returns surface coordinates (minifb
/// divides by its scale factor), so input mapping stays unchanged.
fn window_scale_for(mode: u8) -> Scale {
    if gmrt::resolution::res_scale_factor(mode) == 2 {
        Scale::X2
    } else {
        Scale::X1
    }
}

/// Window options for a resolution mode: the shared base plus the
/// mode's scale. Every window the shell builds (initial, room-change
/// rebuild, F8 rebuild) goes through here so the mode cannot drift
/// between creation sites.
/// Creation scale factor of the live window (macOS in-place resize
/// gate): set here, at the single options funnel every Window::new
/// site goes through, so boot/rebuild/F8 creations cannot drift.
/// Default 1 matches the X1/Dynamic windows in-place resize assumes
/// before any 2x window exists.
#[cfg(target_os = "macos")]
static CREATION_FACTOR: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(1);

fn window_options_for(mode: u8) -> WindowOptions {
    #[cfg(target_os = "macos")]
    CREATION_FACTOR.store(
        gmrt::resolution::res_scale_factor(mode).max(1) as usize,
        std::sync::atomic::Ordering::SeqCst,
    );
    WindowOptions {
        scale: window_scale_for(mode),
        // macOS in-place resize needs a resizable window for
        // setFrame: to take effect (see macos_resize_window_in_place).
        #[cfg(target_os = "macos")]
        resize: true,
        ..window_options()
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
    settings_enabled: bool,
) -> Result<Scene, Box<dyn std::error::Error>> {
    let _ = mkboot::end_room(world, true);
    let _ = world.take_persistent();
    // `FUN_0053e404` calls `FUN_00403364`, reseeding from the clock. The
    // port's deterministic boot uses seed 0, so a fresh World (rng 0) is the
    // equivalent restart; the sequence starts over either way.
    *audio = Some(world.audio_for_handover());
    let draw = world.draw.state.clone();
    let first = game.room_order.first().copied().unwrap_or(0) as usize;
    Scene::enter(
        game,
        first,
        textures,
        backgrounds,
        Vec::new(),
        true,
        audio,
        None,
        Some(draw),
        messages,
        settings_enabled,
    )
}

/// Rooms reachable from `slot` by a portal, for the ahead-of-time warm-up.
/// Portal targets are literals in the room's creation code and in the event
/// code of the objects placed in it (`room_goto(123)`, `room_goto(RoomName)`),
/// so they are known at load time, before the player ever reaches the portal.
/// Room-order neighbours are the fallback for computed targets
/// (`room_goto_next`, `room = <expr>`). The current room is excluded.
fn preload_targets(game: &mkboot::Game, slot: usize) -> Vec<usize> {
    fn push(out: &mut Vec<usize>, game: &mkboot::Game, slot: usize, n: i64) {
        if n >= 0 {
            let n = n as usize;
            if n != slot
                && game.rooms.get(n).map(|r| r.is_some()).unwrap_or(false)
                && !out.contains(&n)
            {
                out.push(n);
            }
        }
    }
    fn scan(code: &str, game: &mkboot::Game, slot: usize, out: &mut Vec<usize>) {
        let mut rest = code;
        while let Some(at) = rest.find("room_goto") {
            rest = &rest[at + "room_goto".len()..];
            let Some(t) = rest.trim_start().strip_prefix('(') else {
                continue;
            };
            let t = t.trim_start();
            let neg = t.starts_with('-');
            let digits = if neg { &t[1..] } else { t };
            let end = digits
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(digits.len());
            if end > 0 {
                if let Ok(n) = digits[..end].parse::<i64>() {
                    push(out, game, slot, if neg { -n } else { n });
                }
                continue;
            }
            let end = t
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                .unwrap_or(t.len());
            if end > 0 {
                if let Some(v) = game.resources.get(&t[..end]) {
                    push(out, game, slot, *v as i64);
                }
            }
        }
    }
    let mut out: Vec<usize> = Vec::new();
    if let Some(room) = game.rooms.get(slot).and_then(|r| r.as_ref()) {
        scan(&room.creation_code, game, slot, &mut out);
        let mut seen = std::collections::HashSet::new();
        for inst in &room.instances {
            let obj = inst.fields[2];
            if obj < 0 || !seen.insert(obj) {
                continue;
            }
            if let Some(Some(o)) = game.objects.get(obj as usize) {
                for ev in &o.events {
                    for a in &ev.actions {
                        scan(&a.code, game, slot, &mut out);
                    }
                }
            }
        }
    }
    if let Some(pos) = game.room_order.iter().position(|&r| r as usize == slot) {
        for n in [pos.wrapping_sub(1), pos + 1] {
            if n < game.room_order.len() {
                push(&mut out, game, slot, game.room_order[n] as i64);
            }
        }
    }
    out
}

/// Warm the lazy texture decodes for the portal destinations of `slot`, on a
/// background thread (bug 5). The destination's first picture is composed
/// before the window swap, but its lazy sprites/backgrounds otherwise resolve
/// on the main thread during that compose; warming them here means the
/// compose finds them resolved. Resolution only fills shared `OnceLock`
/// caches and mutates no World and no RNG, so drawing stays byte-identical.
/// Sprite slots come from the destination room's placed objects
/// (`ObjectDef.sprite` = the record's f04), backgrounds from its layers/tiles.
fn preload_room_textures(
    game: &mkboot::Game,
    slot: usize,
    textures: &std::sync::Arc<gmgfx::texture::SpriteTable>,
    backgrounds: &std::sync::Arc<gmgfx::texture::BackgroundTable>,
) {
    let targets = preload_targets(game, slot);
    if targets.is_empty() {
        return;
    }
    let textures = std::sync::Arc::clone(textures);
    let backgrounds = std::sync::Arc::clone(backgrounds);
    let dests: Vec<(Vec<i32>, Vec<u32>)> = targets
        .iter()
        .filter_map(|&n| game.rooms.get(n).and_then(|r| r.as_ref()))
        .map(|room| {
            let mut sprites: Vec<i32> = Vec::new();
            let mut seen = std::collections::HashSet::new();
            for inst in &room.instances {
                let obj = inst.fields[2];
                if obj < 0 || !seen.insert(obj) {
                    continue;
                }
                if let Some(Some(o)) = game.objects.get(obj as usize) {
                    sprites.push(o.f04 as i32);
                }
            }
            let mut bgs: Vec<u32> = Vec::new();
            for layer in &room.backgrounds {
                if layer.enabled {
                    bgs.push(layer.background);
                }
            }
            for tile in &room.tiles {
                bgs.push(tile.0[2]);
            }
            (sprites, bgs)
        })
        .collect();
    std::thread::spawn(move || {
        for (sprites, bgs) in &dests {
            for &slot in sprites {
                if let Some(frames) = textures.get(&slot) {
                    for f in frames {
                        let _ = f.resolved_storage();
                    }
                }
            }
            for &slot in bgs {
                if let Some(t) = backgrounds.get(&slot) {
                    let _ = t.resolved_storage();
                }
            }
        }
    });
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
    res_mode: u8,
) -> Result<(), Box<dyn std::error::Error>> {
    resize_window(window, caption, surface, canvas, res_mode)?;
    if let Some(win) = window.lock().as_mut() {
        // Same-size room changes do not rebuild the window, so put the new
        // room's composed canvas into the existing one now. Otherwise the old
        // map remained on screen until the next frame and any repaint during
        // that gap exposed the window backing.
        let preview = present_buffer(canvas, surface);
        let _ = win.update_with_buffer(&preview, surface.0 as usize, surface.1 as usize);
        metal_view_draw(win);
        win.set_title(&window_title(caption));
        // Bug 4: the same-size path never rebuilt the window, so a window
        // whose icon never took (or a fresh class) kept the default icon.
        apply_window_icon(win);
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

/// Re-blit the game's cursor (`cursorobject`, sprite 96) over the
/// Settings panel at its screen position, so the cursor stays the
/// topmost drawn thing while the panel is open (#6). The cursor
/// instance's Step already moved it to the mouse this frame.
fn paint_cursor_over_panel(scene: &mut Scene) {
    let (sprite, frame, origin, sx, sy) = {
        let world = &scene.world;
        let Some(cur) = world.live().find(|i| {
            world
                .objects
                .get(i.object)
                .map(|o| o.name == "cursorobject")
                .unwrap_or(false)
        }) else {
            return;
        };
        let (mut sx, mut sy) = (cur.x, cur.y);
        if let Some(v) = &scene.renderer.view {
            sx = (cur.x - v.x as f64) * v.sx + v.px;
            sy = (cur.y - v.y as f64) * v.sy + v.py;
        }
        let sprite = if cur.sprite_index >= 0 {
            cur.sprite_index
        } else {
            96
        };
        let frame = (cur.image_index.round() as i64).max(0) as usize;
        let origin = scene
            .renderer
            .origins
            .get(&sprite)
            .copied()
            .unwrap_or((0.0, 0.0));
        (sprite, frame, origin, sx, sy)
    };
    gmgfx::settings_paint::paint_cursor(
        &mut scene.renderer.canvas,
        &scene.renderer.textures,
        sprite,
        frame,
        origin,
        sx,
        sy,
    );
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
            std::ffi::CStr::from_ptr(utf8)
                .to_string_lossy()
                .into_owned()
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
        if send_id(
            view,
            sel_registerName(b"currentDrawable\0".as_ptr() as *const c_char),
        )
        .is_null()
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

/// Resize the existing macOS window in place to a new surface size
/// (0.3.1): destroying and recreating the `NSWindow` on every surface
/// change (title 640x480 -> cage 640x550 on Play) read as a full game
/// restart — new window, `makeKeyAndOrderFront`, focus churn, gray
/// flash. minifb 0.28 has no `set_size`, but its macOS Metal view is
/// buffer-size-generic (`drawInMTKView` reallocates the texture when
/// the buffer outgrows it, and `update_with_buffer` accepts any dims),
/// and mouse coordinates come from `mouseLocationOutsideOfEventStream`
/// minus the window origin — so keeping the window and only changing
/// its content rect + buffer dims is seamless. `ScaleMode::Stretch`
/// (the default) makes the buffer fill the window exactly.
///
/// Two tracked sizes must follow: minifb's `SharedData.width/height`
/// (what our own `get_size` comparison and `get_mouse_pos` bounds read;
/// `viewDidEndLiveResize` only updates them on a *user* resize) and
/// the MTKView bounds (via AppKit resizing the window; the view's
/// autoresizing mask tracks it). The creation `scale_factor` dividing
/// mouse coords stays as built — the window content rect is set to
/// exactly `surface * creation-scale`, so the division stays correct
/// when the mode (and thus the scale) does not change. A mode change
/// (F8) still rebuilds, because the scale factor itself changes.
///
/// Returns false (caller rebuilds) when the window/view hierarchy is
/// not the one minifb 0.28 builds, or live-resize is in flight.
#[cfg(target_os = "macos")]
fn macos_resize_window_in_place(
    win: &mut Window,
    surface: (u32, u32),
    tracked: (usize, usize),
) -> bool {
    use std::ffi::{c_char, c_void};

    #[link(name = "objc")]
    extern "C" {
        fn sel_registerName(name: *const c_char) -> *mut c_void;
        fn objc_msgSend();
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct NSRect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
    }
    type IdMsg = unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void;
    type RectMsg = unsafe extern "C" fn(*mut c_void, *mut c_void) -> NSRect;
    type VoidRectBool = unsafe extern "C" fn(*mut c_void, *mut c_void, NSRect, bool);
    type RectArgMsg = unsafe extern "C" fn(*mut c_void, *mut c_void, NSRect, bool) -> NSRect;
    type BoolMsg = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i8;

    unsafe {
        let window = win.get_window_handle();
        if window.is_null() || metal_view(win).is_null() {
            return false;
        }
        let send_id: IdMsg = std::mem::transmute(objc_msgSend as *const ());
        let send_rect: RectMsg = std::mem::transmute(objc_msgSend as *const ());
        let send_set_frame: VoidRectBool = std::mem::transmute(objc_msgSend as *const ());
        let send_rect_arg: RectArgMsg = std::mem::transmute(objc_msgSend as *const ());
        let send_bool: BoolMsg = std::mem::transmute(objc_msgSend as *const ());
        let _ = send_id;
        let sel = |name: &[u8]| sel_registerName(name.as_ptr() as *const c_char);

        // Bail during a user live-resize: fighting AppKit mid-drag would
        // fight the user; the next room change retries in place.
        let live_sel = sel(b"inLiveResize\0");
        if send_bool(window, sel(b"respondsToSelector:\0"), live_sel) != 0
            && send_bool(window, live_sel, std::ptr::null_mut()) != 0
        {
            return false;
        }
        let frame = send_rect(window, sel(b"frame\0"));
        let content = send_rect_arg(window, sel(b"contentRectForFrameRect:\0"), frame, false);
        // Wanted frame: content rect of exactly the tracked size,
        // top-left corner pinned (AppKit origin is bottom-left, so the
        // origin moves down by the height delta as the window grows
        // downward from its title bar — the title→cage case).
        let dh = tracked.1 as f64 - content.h;
        let want_content = NSRect {
            x: content.x,
            y: content.y - dh,
            w: tracked.0 as f64,
            h: tracked.1 as f64,
        };
        let want_frame = send_rect_arg(
            window,
            sel(b"frameRectForContentRect:\0"),
            want_content,
            false,
        );
        send_set_frame(window, sel(b"setFrame:display:\0"), want_frame, true);
        // minifb's tracked size (get_size + mouse bounds) only updates
        // on a user live-resize (`viewDidEndLiveResize`); sync it, or
        // every following room change rebuilds again and mouse bounds
        // keep the old surface. The public wrapper hides `shared_data`,
        // so write through computed offsets: `imp::Window` fields in
        // declaration order are window_handle(*mut), view_handle(*const),
        // scale_factor(usize), shared_data — and SharedData is
        // #[repr(C)] {bg_color u32, scale_mode u32, width u32,
        // height u32, ...}, identical on the C side. The wrapper is a
        // single-field tuple struct, so `win`'s address IS imp's.
        // Guarded by the metal_view != null check above (i.e. this is
        // really minifb 0.28's macOS Window); if its layout ever
        // changes, get_size() after this will mismatch and the next
        // room change falls back to a rebuild — self-healing, not UB
        // beyond wasted writes to two u32s we own conceptually.
        let base = win as *mut Window as *mut u8;
        let width_off = std::mem::size_of::<*mut std::ffi::c_void>()
            + std::mem::size_of::<*const std::ffi::c_void>()
            + std::mem::size_of::<usize>()
            + 2 * std::mem::size_of::<u32>();
        (base.add(width_off) as *mut u32).write(tracked.0 as u32);
        (base.add(width_off + std::mem::size_of::<u32>()) as *mut u32).write(tracked.1 as u32);
        let _ = surface;
        true
    }
}

// Non-macOS stub: in-place resize is a macOS-Metal-view property; other
// platforms keep the rebuild path in `resize_window`.
#[cfg(not(target_os = "macos"))]
fn macos_resize_window_in_place(
    _win: &mut Window,
    _surface: (u32, u32),
    _tracked: (usize, usize),
) -> bool {
    false
}

/// Hide/show the freshly created replacement window on Windows until its
/// preview buffer is presented (bug 5). minifb creates the window visible, so
/// without this the new room's window paints its default gray backing for a
/// frame at the default position. ShowWindow(SW_HIDE/SW_SHOW) on the HWND;
/// showing also activates it, which is what the old window had.
#[cfg(target_os = "windows")]
fn set_native_window_visible(win: &Window, visible: bool) {
    const SW_HIDE: i32 = 0;
    const SW_SHOW: i32 = 5;
    unsafe {
        let hwnd = win.get_window_handle();
        if !hwnd.is_null() {
            ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE });
        }
    }
}

/// Move a still-hidden window without showing it (bug 1 on Windows, where
/// minifb's set_position carries SWP_SHOWWINDOW). SetWindowPos with
/// SWP_NOZORDER|SWP_NOSIZE only.
#[cfg(target_os = "windows")]
fn move_window_hidden(win: &Window, x: isize, y: isize) {
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOZORDER: u32 = 0x0004;
    unsafe {
        let hwnd = win.get_window_handle();
        if !hwnd.is_null() {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                x as i32,
                y as i32,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER,
            );
        }
    }
}

#[cfg(target_os = "macos")]
fn move_window_hidden(win: &mut Window, x: isize, y: isize) {
    win.set_position(x, y);
}

#[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
fn move_window_hidden(win: &mut Window, x: isize, y: isize) {
    win.set_position(x, y);
}

#[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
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
    res_mode: u8,
) -> Result<(), Box<dyn std::error::Error>> {
    // Bug 1: a recreated window lands at the platform default position
    // (CW_USEDEFAULT on Windows), so capture the outgoing window's position
    // before rebuilding and put the replacement back there. Wayland's
    // get_position is a (0,0) stub in minifb, so a (0,0) capture on Linux
    // is left alone rather than pinning the window to the corner.
    let (current, old_pos) = {
        let guard = window.lock();
        (
            guard.as_ref().map(|w| w.get_size()),
            guard.as_ref().map(|w| w.get_position()),
        )
    };
    let wanted = (surface.0 as usize, surface.1 as usize);
    // minifb `get_size` returns the *scaled* window size (surface x
    // the creation scale factor), so compare against it: the same
    // surface at a new resolution mode must rebuild, and the same
    // mode/surface must not.
    let factor = gmrt::resolution::res_scale_factor(res_mode).max(1) as usize;
    let wanted_scaled = (wanted.0 * factor, wanted.1 * factor);
    // No window is a headless run; the same size needs no rebuild. In both
    // cases the caller still sets the title.
    if current.is_none() || current == Some(wanted_scaled) {
        return Ok(());
    }
    // macOS (0.3.1): same-scale surface changes resize in place (see
    // macos_resize_window_in_place) — no destroy/recreate, no focus
    // churn, no "restart" read on Play. The creation scale factor is
    // tracked in CREATION_FACTOR (set at every Window::new below and
    // at boot); in-place is exact only when it still equals this
    // mode's factor. A mode change (F8) rebuilds, as before.
    #[cfg(target_os = "macos")]
    {
        use std::sync::atomic::Ordering;
        if CREATION_FACTOR.load(Ordering::SeqCst) == factor {
            let mut guard = window.lock();
            let resized = match guard.as_mut() {
                Some(win) => macos_resize_window_in_place(win, surface, wanted_scaled),
                None => false,
            };
            if resized {
                return Ok(());
            }
        }
    }
    // Build the replacement BEFORE dropping the old window. minifb's X11
    // backend closes its display connection with the last window; dropping
    // first made the new `Window::new` fail with "XOpenDisplay failed", which
    // exited the process on any room-size change (leaving the death screen was
    // the reliable one). If creation still fails, keep the old window rather
    // than aborting the game: the next frame's buffer may be a different size,
    // and minifb scales it, but the player keeps playing.
    let mut win = match Window::new(
        &window_title(title),
        wanted.0,
        wanted.1,
        window_options_for(res_mode),
    ) {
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
    // Bug 1 (cont.): move to the outgoing window's place while still hidden,
    // so the swap-in looks like the same window resized in place. On Windows
    // minifb's set_position uses SWP_SHOWWINDOW, which would un-hide the new
    // window before its preview is presented (bug 5), so move via
    // SetWindowPos without SWP_SHOWWINDOW there; elsewhere set_position.
    if let Some((px, py)) = old_pos {
        if !(px == 0 && py == 0 && !cfg!(target_os = "windows") && !cfg!(target_os = "macos")) {
            move_window_hidden(&mut *win, px, py);
        }
    }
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
    apply_window_icon(&win);
    cap_metal_view_fps(&win, 60);
    metal_layer_on_demand(&win);
    metal_view_on_demand(&win);
    // The game draws its own cursor (object 125); show only that one. The
    // per-frame poll in the main loop re-asserts this only inside the client
    // area (bug 3), so start hidden.
    set_os_cursor_visible(&mut win, false);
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

/// Windows console plumbing for the GUI-subsystem binary (see the crate
/// attribute above). Always tries `AttachConsole(ATTACH_PARENT_PROCESS)`:
/// launched from a terminal that succeeds and the boot/log lines stay
/// visible exactly as before; double-clicked from Explorer there is no
/// parent console, the attach fails, and no console window appears. When
/// the run asked for log output (`--debug`/`--logstats`/harness flags) but
/// has no parent console, stdout/stderr are redirected to `monkeystory.log`
/// beside the exe so the numbers are not silently lost.
#[cfg(target_os = "windows")]
fn windows_console_for_log_flags() {
    use std::ffi::c_void;
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    const STD_INPUT_HANDLE: u32 = 0xFFFF_FFF6; // -10
    const STD_OUTPUT_HANDLE: u32 = 0xFFFF_FFF5; // -11
    const STD_ERROR_HANDLE: u32 = 0xFFFF_FFF4; // -12
    const GENERIC_READ: u32 = 0x8000_0000;
    const FILE_APPEND_DATA: u32 = 0x0000_0004;
    const FILE_SHARE_READ_WRITE: u32 = 1 | 2;
    const OPEN_ALWAYS: u32 = 4;
    const INVALID: *mut c_void = usize::MAX as *mut c_void;
    let bad = |h: *mut c_void| h.is_null() || h == INVALID;
    unsafe {
        if AttachConsole(ATTACH_PARENT_PROCESS) != 0 {
            for (which, name, access) in [
                (
                    STD_OUTPUT_HANDLE,
                    b"CONOUT$\0".as_slice(),
                    GENERIC_READ | 0x4000_0000,
                ),
                (
                    STD_ERROR_HANDLE,
                    b"CONOUT$\0".as_slice(),
                    GENERIC_READ | 0x4000_0000,
                ),
                (STD_INPUT_HANDLE, b"CONIN$\0".as_slice(), GENERIC_READ),
            ] {
                if bad(GetStdHandle(which)) {
                    let f = CreateFileA(
                        name.as_ptr(),
                        access,
                        FILE_SHARE_READ_WRITE,
                        std::ptr::null_mut(),
                        OPEN_ALWAYS,
                        0,
                        std::ptr::null_mut(),
                    );
                    if !bad(f) {
                        SetStdHandle(which, f);
                    }
                }
            }
            return;
        }
        let wants_log = std::env::args().any(|a| {
            a == "--debug"
                || a == "--logstats"
                || a == "--keymap"
                || a.starts_with("--headless")
                || a.starts_with("--sweep")
                || a.starts_with("--frames")
                || a.starts_with("--png=")
        });
        if !wants_log {
            return;
        }
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let Some(dir) = exe.parent() else { return };
        let mut path = dir.join("monkeystory.log").to_string_lossy().into_owned();
        path.push('\0');
        for which in [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            let f = CreateFileA(
                path.as_ptr(),
                FILE_APPEND_DATA,
                FILE_SHARE_READ_WRITE,
                std::ptr::null_mut(),
                OPEN_ALWAYS,
                0,
                std::ptr::null_mut(),
            );
            if !bad(f) {
                SetStdHandle(which, f);
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn windows_console_for_log_flags() {}

/// minifb's Windows backend never reports Alt: its scancode table
/// (`update_key_state`) has no entry for the Alt scancodes 0x038 (left) or
/// 0x138 (right), so `get_keys()`/`get_keys_pressed()` never yield
/// `Key::LeftAlt`/`Key::RightAlt` and the game's jump key (vk_alt = 18)
/// never fired on Windows. Poll the virtual keys directly; the runtime
/// derives the press edge from the held list (`World::set_input`), so
/// pushing the held code is enough for both `keyboard_check` and Key
/// Press events. The `contains` guard keeps this a no-op if a future
/// minifb learns Alt itself (both Alt keys map to vk 18 in `keys::TABLE`).
#[cfg(target_os = "windows")]
fn push_windows_alt(input: &mut Input) {
    let down = |vk: i32| unsafe { GetAsyncKeyState(vk) != 0 };
    if (down(0xA4) || down(0xA5)) && !input.keys.contains(&18) {
        input.keys.push(18);
    }
}

#[cfg(not(target_os = "windows"))]
fn push_windows_alt(_input: &mut Input) {}

/// Give the running window the original MonkeyStory icon. The exe carries
/// the icon as a PE resource (see build.rs), which Explorer/taskbar use for
/// the file, but a window created by class name (minifb registers its own
/// class) does not automatically pick the exe icon up for its title-bar/
/// taskbar button, so set it explicitly with WM_SETICON. Resource id 1 is
/// the RT_GROUP_ICON written by windres from packaging/icons/monkeystory.ico
/// (extracted from the original game's RT_GROUP_ICON; see
/// packaging/icons/README.md). No-op off Windows: macOS takes its icon from
/// the bundle's MonkeyStory.icns, and minifb's macOS set_icon is
/// unimplemented (panics), so it must never be called there.
#[cfg(target_os = "windows")]
fn apply_window_icon(win: &Window) {
    const IMAGE_ICON: u32 = 14;
    const LR_SHARED: u32 = 0x0000_8000;
    const WM_SETICON: u32 = 0x0080;
    const ICON_SMALL: usize = 0;
    const ICON_BIG: usize = 1;
    // GCLP_HICON / GCLP_HICONSM: the class icons are what the title bar and
    // taskbar fall back to, and minifb registers its class with hIcon null,
    // so a WM_SETICON-only fix was not enough (bug 4).
    const GCLP_HICON: isize = -14;
    const GCLP_HICONSM: isize = -12;
    unsafe {
        let hwnd = win.get_window_handle();
        if hwnd.is_null() {
            return;
        }
        let inst = GetModuleHandleW(std::ptr::null());
        if inst.is_null() {
            return;
        }
        // MAKEINTRESOURCEW(1): the resource id as a pointer-sized value.
        let name = 1usize as *const u16;
        // LoadIconW loads the first (only) icon of group 1 -- the canonical
        // 32x32 the taskbar uses. LoadImageW at 16x16 scales that same image
        // for the small icon; it does not look for a separate 16x16 entry.
        let big = LoadIconW(inst, name);
        let small = LoadImageW(inst, name, IMAGE_ICON, 16, 16, LR_SHARED);
        if !big.is_null() {
            SetClassLongPtrW(hwnd, GCLP_HICON, big as isize);
            let _ = SendMessageW(hwnd, WM_SETICON, ICON_BIG, big as isize);
        }
        if !small.is_null() {
            SetClassLongPtrW(hwnd, GCLP_HICONSM, small as isize);
            let _ = SendMessageW(hwnd, WM_SETICON, ICON_SMALL, small as isize);
        } else if !big.is_null() {
            SetClassLongPtrW(hwnd, GCLP_HICONSM, big as isize);
            let _ = SendMessageW(hwnd, WM_SETICON, ICON_SMALL, big as isize);
        }
    }
}

#[cfg(not(target_os = "windows"))]
fn apply_window_icon(_win: &Window) {}

/// Live cursor position in client coordinates on Windows (bugs 2/3
/// follow-up): minifb only refreshes its cached `mouse.x/y` inside
/// `update`/`update_with_buffer` (`generic_update`), so a cached Pass-mode
/// sample can lag up to the A3 self-heal interval when presents are
/// skipped. Read the OS cursor directly instead: `GetCursorPos` +
/// `ScreenToClient` are negative over the title bar/outside, which is
/// the inside/outside test visibility needs. `None` off Windows (the
/// Pass sample is used there) or on an empty handle.
#[cfg(target_os = "windows")]
#[repr(C)]
struct Point {
    x: i32,
    y: i32,
}

#[cfg(target_os = "windows")]
pub(crate) fn windows_cursor_client_pos(win: &Window) -> Option<(f32, f32)> {
    let hwnd = win.get_window_handle();
    if hwnd.is_null() {
        return None;
    }
    let mut p = Point { x: 0, y: 0 };
    unsafe {
        if GetCursorPos(&mut p) == 0 {
            return None;
        }
        if ScreenToClient(hwnd, &mut p) == 0 {
            return None;
        }
    }
    Some((p.x as f32, p.y as f32))
}

/// Bug 3 follow-up 2 (2026-12-11): the OS cursor vanished over the title bar
/// after pressing Play. minifb's Windows `set_cursor_visibility` is a bare
/// `ShowCursor(bool)` on the *process-global* display counter, and its
/// `Drop` never balances it. Boot hides once at window creation; the first
/// room change (Play -> map) rebuilds the window and hides again. The poll
/// later issues one `ShowCursor(TRUE)`, which only lifts the counter to -1:
/// still hidden. The title screen worked only because one hide balanced one
/// show. Every room change made it worse.
///
/// Fix: on Windows, drive visibility per window handle with `SetCursor`
/// (null cursor = hidden, IDC_ARROW = shown) — no counter, nothing to leak
/// across window swaps or the modal's reuse of the same window.
///
/// macOS (0.3.1): `[NSCursor hide]`/`unhide` is a counter too (minifb's
/// `mfb_set_cursor_visibility` calls them directly), so the old "bool, not
/// a counter" assumption here was wrong — same leak, same symptom (mouse
/// gone on the title screen after the first rebuild). Fix by tracking the
/// hide depth in this process: hide increments, show decrements (floored
/// at 0, never negative), and the AppKit calls are issued to match. Boot
/// and every rebuild hide once; the poll's single show per outside-excursion
/// then drains the depth exactly instead of stranding it.
#[cfg(target_os = "windows")]
pub(crate) fn set_os_cursor_visible(win: &mut Window, visible: bool) {
    let hwnd = win.get_window_handle();
    if hwnd.is_null() {
        return;
    }
    // IDC_ARROW as MAKEINTRESOURCEW(32512).
    const IDC_ARROW: usize = 32512;
    unsafe {
        let cursor = if visible {
            LoadCursorW(std::ptr::null_mut(), IDC_ARROW as *const u16)
        } else {
            std::ptr::null_mut()
        };
        SetCursor(hwnd, cursor);
    }
}

#[cfg(target_os = "macos")]
pub(crate) fn set_os_cursor_visible(win: &mut Window, visible: bool) {
    use std::sync::atomic::{AtomicBool, Ordering};
    // `[NSCursor hide]`/`unhide` is a process-global counter, and every
    // window rebuild hides again. The previous depth bookkeeping had to
    // guess how many hides were outstanding and drained them on show;
    // a rebuild while the pointer was already outside the client area
    // left one hide stranded, so the cursor never came back over the
    // title bar. Track one absolute hidden state instead: the AppKit
    // counter is kept at exactly 0 or 1 no matter how many rebuilds
    // happened, and a show is never skipped because a cached "already
    // visible" flag belonged to the previous window.
    static HIDDEN: AtomicBool = AtomicBool::new(false);
    if visible {
        if HIDDEN.swap(false, Ordering::SeqCst) {
            win.set_cursor_visibility(true);
        }
    } else if !HIDDEN.swap(true, Ordering::SeqCst) {
        win.set_cursor_visibility(false);
    }
}

#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub(crate) fn set_os_cursor_visible(win: &mut Window, visible: bool) {
    win.set_cursor_visibility(visible);
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn windows_cursor_client_pos(_win: &Window) -> Option<(f32, f32)> {
    None
}

#[cfg(target_os = "windows")]
extern "system" {
    fn AttachConsole(process_id: u32) -> i32;
    fn GetStdHandle(std_handle: u32) -> *mut std::ffi::c_void;
    fn SetStdHandle(std_handle: u32, handle: *mut std::ffi::c_void) -> i32;
    fn CreateFileA(
        file_name: *const u8,
        access: u32,
        share: u32,
        security: *mut std::ffi::c_void,
        disposition: u32,
        flags: u32,
        template: *mut std::ffi::c_void,
    ) -> *mut std::ffi::c_void;
    fn GetAsyncKeyState(v_key: i32) -> i16;
    fn GetCursorPos(point: *mut Point) -> i32;
    fn ScreenToClient(hwnd: *mut std::ffi::c_void, point: *mut Point) -> i32;
    fn LoadCursorW(hinst: *mut std::ffi::c_void, name: *const u16) -> *mut std::ffi::c_void;
    fn SetCursor(
        hwnd: *mut std::ffi::c_void,
        cursor: *mut std::ffi::c_void,
    ) -> *mut std::ffi::c_void;
    fn LoadImageW(
        hinst: *mut std::ffi::c_void,
        name: *const u16,
        type_: u32,
        cx: u32,
        cy: u32,
        load: u32,
    ) -> *mut std::ffi::c_void;
    fn GetModuleHandleW(module_name: *const u16) -> *mut std::ffi::c_void;
    fn SendMessageW(hwnd: *mut std::ffi::c_void, msg: u32, wparam: usize, lparam: isize) -> isize;
    fn LoadIconW(hinst: *mut std::ffi::c_void, name: *const u16) -> *mut std::ffi::c_void;
    fn SetClassLongPtrW(hwnd: *mut std::ffi::c_void, index: isize, value: isize) -> usize;
    fn ShowWindow(hwnd: *mut std::ffi::c_void, cmd_show: i32) -> i32;
    fn SetWindowPos(
        hwnd: *mut std::ffi::c_void,
        insert_after: *mut std::ffi::c_void,
        x: i32,
        y: i32,
        cx: i32,
        cy: i32,
        flags: u32,
    ) -> i32;
}

/// Report a fatal startup error where a double-clicked GUI exe can show
/// one. `fn main() -> Result` prints `Error: ...` to stderr — invisible
/// with the Windows GUI subsystem (no console), so a missing-data boot
/// read as "the exe does nothing". Windowed runs get a dialog instead;
/// console runs (attached parent or log file) keep the plain exit.
#[cfg(target_os = "windows")]
fn report_fatal(err: &dyn std::fmt::Display) {
    use std::ffi::c_void;
    extern "C" {
        fn MessageBoxW(hwnd: *mut c_void, text: *const u16, caption: *const u16, utype: u32)
            -> i32;
    }
    let wide = |s: &str| -> Vec<u16> { s.encode_utf16().chain(std::iter::once(0)).collect() };
    let body = format!(
        "{err}

MonkeyStory could not load its game data. This build should be standalone; if you built it locally, set MONKEYSTORY_PACK at build time or pass a gamedata tree path as the first argument."
    );
    let text = wide(&body);
    let caption = wide("MonkeyStory");
    const MB_OK: u32 = 0x0000_0000;
    const MB_ICONERROR: u32 = 0x0000_0010;
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            caption.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(target_os = "windows"))]
fn report_fatal(_err: &dyn std::fmt::Display) {}

fn main() {
    if let Err(e) = run() {
        #[cfg(target_os = "windows")]
        report_fatal(&*e);
        eprintln!("Error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    windows_console_for_log_flags();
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
    let mut export_save: Option<(String, String)> = None;
    let mut import_save: Option<(String, String)> = None;
    let mut cloud_op: Option<String> = None;
    let mut frames_dir: Option<String> = None;
    let mut frames_every: u32 = 1;
    let mut keymap = false;
    let mut debug = false;
    let mut logstats = false;
    let mut sweep: Option<u32> = None;
    let mut res_cli: Option<u8> = None;
    let mut positional: Vec<String> = Vec::new();
    for arg in std::env::args().skip(1) {
        if let Some(rest) = arg.strip_prefix("--headless=") {
            headless = Some(
                rest.parse()
                    .map_err(|e| format!("--headless={rest}: {e}"))?,
            );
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
            let (frame, point) = rest
                .split_once(':')
                .ok_or_else(|| format!("--click-at={rest}: expected frame:x,y"))?;
            let mut xy = point.split(',');
            let (x, y) = match (xy.next(), xy.next()) {
                (Some(x), Some(y)) => (
                    x.parse::<f64>()
                        .map_err(|e| format!("--click-at x {x}: {e}"))?,
                    y.parse::<f64>()
                        .map_err(|e| format!("--click-at y {y}: {e}"))?,
                ),
                _ => return Err(format!("--click-at={rest}: expected frame:x,y").into()),
            };
            let frame = frame
                .parse::<u32>()
                .map_err(|e| format!("--click-at frame {frame}: {e}"))?;
            scripted_clicks.push((frame, x, y));
        } else if let Some(rest) = arg.strip_prefix("--hold=") {
            let parts: Vec<&str> = rest.split(':').collect();
            if parts.len() != 3 {
                return Err(format!("--hold={rest}: expected key:from:to").into());
            }
            scripted_holds.push((
                parts[0]
                    .parse::<u32>()
                    .map_err(|e| format!("--hold key: {e}"))?,
                parts[1]
                    .parse::<u32>()
                    .map_err(|e| format!("--hold from: {e}"))?,
                parts[2]
                    .parse::<u32>()
                    .map_err(|e| format!("--hold to: {e}"))?,
            ));
        } else if let Some(rest) = arg.strip_prefix("--click=") {
            let (x, y) = rest
                .split_once(',')
                .ok_or_else(|| format!("--click={rest}: expected x,y"))?;
            click = Some((
                x.parse::<f64>().map_err(|e| format!("--click x: {e}"))?,
                y.parse::<f64>().map_err(|e| format!("--click y: {e}"))?,
            ));
        } else if let Some(rest) = arg.strip_prefix("--export-save=") {
            // --export-save=<slot>:<path>: copy a save slot out of the
            // data directory to a portable file and exit (see
            // docs/save-transfer.md). A .msavx path gets a transfer code.
            let (slot, out) = rest
                .split_once(':')
                .ok_or_else(|| format!("--export-save={rest}: expected slot:path"))?;
            export_save = Some((slot.to_string(), out.to_string()));
        } else if let Some(rest) = arg.strip_prefix("--import-save=") {
            // --import-save=<path>:<slot>: read a portable file (raw save
            // bytes or a transfer code) into a slot and exit.
            let (src, slot) = rest
                .split_once(':')
                .ok_or_else(|| format!("--import-save={rest}: expected path:slot"))?;
            import_save = Some((src.to_string(), slot.to_string()));
        } else if arg == "--cloud-upload" || arg == "--cloud-download" {
            cloud_op = Some(arg.to_string());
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
            frames_every = rest
                .parse::<u32>()
                .map_err(|e| format!("--frames-every={rest}: {e}"))?
                .max(1);
        } else if let Some(rest) = arg.strip_prefix("--resolution=") {
            // Presentation scale for this run: 1x / 2x / dynamic
            // (ids 0/1/2 also accepted). Overrides the persisted
            // mode for the session; F8 still cycles from here.
            res_cli = Some(match rest.trim().to_ascii_lowercase().as_str() {
                "1x" | "1" | "0" => gmrt::resolution::RES_1X,
                "2x" | "2" => gmrt::resolution::RES_2X,
                "dynamic" => gmrt::resolution::RES_DYNAMIC,
                _ => return Err(format!("--resolution={rest}: expected 1x, 2x or dynamic").into()),
            });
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
    // Data source: an explicit first argument (tree, pack, or exe) wins;
    // otherwise the embedded pack (release builds), else the beside-the-exe
    // search (dev builds without MONKEYSTORY_PACK).
    let explicit_path = positional.first().map(std::path::PathBuf::from);
    let game = |explicit: &Option<std::path::PathBuf>| {
        if let Some(p) = explicit.as_ref() {
            mkboot::boot_game(Some(p), &[])
        } else {
            mkboot::boot_game(None, &search_paths())
        }
    };
    if let Some((slot, out)) = &export_save {
        let dir = gmrt::world::persistent_data_dir();
        let src = dir.join(slot);
        let bytes = gmrt::save::read_bytes_at(&src)?
            .ok_or_else(|| format!("no save at {} (slot {slot:?})", src.display()))?;
        let out_path = std::path::Path::new(out);
        if out_path.extension().is_some_and(|e| e == "msavx") {
            let code = gmrt::save::export_code(&bytes)
                .ok_or_else(|| format!("cannot export {} bytes", bytes.len()))?;
            std::fs::write(out_path, format!("{code}\n"))?;
        } else {
            std::fs::write(out_path, &bytes)?;
        }
        println!(
            "exported {slot} ({} bytes) -> {}",
            bytes.len(),
            out_path.display()
        );
        return Ok(());
    }
    if let Some((src, slot)) = &import_save {
        let raw = std::fs::read(src)?;
        let bytes = match gmrt::save::from_bytes(&raw) {
            Some(_) => raw,
            None => {
                let text = String::from_utf8_lossy(&raw);
                gmrt::save::import_code(&text)
                    .ok_or_else(|| format!("{src} is neither a save file nor a transfer code"))?
            }
        };
        if gmrt::save::from_bytes(&bytes).is_none() {
            return Err(format!("{src} does not contain a valid save").into());
        }
        let dir = gmrt::world::persistent_data_dir();
        let dst = dir.join(slot);
        gmrt::save::write_bytes_at(&dst, &bytes)?;
        println!(
            "imported {} ({} bytes) -> slot {slot}",
            std::path::Path::new(src).display(),
            bytes.len()
        );
        return Ok(());
    }
    if let Some(op) = &cloud_op {
        let dir = gmrt::world::persistent_data_dir();
        if op == "--cloud-upload" {
            let slot = gmrt::save::newest_slot(&dir)
                .ok_or_else(|| format!("no save in {} to upload", dir.display()))?;
            let bytes = gmrt::save::read_bytes_at(&dir.join(&slot))?
                .ok_or_else(|| format!("no save in slot {slot:?}"))?;
            let id = drive::upload(&bytes)?;
            println!(
                "cloud: uploaded slot {slot} ({} bytes) as {id}",
                bytes.len()
            );
        } else {
            let Some(bytes) = drive::download()? else {
                eprintln!("cloud: no cloud save found — upload one first");
                return Ok(());
            };
            if gmrt::save::from_bytes(&bytes).is_none() {
                return Err("the cloud file is not a valid save".into());
            }
            let slot = gmrt::save::newest_slot(&dir).unwrap_or_else(|| "cloud.msav".to_string());
            gmrt::save::write_bytes_at(&dir.join(&slot), &bytes)?;
            println!("cloud: downloaded {} bytes -> slot {slot}", bytes.len());
        }
        return Ok(());
    }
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
                let digits: String = rest
                    .chars()
                    .skip_while(|c| !c.is_ascii_digit() && *c != '-')
                    .take_while(|c| c.is_ascii_digit() || *c == '-')
                    .collect();
                digits.parse().ok()
            };
            let frame = num("frame");
            let Some(frame) = frame else { continue };
            if let Some(click) = obj.contains("\"click\"").then_some(()) {
                // "click":[x,y]
                if let Some(arr) = obj
                    .split("\"click\"")
                    .nth(1)
                    .and_then(|s| s.split('[').nth(1))
                    .and_then(|s| s.split(']').next())
                {
                    let nums: Vec<f64> = arr
                        .split(',')
                        .filter_map(|v| v.trim().parse().ok())
                        .collect();
                    if nums.len() == 2 {
                        scripted_clicks.push((frame, nums[0], nums[1]));
                    }
                }
                let _ = click;
            }
            if obj.contains("\"key\"") {
                if let Some(name) = obj
                    .split("\"key\"")
                    .nth(1)
                    .and_then(|s| s.split('"').nth(1))
                {
                    if let Some((_, vk)) = keys::TABLE
                        .iter()
                        .find(|(k, _)| format!("{k:?}").eq_ignore_ascii_case(name))
                    {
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
        let game = game(&explicit_path)?;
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
        let game = game(&explicit_path)?;
        let runs = sweep::sweep(&game, n);
        sweep::report(&runs, n);
        return Ok(());
    }

    if let Some(p) = explicit_path.as_ref() {
        eprintln!("reading {}", p.display());
    } else if mkboot::pack::has_embedded() {
        eprintln!("reading embedded game data");
    } else {
        eprintln!("reading searched game data");
    }
    // E4: the container is released record by record as it decodes, so the raw
    // payloads never sit beside the decoded game.
    let mut game = game(&explicit_path)?;
    let mut textures: gmgfx::texture::SpriteTable = mkboot::textures(&game).into();
    gmgfx::settings_paint::install_menu_entry_art(&mut textures);
    let textures = std::sync::Arc::new(textures);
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
    let mut audio: Option<Box<dyn gmrt::audio::Backend>> =
        match gmsnd::backend_rodio::RodioBackend::new() {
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
    let mut scene = Scene::enter(
        &game,
        slot,
        &textures,
        &backgrounds,
        Vec::new(),
        true,
        &mut audio,
        None,
        None,
        None,
        headless.is_none(),
    )?;
    // The first scene built the world and warmed every per-game cache; the
    // runtime now works from the shared texture/sound tables, so Game's own
    // payload references can go (see `Game::shed_payloads`).
    game.shed_payloads();
    // Bug 5 (AOT warm-up): decode the portal destinations' lazy textures now,
    // in the background, so a map switch never stalls on first-touch decode
    // (which otherwise delays the composed first picture behind lazy expands).
    preload_room_textures(&game, slot, &textures, &backgrounds);
    eprintln!(
        "{}: {}x{}, {} instances, {} objects, {} sprites",
        scene.name,
        scene.room_width,
        scene.room_height,
        scene.world.count(),
        game.objects.len(),
        game.sprites.len()
    );
    // Presentation resolution (shell state, never in a save): the
    // persisted sidecar unless `--resolution` overrides this run.
    let res_dir = gmrt::world::persistent_data_dir();
    let mut res_mode = res_cli.unwrap_or_else(|| gmrt::resolution::load_res_scale_at(&res_dir));
    eprintln!("resolution: {}", gmrt::resolution::res_scale_name(res_mode));
    // In-game Settings panel (0.3.1): enabled on interactive runs only
    // (headless/parity runs leave it off so frames stay byte-identical).
    let mut settings = gmrt::settings::Settings::new(
        headless.is_none(),
        gmrt::resolution::res_scale_name(res_mode).to_string(),
    );
    let mut desktop_slots = DesktopSlotState::default();
    if settings.enabled {
        gmrt::slots::migrate_legacy_save_if_needed(&res_dir);
        desktop_slots.active_slot = gmrt::slots::active_slot(&res_dir);
        scene.world.active_save_slot = Some(desktop_slots.active_slot);
    }
    let window = match headless {
        Some(_) => None,
        None => {
            let mut win = Box::new(Window::new(
                &window_title(&scene.caption),
                scene.surface.0 as usize,
                scene.surface.1 as usize,
                window_options_for(res_mode),
            )?);
            // 30 game steps per second, one presented frame each: see the
            // note on `metal_view_on_demand`.
            win.set_target_fps(60);
            apply_window_icon(&win);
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
                let _ = win.update_with_buffer(
                    &preview,
                    scene.surface.0 as usize,
                    scene.surface.1 as usize,
                );
            }
            metal_view_on_demand(&win);
            // The game draws its own cursor (object 125); the OS pointer would
            // otherwise sit on top of it.
            set_os_cursor_visible(&mut win, false);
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
        textures: std::sync::Arc::clone(&scene.renderer.textures),
        cursor: std::sync::Arc::new(parking_lot::Mutex::new(cursor_snapshot(&scene))),
        style: std::sync::Arc::new(parking_lot::Mutex::new(gmrt::message::Style::default())),
    };

    // Keep the cursor snapshot the modal composite blits current: the
    // same sprite/frame/origin `paint_cursor_over_panel` reads.
    fn cursor_snapshot(scene: &Scene) -> Option<(i32, usize, (f64, f64))> {
        let world = &scene.world;
        let cur = world.live().find(|i| {
            world
                .objects
                .get(i.object)
                .map(|o| o.name == "cursorobject")
                .unwrap_or(false)
        })?;
        let sprite = if cur.sprite_index >= 0 {
            cur.sprite_index
        } else {
            96
        };
        let frame = (cur.image_index.round() as i64).max(0) as usize;
        let origin = scene
            .renderer
            .origins
            .get(&sprite)
            .copied()
            .unwrap_or((0.0, 0.0));
        Some((sprite, frame, origin))
    }
    scene.world.messages = Box::new(messages::WindowHost::new(shared.clone()));
    if let Some(name) = load_save {
        let answer = gmrt::builtins::call(
            &mut scene.world,
            "game_load",
            &[gmvm::value::Value::Str(name.as_str().into())],
        )?;
        eprintln!(
            "loading {name}: {answer:?}, room change {:?}",
            scene.world.room_change
        );
        if scene.world.pending_load.is_none() {
            return Err(format!(
                "--load={name}: no save was found in {}",
                scene.world.audio_dir.display()
            )
            .into());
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
    // Bugs 2+3: last in-window cursor position (window pixels) and the
    // OS-cursor visibility last handed to the window. focus_lost is not
    // consulted: an unfocused window keeps its last in-window position.
    let mut last_mouse: Option<(f32, f32)> = None;
    let mut cursor_visible: Option<bool> = None;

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
    // In-game cloud jobs (F9/F10): one owner at a time, retry cancels.
    // The status rides in the window title — stderr is invisible in the
    // GUI exe, which made a retry press after closing the sign-in tab
    // read as a lost click (the running wait only ended at its deadline).
    let cloud = std::sync::Arc::new(CloudControl::default());
    let mut shown_cloud_status = String::new();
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
                        &game,
                        slot,
                        &textures,
                        &backgrounds,
                        save,
                        scene.world.rng,
                        Some(draw),
                        &mut audio,
                        Some(carried_messages),
                        canvas,
                        settings.enabled,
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
                    let (lives, score, health) =
                        (scene.world.lives, scene.world.score, scene.world.health);
                    let globals = scene.world.globals.clone();
                    let rng = scene.world.rng;
                    audio = Some(scene.world.audio_for_handover());
                    let canvas = std::mem::replace(
                        &mut scene.renderer.canvas,
                        gmgfx::canvas::Canvas::new(0, 0),
                    );
                    Scene::enter_reusing(
                        &game,
                        slot,
                        &textures,
                        &backgrounds,
                        carried,
                        false,
                        &mut audio,
                        Some((lives, score, health, globals, rng)),
                        Some(draw),
                        Some(carried_messages),
                        canvas,
                        settings.enabled,
                    )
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
                        if settings.enabled {
                            scene.world.active_save_slot = Some(desktop_slots.active_slot);
                        }
                        scene.world.stale_held_input(&outgoing_input);
                        *shared.size.lock() = scene.surface;
                        last_presented = None;
                        shared.buffer.lock().clear();
                        shared
                            .buffer
                            .lock()
                            .resize((scene.surface.0 * scene.surface.1) as usize, 0);
                        apply_scene_window(
                            window,
                            &scene.caption,
                            scene.surface,
                            &scene.renderer.canvas,
                            res_mode,
                        )?;
                        // Bug 5 (AOT warm-up) for the room just entered.
                        preload_room_textures(&game, slot, &textures, &backgrounds);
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
            match restart_scene(
                &game,
                &mut scene.world,
                &textures,
                &backgrounds,
                &mut audio,
                Some(carried_messages),
                settings.enabled,
            ) {
                Ok(next) => {
                    scene = next;
                    if settings.enabled {
                        scene.world.active_save_slot = Some(desktop_slots.active_slot);
                    }
                    scene.world.stale_held_input(&outgoing_input);
                    *shared.size.lock() = scene.surface;
                    shared.buffer.lock().clear();
                    shared
                        .buffer
                        .lock()
                        .resize((scene.surface.0 * scene.surface.1) as usize, 0);
                    // Keep the physical mouse state: clearing it made a Restart
                    // click look like a fresh press in the title room.
                    apply_scene_window(
                        window,
                        &scene.caption,
                        scene.surface,
                        &scene.renderer.canvas,
                        res_mode,
                    )?;
                    // Bug 5 (AOT warm-up) for the room just entered.
                    preload_room_textures(&game, slot, &textures, &backgrounds);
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
        scene.renderer.view = scene
            .world
            .views
            .draw_rect()
            .map(|_| ViewRect::of(&scene.world.views.list[0]));

        input.clear();
        // The window is locked only long enough to read it: the frame that
        // follows may show a message box, and the host takes the same lock.
        {
            let mut window_guard = window.lock();
            if let Some(win) = window_guard.as_mut() {
                // Every key the game binds, not a handful: the game's own events
                // use the whole keyboard (arrows, letters, function keys, numpad,
                // insert/delete/home/end/page keys), and `--keymap` prints the
                // table against them.
                for key in win.get_keys() {
                    if let Some(code) = keys::vk_code(key) {
                        input.keys.push(code);
                    }
                }
                // Windows only: minifb never reports Alt (see
                // `push_windows_alt`), so the jump key arrives here.
                push_windows_alt(&mut input);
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
                // Bug 2+3: MouseMode::Discard returns None outside the client
                // area, and Input::clear() already zeroed mouse_x/y, so a
                // cursor dragged off the window read (0,0) in the game.
                // Poll raw (Pass) coordinates instead: keep the last in-window
                // position for the game, and show the OS cursor only outside
                // the client area (title bar included). Visibility is
                // state-tracked because Windows ShowCursor is a counter --
                // calling it every frame would leak it hidden forever.
                //
                // Follow-up (title-bar cursor still vanished; menu cursor
                // lagged ~1 s then jumped): minifb refreshes its cached
                // mouse position only inside update()/update_with_buffer()
                // (generic_update: GetCursorPos + ScreenToClient). On an
                // idle title screen the A3/pass-23 skips stop presenting,
                // so the cache froze for up to the 1 s self-heal and
                // WM_SETCURSOR stopped refiring -- the in-game cursor sat
                // stale, then jumped when a present finally pumped. The
                // skip-present path below now pumps with win.update(),
                // and the inside/outside test reads the live OS cursor
                // on Windows rather than the possibly-stale cache.
                let raw_mouse = win.get_mouse_pos(MouseMode::Pass);
                let live_mouse = windows_cursor_client_pos(win).or(raw_mouse);
                let (sw, sh) = (scene.surface.0 as f32, scene.surface.1 as f32);
                let inside =
                    matches!(live_mouse, Some((x, y)) if x >= 0.0 && y >= 0.0 && x < sw && y < sh);
                let want_visible = !inside;
                if cursor_visible != Some(want_visible) {
                    set_os_cursor_visible(win, want_visible);
                    cursor_visible = Some(want_visible);
                }
                let pos = match live_mouse {
                    Some((x, y)) if inside => {
                        last_mouse = Some((x, y));
                        Some((x, y))
                    }
                    _ => last_mouse,
                };
                if let Some((x, y)) = pos {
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
                    Some(v) => (
                        (x - v.px) / v.sx + v.x as f64,
                        (y - v.py) / v.sy + v.y as f64,
                    ),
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
                    Some(v) => (
                        (*x - v.px) / v.sx + v.x as f64,
                        (*y - v.py) / v.sy + v.y as f64,
                    ),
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

        // F9/F10: cloud up/down for the newest slot (docs/save-transfer.md).
        // Host keys, not game keys: consumed here and stripped before the
        // frame runs, and executed off-thread so a sign-in wait cannot
        // freeze simulation. A press while a job runs cancels it and
        // starts fresh (tab-close is otherwise invisible for 180 s).
        if input.pressed.contains(&120) {
            input.pressed.retain(|k| *k != 120);
            spawn_cloud(&cloud, true);
        } else if input.pressed.contains(&121) {
            input.pressed.retain(|k| *k != 121);
            spawn_cloud(&cloud, false);
        }
        // F8: cycle presentation resolution 1x -> 2x -> Dynamic.
        // Host key like F9/F10 (stripped before the frame runs).
        // minifb has no runtime rescale, so rebuild the window at the
        // new scale through the same room-change path, and persist
        // the choice in the shell sidecar (never in a game save).
        // Clearing `last_presented` forces the resized window's
        // canvas through next frame even on an idle title screen.
        if input.pressed.contains(&119) {
            input.pressed.retain(|k| *k != 119);
            res_mode = gmrt::resolution::res_cycle(res_mode);
            gmrt::resolution::store_res_scale_at(&res_dir, res_mode);
            eprintln!("resolution: {}", gmrt::resolution::res_scale_name(res_mode));
            last_presented = None;
            let _ = apply_scene_window(
                window,
                &scene.caption,
                scene.surface,
                &scene.renderer.canvas,
                res_mode,
            );
        }
        // Settings panel clicks & background cloud events (0.4.0):
        // while open, clicks/keys route here instead of the game.
        if settings.enabled {
            use gmrt::settings::{SettingsAction, SettingsView, SlotPickerFlow};
            // Poll completed background cloud slot jobs.
            let mut cloud_event = None;
            if let Some(rx) = desktop_slots.cloud_rx.as_ref() {
                if let Ok(ev) = rx.try_recv() {
                    cloud_event = Some(ev);
                }
            }
            if let Some(ev) = cloud_event {
                desktop_slots.cloud_rx = None;
                desktop_slots.cloud_cancel = None;
                match ev {
                    DesktopCloudEvent::SlotsForUpload { local_slot, result } => match result {
                        Ok(bank) => {
                            let local_summary = gmrt::slots::read_local_slot(&res_dir, local_slot)
                                .and_then(|b| gmrt::save::SaveSummary::from_bytes(&b, 0))
                                .map(|s| s.short_stats())
                                .unwrap_or_else(|| "Unknown save".into());
                            let slots = bank.summaries.clone();
                            desktop_slots.cloud_bank = bank;
                            settings.show_slot_picker(
                                SlotPickerFlow::CloudUploadTarget {
                                    local_slot,
                                    local_summary,
                                },
                                slots,
                                0,
                                "",
                                gmrt::save::wall_now_ms(),
                            );
                        }
                        Err(e) => settings.show_notice(
                            "Cloud Upload",
                            format!("Cloud upload failed: {e}"),
                            false,
                        ),
                    },
                    DesktopCloudEvent::SlotsForDownload(result) => match result {
                        Ok(bank) => {
                            if bank.summaries.iter().all(Option::is_none) {
                                settings.show_notice(
                                    "Cloud Download",
                                    "No cloud saves found in Google Drive yet. Upload first.",
                                    false,
                                );
                            } else {
                                let slots = bank.summaries.clone();
                                desktop_slots.cloud_bank = bank;
                                settings.show_slot_picker(
                                    SlotPickerFlow::CloudDownloadSource,
                                    slots,
                                    0,
                                    "",
                                    gmrt::save::wall_now_ms(),
                                );
                            }
                        }
                        Err(e) => settings.show_notice(
                            "Cloud Download",
                            format!("Cloud download failed: {e}"),
                            false,
                        ),
                    },
                    DesktopCloudEvent::Uploaded {
                        local_slot,
                        cloud_slot,
                        result,
                    } => match result {
                        Ok(_) => settings.show_notice(
                            "Cloud Upload",
                            format!(
                                "Uploaded Local Slot {} to Cloud Slot {}.",
                                local_slot + 1,
                                cloud_slot + 1
                            ),
                            false,
                        ),
                        Err(e) => settings.show_notice(
                            "Cloud Upload",
                            format!("Cloud upload failed: {e}"),
                            false,
                        ),
                    },
                }
            }

            let (sw, sh) = (scene.surface.0 as f64, scene.surface.1 as f64);
            if settings.is_open() {
                // Route keyboard typing when PasteCode is open.
                if settings.is_paste_open() {
                    let mut buf = settings.paste_input().to_string();
                    let mut changed = false;
                    for ch in std::mem::take(&mut input.chars) {
                        if let Some(c) = char::from_u32(ch) {
                            if !c.is_control() {
                                buf.push(c);
                                changed = true;
                            }
                        }
                    }
                    if input.pressed.contains(&8) {
                        input.pressed.retain(|k| *k != 8);
                        buf.pop();
                        changed = true;
                    }
                    if changed {
                        settings.set_paste_input(buf);
                    }
                    input.pressed.retain(|k| *k == 27 || *k == 13);
                    if input.pressed.contains(&13) {
                        input.pressed.retain(|k| *k != 13);
                        let text = settings.paste_input().to_string();
                        if let Some(bytes) = gmrt::save::import_code(&text) {
                            if let Some(sum) = gmrt::save::SaveSummary::from_bytes(&bytes, 0) {
                                desktop_slots.pending_import_bytes = Some(bytes);
                                desktop_slots.pending_import_summary = Some(sum);
                                desktop_open_local_picker(
                                    &mut settings,
                                    &res_dir,
                                    desktop_slots.active_slot,
                                    SlotPickerFlow::ImportDest {
                                        source: "SAVE CODE".into(),
                                    },
                                    "",
                                );
                            } else {
                                settings.set_status("That code is not a valid MonkeyStory save.");
                            }
                        } else {
                            settings
                                .set_status("That code is not valid (corrupted or truncated?).");
                        }
                    }
                }
                if input.mouse_pressed.contains(&0) {
                    input.mouse_pressed.retain(|k| *k != 0);
                    let flow_before = match &settings.view {
                        SettingsView::SlotPicker { flow, .. } => Some(flow.clone()),
                        _ => None,
                    };
                    if let Some(action) = settings.click(input.mouse_x, input.mouse_y, sw, sh) {
                        match action {
                            SettingsAction::CycleResolution => {
                                res_mode = gmrt::resolution::res_cycle(res_mode);
                                gmrt::resolution::store_res_scale_at(&res_dir, res_mode);
                                settings.res_label =
                                    gmrt::resolution::res_scale_name(res_mode).to_string();
                                last_presented = None;
                                let _ = apply_scene_window(
                                    window,
                                    &scene.caption,
                                    scene.surface,
                                    &scene.renderer.canvas,
                                    res_mode,
                                );
                            }
                            SettingsAction::OpenSaveSlots => {
                                let flow = if desktop_is_on_title(&game, &scene) {
                                    SlotPickerFlow::TitleLoad
                                } else {
                                    SlotPickerFlow::ManageLocal
                                };
                                desktop_open_local_picker(
                                    &mut settings,
                                    &res_dir,
                                    desktop_slots.active_slot,
                                    flow,
                                    "",
                                );
                            }
                            SettingsAction::SaveToSlot(slot) => {
                                let save = scene.world.capture_save();
                                let bytes = gmrt::save::to_bytes(&save);
                                match gmrt::slots::write_local_slot(&res_dir, slot, &bytes) {
                                    Ok(()) => {
                                        gmrt::slots::set_active_slot(&res_dir, slot);
                                        desktop_slots.active_slot = slot;
                                        scene.world.active_save_slot = Some(slot);
                                        desktop_open_local_picker(
                                            &mut settings,
                                            &res_dir,
                                            slot,
                                            SlotPickerFlow::ManageLocal,
                                            format!("Saved to Slot {}!", slot + 1),
                                        );
                                    }
                                    Err(e) => desktop_open_local_picker(
                                        &mut settings,
                                        &res_dir,
                                        desktop_slots.active_slot,
                                        SlotPickerFlow::ManageLocal,
                                        format!("Save failed: {e}"),
                                    ),
                                }
                            }
                            SettingsAction::LoadFromSlot(slot) => {
                                match gmrt::slots::read_local_slot(&res_dir, slot)
                                    .and_then(|b| gmrt::save::from_bytes(&b))
                                {
                                    Some(save) => {
                                        if scene.world.request_load_save(save) {
                                            gmrt::slots::set_active_slot(&res_dir, slot);
                                            desktop_slots.active_slot = slot;
                                            scene.world.active_save_slot = Some(slot);
                                            settings.close();
                                        } else {
                                            settings.show_notice(
                                                "Load failed",
                                                "That save is invalid or for a different game.",
                                                false,
                                            );
                                        }
                                    }
                                    None => settings.show_notice(
                                        "Load failed",
                                        format!("Slot {} is empty.", slot + 1),
                                        false,
                                    ),
                                }
                            }
                            SettingsAction::NewGameSlot(slot) => {
                                gmrt::slots::set_active_slot(&res_dir, slot);
                                desktop_slots.active_slot = slot;
                                scene.world.active_save_slot = Some(slot);
                                let inputname = game.rooms.iter().position(|r| {
                                    r.as_ref().map(|r| r.name == "Inputname").unwrap_or(false)
                                });
                                if let Some(target) = inputname {
                                    if desktop_is_on_title(&game, &scene) {
                                        scene.world.room_change = Some(target as i32);
                                    } else {
                                        scene.world.restart = true;
                                    }
                                }
                                settings.close();
                            }
                            SettingsAction::ExportSave => desktop_open_local_picker(
                                &mut settings,
                                &res_dir,
                                desktop_slots.active_slot,
                                SlotPickerFlow::ExportFile,
                                "",
                            ),
                            SettingsAction::ExportCode => desktop_open_local_picker(
                                &mut settings,
                                &res_dir,
                                desktop_slots.active_slot,
                                SlotPickerFlow::ExportCode,
                                "",
                            ),
                            SettingsAction::ImportSave => settings.show_notice(
                                "Import save",
                                "Use Paste code here, or run:\nmonkeystory --import-save=<path>:<slot>",
                                false,
                            ),
                            SettingsAction::ImportCode => settings.show_paste_code(
                                "",
                                "Type code or paste via CLI (--import-save).",
                            ),
                            SettingsAction::CloudUpload => desktop_open_local_picker(
                                &mut settings,
                                &res_dir,
                                desktop_slots.active_slot,
                                SlotPickerFlow::CloudUploadLocal,
                                "",
                            ),
                            SettingsAction::CloudDownload => {
                                settings.show_notice(
                                    "Cloud Download",
                                    "Connecting to Google Drive...",
                                    true,
                                );
                                desktop_slots.spawn_fetch(None);
                            }
                            SettingsAction::CopyCodeAgain => {
                                eprintln!(
                                    "transfer code:\n{}",
                                    desktop_slots.last_copy_code
                                );
                                settings.set_status("Printed full code to stderr.");
                            }
                            SettingsAction::PasteFromClipboard => {
                                settings.set_status("Type code or use --import-save on desktop.");
                            }
                            SettingsAction::ConfirmPasteImport => {
                                let text = settings.paste_input().to_string();
                                if let Some(bytes) = gmrt::save::import_code(&text) {
                                    if let Some(sum) = gmrt::save::SaveSummary::from_bytes(&bytes, 0)
                                    {
                                        desktop_slots.pending_import_bytes = Some(bytes);
                                        desktop_slots.pending_import_summary = Some(sum);
                                        desktop_open_local_picker(
                                            &mut settings,
                                            &res_dir,
                                            desktop_slots.active_slot,
                                            SlotPickerFlow::ImportDest {
                                                source: "SAVE CODE".into(),
                                            },
                                            "",
                                        );
                                    } else {
                                        settings.set_status(
                                            "That code is not a valid MonkeyStory save.",
                                        );
                                    }
                                } else {
                                    settings.set_status(
                                        "That code is not valid (corrupted or truncated?).",
                                    );
                                }
                            }
                            SettingsAction::BackToMain | SettingsAction::Close => {
                                desktop_slots.cancel_cloud();
                            }
                            SettingsAction::PickSlot(slot) => {
                                if let Some(flow) = flow_before {
                                    match flow {
                                        SlotPickerFlow::ExportFile => {
                                            if let Some(bytes) =
                                                gmrt::slots::read_local_slot(&res_dir, slot)
                                            {
                                                let out_path = res_dir.join(format!(
                                                    "monkeystory_export_slot{}.msav",
                                                    slot + 1
                                                ));
                                                match gmrt::save::write_bytes_at(&out_path, &bytes)
                                                {
                                                    Ok(()) => settings.show_notice(
                                                        "Export save",
                                                        format!(
                                                            "Exported Slot {} to:\n{}",
                                                            slot + 1,
                                                            out_path.display()
                                                        ),
                                                        false,
                                                    ),
                                                    Err(e) => settings.show_notice(
                                                        "Export failed",
                                                        e.to_string(),
                                                        false,
                                                    ),
                                                }
                                            }
                                        }
                                        SlotPickerFlow::ExportCode => {
                                            if let Some(bytes) =
                                                gmrt::slots::read_local_slot(&res_dir, slot)
                                            {
                                                if let Some(code) = gmrt::save::export_code(&bytes)
                                                {
                                                    eprintln!("transfer code:\n{code}");
                                                    desktop_slots.last_copy_code = code.clone();
                                                    settings.show_copy_code(
                                                        code,
                                                        "Printed full code to stderr.",
                                                    );
                                                }
                                            }
                                        }
                                        SlotPickerFlow::CloudUploadLocal => {
                                            if gmrt::slots::read_local_slot(&res_dir, slot)
                                                .is_some()
                                            {
                                                settings.show_notice(
                                                    "Cloud Upload",
                                                    "Connecting to Google Drive...",
                                                    true,
                                                );
                                                desktop_slots.spawn_fetch(Some(slot));
                                            }
                                        }
                                        SlotPickerFlow::CloudUploadTarget {
                                            local_slot, ..
                                        } => {
                                            if let Some(bytes) =
                                                gmrt::slots::read_local_slot(&res_dir, local_slot)
                                            {
                                                let write_id = desktop_slots
                                                    .cloud_bank
                                                    .write_ids
                                                    .get(slot as usize)
                                                    .and_then(|o| o.clone());
                                                settings.show_notice(
                                                    "Cloud Upload",
                                                    format!(
                                                        "Uploading Local Slot {} to Cloud Slot {}...",
                                                        local_slot + 1,
                                                        slot + 1
                                                    ),
                                                    true,
                                                );
                                                desktop_slots.spawn_upload(
                                                    local_slot, slot, write_id, bytes,
                                                );
                                            }
                                        }
                                        SlotPickerFlow::CloudDownloadSource => {
                                            if let Some(bytes) = desktop_slots
                                                .cloud_bank
                                                .bytes
                                                .get(slot as usize)
                                                .and_then(|o| o.clone())
                                            {
                                                let fb = desktop_slots
                                                    .cloud_bank
                                                    .summaries
                                                    .get(slot as usize)
                                                    .and_then(|s| s.as_ref())
                                                    .map(|s| s.saved_at_ms)
                                                    .unwrap_or(0);
                                                if let Some(sum) =
                                                    gmrt::save::SaveSummary::from_bytes(&bytes, fb)
                                                {
                                                    desktop_slots.pending_import_bytes =
                                                        Some(bytes);
                                                    desktop_slots.pending_import_summary =
                                                        Some(sum);
                                                    desktop_open_local_picker(
                                                        &mut settings,
                                                        &res_dir,
                                                        desktop_slots.active_slot,
                                                        SlotPickerFlow::ImportDest {
                                                            source: format!(
                                                                "CLOUD SLOT {}",
                                                                slot + 1
                                                            ),
                                                        },
                                                        "",
                                                    );
                                                }
                                            }
                                        }
                                        SlotPickerFlow::ImportDest { source } => {
                                            if let (Some(bytes), Some(incoming)) = (
                                                desktop_slots.pending_import_bytes.clone(),
                                                desktop_slots.pending_import_summary.clone(),
                                            ) {
                                                if let Some(cur_bytes) =
                                                    gmrt::slots::read_local_slot(&res_dir, slot)
                                                {
                                                    let cur_path = gmrt::slots::local_slot_path(
                                                        &res_dir, slot,
                                                    );
                                                    let current =
                                                        gmrt::save::SaveSummary::from_bytes(
                                                            &cur_bytes,
                                                            gmrt::save::file_mtime_ms(&cur_path),
                                                        )
                                                        .unwrap_or_default();
                                                    desktop_slots.pending_import_slot = slot;
                                                    settings.show_compare(
                                                        slot,
                                                        source,
                                                        current,
                                                        incoming,
                                                        gmrt::save::wall_now_ms(),
                                                    );
                                                } else {
                                                    desktop_slots.pending_import_bytes = None;
                                                    desktop_slots.pending_import_summary = None;
                                                    let _ = gmrt::slots::write_local_slot(
                                                        &res_dir, slot, &bytes,
                                                    );
                                                    if desktop_is_on_title(&game, &scene) {
                                                        desktop_open_local_picker(
                                                            &mut settings,
                                                            &res_dir,
                                                            desktop_slots.active_slot,
                                                            SlotPickerFlow::TitleLoad,
                                                            format!(
                                                                "Imported into Slot {}. Click Load!",
                                                                slot + 1
                                                            ),
                                                        );
                                                    } else {
                                                        settings.show_notice(
                                                            "Import complete",
                                                            format!(
                                                                "Saved to Slot {}. Use Save Slots to load it.",
                                                                slot + 1
                                                            ),
                                                            false,
                                                        );
                                                    }
                                                }
                                            }
                                        }
                                        _ => {}
                                    }
                                }
                            }
                            SettingsAction::CompareKeepCurrent => {
                                let slot = desktop_slots.pending_import_slot;
                                desktop_slots.pending_import_bytes = None;
                                desktop_slots.pending_import_summary = None;
                                if desktop_is_on_title(&game, &scene) {
                                    desktop_open_local_picker(
                                        &mut settings,
                                        &res_dir,
                                        desktop_slots.active_slot,
                                        SlotPickerFlow::TitleLoad,
                                        format!("Kept existing Slot {} save.", slot + 1),
                                    );
                                } else {
                                    settings.show_notice(
                                        "Import cancelled",
                                        format!("Kept existing Slot {} save.", slot + 1),
                                        false,
                                    );
                                }
                            }
                            SettingsAction::CompareUseIncoming => {
                                let slot = desktop_slots.pending_import_slot;
                                desktop_slots.pending_import_summary = None;
                                if let Some(bytes) = desktop_slots.pending_import_bytes.take() {
                                    let _ = gmrt::slots::write_local_slot(&res_dir, slot, &bytes);
                                    let mut live_loaded = false;
                                    if !desktop_is_on_title(&game, &scene)
                                        && slot == desktop_slots.active_slot
                                    {
                                        if let Some(save) = gmrt::save::from_bytes(&bytes) {
                                            if scene.world.request_load_save(save) {
                                                settings.close();
                                                live_loaded = true;
                                            }
                                        }
                                    }
                                    if !live_loaded {
                                        if desktop_is_on_title(&game, &scene) {
                                            desktop_open_local_picker(
                                                &mut settings,
                                                &res_dir,
                                                desktop_slots.active_slot,
                                                SlotPickerFlow::TitleLoad,
                                                format!(
                                                    "Imported into Slot {}. Click Load!",
                                                    slot + 1
                                                ),
                                            );
                                        } else {
                                            settings.show_notice(
                                                "Import complete",
                                                format!(
                                                    "Saved to Slot {}. Use Save Slots to load it.",
                                                    slot + 1
                                                ),
                                                false,
                                            );
                                        }
                                    }
                                }
                            }
                            SettingsAction::OpenSettingsFromTitle => {}
                        }
                    }
                }
                if input.pressed.contains(&27) {
                    input.pressed.retain(|k| *k != 27);
                    desktop_slots.cancel_cloud();
                    settings.back_or_close();
                }
            }
            // No floating affordance any more: the panel opens only
            // from the in-game menu entry or Title Load (polled after the frame).
        }
        // Publish cloud status in the title the same frame the press
        // lands (and when the worker finishes), so feedback is visible
        // even while the present skip below leaves the canvas alone.
        {
            let status = cloud.status();
            if status != shown_cloud_status {
                shown_cloud_status = status;
                if let Some(win) = window.lock().as_mut() {
                    win.set_title(&displayed_title(&scene.caption, &shown_cloud_status));
                }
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
        if game
            .rooms
            .get(scene.slot)
            .and_then(|r| r.as_ref())
            .is_none()
        {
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
        scene.world.skip_signature = hud.is_none() && !settings.is_open();
        {
            // Settings open (0.3.1): the sim keeps running behind the
            // panel (cursor follows the mouse, world stays alive);
            // the panel paints over the frame below, under the cursor.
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
        }
        frames_run += 1;
        // Settings (0.3.1): the in-game menu entry signals through
        // the `ms_settings_open` global its alarm writes; poll and
        // clear it here, then paint the Load-style panel under the
        // cursor. Disabled = untouched pixels (parity).
        if settings.enabled {
            if let Some(gmvm::value::Value::Real(n)) = scene.world.globals.get("ms_settings_open") {
                if *n != 0.0 {
                    scene
                        .world
                        .globals
                        .insert("ms_settings_open".into(), gmvm::value::Value::Real(0.0));
                    scene.world.settings_requested = true;
                    settings.open();
                }
            }
            if let Some(gmvm::value::Value::Real(n)) = scene.world.globals.get("ms_load_slots_open")
            {
                if *n != 0.0 {
                    scene
                        .world
                        .globals
                        .insert("ms_load_slots_open".into(), gmvm::value::Value::Real(0.0));
                    desktop_open_local_picker(
                        &mut settings,
                        &res_dir,
                        desktop_slots.active_slot,
                        gmrt::settings::SlotPickerFlow::TitleLoad,
                        "",
                    );
                }
            }
            if settings.is_open() {
                // The Load prompt's styled fonts: Arial 10 regular.
                let text_font =
                    gmgfx::settings_paint::pick_font(&scene.renderer.fonts, "Arial", 10, false)
                        .cloned();
                if let Some(font) = text_font {
                    let font = std::sync::Arc::new(font);
                    gmgfx::settings_paint::paint_settings(
                        &mut scene.renderer.canvas,
                        &font,
                        &font,
                        &settings,
                        Some(&scene.backgrounds),
                    );
                    // Cursor stays on top (#6): re-blit sprite 96 at
                    // the cursor object's screen position.
                    paint_cursor_over_panel(&mut scene);
                    *shared.cursor.lock() = cursor_snapshot(&scene);
                }
            }
        }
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
                h.stamp(
                    &mut buffer,
                    scene.surface.0 as usize,
                    scene.surface.1 as usize,
                );
            }
            let mut window_mutex = window.lock();
            if let Some(win) = window_mutex.as_mut() {
                let buffer = shared.buffer.lock();
                win.update_with_buffer(
                    &buffer,
                    scene.surface.0 as usize,
                    scene.surface.1 as usize,
                )?;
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
            // Skipped present (A3/pass-23 idle title): still pump the OS
            // event queue every iteration. minifb refreshes the cached
            // mouse position and dispatches WM_SETCURSOR only inside
            // update()/update_with_buffer(); skipping both froze the
            // in-game cursor for up to the 1 s self-heal interval, then
            // it jumped to the real position (the reported menu lag).
            // update() pumps without re-uploading any buffer, so the
            // skip's savings (no conversion, no upload) are kept.
            if let Some(win) = window.lock().as_mut() {
                win.update();
            }
        }
        // A pass-23 raster skip (frame_skipped) also lands in A3's
        // skip_present (the canvas is unchanged, so its fingerprint is
        // unchanged), so either flag means this iteration painted nothing.
        let skipped_frame = scene.world.frame_skipped || skip_present;
        if let Some(h) = hud.as_mut() {
            h.tick(
                work_started.elapsed(),
                presented,
                scene.world.count(),
                scene.world.draw.ops.len() + scene.world.draw.overlay.len(),
                skipped_frame,
            );
        } else if let Some(h) = stats_hud.as_mut() {
            h.tick(
                work_started.elapsed(),
                presented,
                scene.world.count(),
                scene.world.draw.ops.len() + scene.world.draw.overlay.len(),
                skipped_frame,
            );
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
#[path = "main/tests.rs"]
mod tests;
