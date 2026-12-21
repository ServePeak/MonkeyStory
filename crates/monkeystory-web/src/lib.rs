//! The web shell: the same game core (gmrt's frame loop, gmgfx's CPU
//! canvas) driven from a browser tab. `index.html` owns fetch+progress,
//! the rAF clock, event listeners and the canvas; this crate owns the
//! game. Behaviour mirrors `monkeystory-mobile`'s Scene lifecycle
//! (enter/handover/step, Bug-5 first-picture compose, synchronous
//! message answers with a painted overlay) because the single-threaded
//! wasm main thread cannot block inside `ask` waiting for a click.
//!
//! Asset delivery: the page fetches `gamedata.pack` (one archive of the
//! extracted tree) and hands the bytes to `init`; `parse_pack` turns them
//! into the reader `mkboot::tree::load_tree_from` consumes (parser: `mkboot::pack`).
//!
//! Present: the renderer's canvas is BGRA; `present_rgba` swizzles to
//! RGBA (the order `putImageData` wants) into a reusable buffer the page
//! wraps in an `ImageData`. No WebGL, no wgpu — the CPU rasteriser's
//! bytes reach the screen unchanged.

//! Native stub: the web shell only exists on wasm32. `keys` still
//! compiles natively so its table test runs on the host.

pub mod keys;

/// Re-exported for the shell and its tests; the one parser lives in
/// `mkboot::pack` (shared with the standalone native/mobile embeds).
pub use mkboot::pack::parse_pack;

/// Prepare suspended-dialog canvas pixels for one present: capture
/// the stepped frame on first use (or after a size change), else
/// restore it, erasing whatever the previous suspended tick painted
/// (overlay + live cursor) so blits cannot accumulate into trails.
fn frozen_prepare(base: &mut Option<Vec<u8>>, pixels: &mut [u8]) {
    match base {
        Some(b) if b.len() == pixels.len() => pixels.copy_from_slice(b),
        _ => *base = Some(pixels.to_owned()),
    }
}

#[cfg(target_arch = "wasm32")]
pub mod audio;

#[cfg(target_arch = "wasm32")]
mod shell {
    use super::audio;
    use super::frozen_prepare;
    use super::keys;
    use super::parse_pack;
    use gmrt::frame::{frame_with_background, FrameBackground, Input};
    use gmrt::message::{Answer, Message, MessageHost, Style};
    use parking_lot::Mutex;
    use std::collections::{BTreeMap, HashMap};
    use std::sync::Arc;
    use wasm_bindgen::prelude::*;

    // ---------------------------------------------------------------- host

    /// Shown over the frame the player is looking at; answers synchronously
    /// (button 0 / typed text) like the mobile host, because wasm-bindgen's
    /// main thread cannot block inside `ask`.
    #[derive(Debug, Clone)]
    struct WebHost {
        shared: Arc<Mutex<HostState>>,
        typed: Arc<Mutex<String>>,
    }

    #[derive(Debug)]
    struct HostState {
        current: Option<Message>,
        typed: String,
        style: Style,
        seen: Vec<String>,
    }

    impl Default for HostState {
        fn default() -> Self {
            HostState {
                current: None,
                typed: String::new(),
                style: Style::default(),
                seen: Vec::new(),
            }
        }
    }

    impl WebHost {
        fn new() -> Self {
            WebHost {
                shared: Arc::new(Mutex::new(HostState::default())),
                typed: Arc::new(Mutex::new(String::new())),
            }
        }
        fn open(&self) -> bool {
            self.shared.lock().current.is_some()
        }
        fn dismiss(&self) {
            self.typed.lock().clear();
            let mut s = self.shared.lock();
            s.current = None;
            s.typed.clear();
        }
        /// The answer the suspended dialog gets on dismissal: typed text
        /// for prompts (falling back to the game's default), button 1.
        fn pending_answer(&self) -> Option<Answer> {
            self.answer_for_button(1)
        }
        fn answer_for_button(&self, button: i32) -> Option<Answer> {
            let s = self.shared.lock();
            let message = s.current.as_ref()?;
            let text = if message.input.is_some() {
                if s.typed.is_empty() {
                    message.default.clone()
                } else {
                    s.typed.clone()
                }
            } else {
                message.default.clone()
            };
            Some(Answer { button, text })
        }
        /// Answer if a click at surface `(x, y)` dismisses the open dialog
        /// (prompt: buttons only; plain message: anywhere). `None` = focus.
        fn click_answer(&self, x: f64, y: f64, surface_w: u32, surface_h: u32) -> Option<Answer> {
            let s = self.shared.lock();
            let message = s.current.as_ref()?;
            let button =
                gmgfx::message_paint::click_button(message, &s.style, surface_w, surface_h, x, y)?;
            let text = if message.input.is_some() {
                if s.typed.is_empty() {
                    message.default.clone()
                } else {
                    s.typed.clone()
                }
            } else {
                message.default.clone()
            };
            Some(Answer { button, text })
        }
        fn commit_text(&self, text: &str) {
            let mut typed = self.typed.lock();
            typed.push_str(text);
            let mut s = self.shared.lock();
            if s.current
                .as_ref()
                .map(|m| m.input.is_some())
                .unwrap_or(false)
            {
                s.typed.push_str(text);
            }
        }
        /// Backspace in the edit field: pop one character from both buffers.
        fn backspace(&self) {
            self.typed.lock().pop();
            self.shared.lock().typed.pop();
        }
        /// Replace the edit field outright (the page's hidden prompt
        /// input owns its value and reports the full string on `input`;
        /// appending would double-type).
        fn set_prompt_text(&self, text: &str) {
            *self.typed.lock() = text.to_string();
            self.shared.lock().typed = text.to_string();
        }
        /// Is an input prompt (get_string/get_integer) currently open?
        /// The page focuses its hidden text input exactly then, which
        /// is what raises the soft keyboard on touch devices.
        fn prompt_open(&self) -> bool {
            self.shared
                .lock()
                .current
                .as_ref()
                .map(|m| m.input.is_some())
                .unwrap_or(false)
        }
        fn prompt_edit_at(&self, x: f64, y: f64, surface_w: u32, surface_h: u32) -> bool {
            let s = self.shared.lock();
            let Some(message) = s.current.as_ref() else {
                return false;
            };
            gmgfx::message_paint::edit_contains(message, &s.style, surface_w, surface_h, x, y)
        }
        fn overlay(
            &self,
            canvas: &mut gmgfx::canvas::Canvas,
            fonts: &std::collections::BTreeMap<i32, std::sync::Arc<gmdata::font::Font>>,
            backgrounds: &gmgfx::texture::BackgroundTable,
        ) {
            let s = self.shared.lock();
            let Some(message) = s.current.as_ref() else {
                return;
            };
            let typed = if message.input.is_some() {
                if s.typed.is_empty() {
                    Some(message.default.as_str())
                } else {
                    Some(s.typed.as_str())
                }
            } else {
                None
            };
            gmgfx::message_paint::paint_box(
                canvas,
                message,
                &s.style,
                fonts,
                Some(backgrounds),
                typed,
            );
        }
    }

    impl MessageHost for WebHost {
        fn ask(&mut self, message: &Message) -> Answer {
            // Deferring host: `ask_dialog` calls this only to publish the
            // message; the real answer arrives via `pending_answer` on
            // dismissal and the suspended statement re-runs to consume it.
            // Text typed before the prompt opened seeds the edit field.
            let seeded = if message.input.is_some() {
                std::mem::take(&mut *self.typed.lock())
            } else {
                String::new()
            };
            let mut s = self.shared.lock();
            s.seen.push(message.text.clone());
            s.current = Some(message.clone());
            s.typed = seeded;
            Answer {
                button: 0,
                text: message.default.clone(),
            }
        }
        fn defers_answers(&self) -> bool {
            true
        }
        fn set_style(&mut self, style: &Style) {
            self.shared.lock().style = style.clone();
        }
    }

    // ---------------------------------------------------------------- scene

    struct Scene {
        slot: usize,
        world: gmrt::world::World,
        renderer: gmgfx::renderer::FrameRenderer,
        room_width: u32,
        room_height: u32,
        surface: (u32, u32),
        colour: u32,
        room: Arc<gmdata::room::Room>,
    }

    struct Assets {
        textures: Arc<gmgfx::texture::SpriteTable>,
        backgrounds: Arc<gmgfx::texture::BackgroundTable>,
        fonts: BTreeMap<i32, Arc<gmdata::font::Font>>,
    }

    fn room_ref(game: &mkboot::Game, slot: usize) -> &Arc<gmdata::room::Room> {
        game.rooms
            .get(slot)
            .and_then(|r| r.as_ref())
            .or_else(|| game.rooms.iter().flatten().next())
            .expect("the game has no rooms")
    }

    impl Scene {
        #[allow(clippy::too_many_arguments)]
        fn enter_with(
            game: &mkboot::Game,
            assets: &Assets,
            slot: usize,
            carried: Vec<gmrt::instance::Instance>,
            first_boot: bool,
            globals: Option<(f64, f64, f64, HashMap<String, gmvm::value::Value>, u32)>,
            draw: Option<gmrt::draw::State>,
            canvas: Option<gmgfx::canvas::Canvas>,
            audio: &mut Option<Box<dyn gmrt::audio::Backend>>,
            host: &WebHost,
            load: Option<(gmrt::save::Save, u32)>,
            active_save_slot: u8,
        ) -> Result<Scene, Box<dyn std::error::Error>> {
            let room = game
                .rooms
                .get(slot)
                .and_then(|r| r.as_ref())
                .ok_or_else(|| format!("room slot {slot} is empty"))?
                .clone();
            let mut world = mkboot::world_with(game, &room, carried)?;
            world.current_room = Some(slot as i32);
            world.active_save_slot = Some(active_save_slot);
            if let Some(draw) = draw {
                world.draw.state = draw;
            }
            if let Some(backend) = audio.take() {
                world.audio = backend;
            }
            world.messages = Box::new(host.clone());
            // Settings lives inside the game menu (0.3.1): inject its
            // entry before Create/Room Start run.
            world.enable_settings_menu();
            if let Some((save, rng)) = load {
                world.rng = rng;
                let save_room = save.room;
                // The runner's reload state (in-game Quit does game_save +
                // game_restart to the title; Load then game_loads) rebuilds the
                // saved room from its own instance list and runs NO Create,
                // Room Start or room creation code (desktop parity:
                // loading_a_save_does_not_run_the_rooms_creation_code). Apply
                // the save dump directly; the full start_with Create/Room Start
                // pass ran unwanted sound_play/message/alarm side effects before
                // the dump overwrote the room defaults (e6cc880 over-correction).
                world.pending_load = Some(save);
                if !world.apply_pending_load() {
                    return Err(
                        format!("the save names room {save_room}, but {slot} was entered").into(),
                    );
                }
                // Web-only audio re-sync: playable-room creation_code is only
                // BGM sync (sound_loop/sound_stop/sound_isplaying). The native
                // reload runs none of it, but the web carries a single music
                // device across the title->load handover, so re-run just that
                // after the restore to switch the carried title track to this
                // room's BGM. Audio calls only: no sim/draw state changes.
                if !room.creation_code.is_empty() {
                    world.run_code(&room.creation_code)?;
                }
            } else {
                if let Some((lives, score, health, globals, rng)) = globals {
                    world.lives = lives;
                    world.score = score;
                    world.health = health;
                    world.globals = globals;
                    world.rng = rng;
                }
                mkboot::start_with(&mut world, &room, first_boot)?;
            }
            let views = gmrt::view::Views::from_room(&room);
            let surface = views.surface(room.width, room.height);
            let mut renderer = match canvas {
                Some(canvas) => {
                    let mut reused = gmgfx::renderer::FrameRenderer::blank();
                    reused.canvas = canvas;
                    reused.capture_into(&world, surface.0, surface.1);
                    reused
                }
                None => gmgfx::renderer::FrameRenderer::capture(&world, surface.0, surface.1),
            };
            renderer.textures = Arc::clone(&assets.textures);
            renderer.fonts = assets.fonts.clone();
            if views.draw_rect().is_some() {
                renderer.view = Some(gmgfx::renderer::ViewRect::of(&views.list[0]));
            }
            renderer.room(room.colour, &assets.backgrounds);
            // Bug 5: compose the destination's first picture before present.
            {
                let background = FrameBackground {
                    colour: room.colour,
                    layers: &room.backgrounds,
                    room: (room.width, room.height),
                };
                let _ = gmrt::frame::draw(
                    &mut world,
                    &mut renderer,
                    (room.width, room.height),
                    Some(&background),
                );
            }
            Ok(Scene {
                slot,
                world,
                renderer,
                room_width: room.width,
                room_height: room.height,
                surface,
                colour: room.colour,
                room,
            })
        }

        fn step(&mut self, input: &Input) -> Option<i32> {
            let background = FrameBackground {
                colour: self.colour,
                layers: &self.room.backgrounds,
                room: (self.room_width, self.room_height),
            };
            frame_with_background(
                &mut self.world,
                &mut self.renderer,
                input,
                (self.room_width, self.room_height),
                Some(background),
            )
            .ok()?;
            self.world.room_change.take()
        }

        fn handover(
            &mut self,
            game: &mkboot::Game,
            assets: &Assets,
            slot: usize,
            first_boot: bool,
            audio: &mut Option<Box<dyn gmrt::audio::Backend>>,
            host: &WebHost,
            active_save_slot: u8,
        ) -> bool {
            let pending = self.world.pending_load.take();
            let loaded = pending.filter(|save| save.room == slot as i32);
            let outgoing_input = self.world.input.clone();
            let draw = self.world.draw.state.clone();
            let mut canvas = Some(std::mem::replace(
                &mut self.renderer.canvas,
                gmgfx::canvas::Canvas::new(0, 0),
            ));
            let next = if let Some(save) = loaded {
                let carried_audio = self.world.audio_for_handover();
                *audio = Some(carried_audio);
                Scene::enter_with(
                    game,
                    assets,
                    slot,
                    Vec::new(),
                    false,
                    None,
                    Some(draw),
                    canvas.take(),
                    audio,
                    host,
                    Some((save, self.world.rng)),
                    active_save_slot,
                )
            } else {
                // The runner's restart (`FUN_0053e270(1)` -> `FUN_0053e404`)
                // fires Room End + Game End, drops every persistent copy,
                // and boots the title fresh — unlike a plain room change,
                // which carries persistent instances (Monkey, SCOREKEEP,
                // draw.bars, ...) into the next room. Carrying them here
                // drew the cage HUD on the title screen and broke
                // re-entry (the carried Monkey replaced the room's own).
                let _ = mkboot::end_room(&mut self.world, first_boot);
                let carried = if first_boot {
                    let _ = self.world.take_persistent();
                    Vec::new()
                } else {
                    self.world.take_persistent()
                };
                let (lives, score, health) =
                    (self.world.lives, self.world.score, self.world.health);
                let (globals, rng) = (self.world.globals.clone(), self.world.rng);
                *audio = Some(self.world.audio_for_handover());
                Scene::enter_with(
                    game,
                    assets,
                    slot,
                    carried,
                    first_boot,
                    if first_boot {
                        None
                    } else {
                        Some((lives, score, health, globals, rng))
                    },
                    Some(draw),
                    canvas.take(),
                    audio,
                    host,
                    None,
                    active_save_slot,
                )
            };
            match next {
                Ok(next) => {
                    *self = next;
                    self.world.stale_held_input(&outgoing_input);
                    true
                }
                Err(e) => {
                    web_sys::console::error_1(
                        &format!("handover to room {slot} failed: {e}").into(),
                    );
                    self.renderer.canvas =
                        gmgfx::canvas::Canvas::new(self.surface.0, self.surface.1);
                    false
                }
            }
        }
    }

    fn quit_dialog_message_and_style() -> (Message, Style) {
        let msg = Message::extended(
            "Quit the current session and\nreturn to the title screen?",
            vec!["Quit".into(), "Cancel".into()],
        );
        let style = Style {
            background: Some(gmrt::settings::PANEL_BACKGROUND as i32),
            width: 356,
            height: 150,
            text_font: ("Discriptionfont".into(), 10, 0, 0),
            button_font: ("Discriptionfont".into(), 10, 0, 0),
            alpha: 1.0,
        };
        (msg, style)
    }

    // ---------------------------------------------------------------- app

    struct App {
        game: Option<mkboot::Game>,
        assets: Option<Assets>,
        scene: Option<Scene>,
        audio: Option<Box<dyn gmrt::audio::Backend>>,
        keys: std::collections::BTreeSet<u32>,
        pressed: Vec<u32>,
        released: Vec<u32>,
        mouse: std::collections::BTreeSet<u32>,
        mouse_pressed: Vec<u32>,
        mouse_released: Vec<u32>,
        wheel_up: bool,
        wheel_down: bool,
        /// Last in-canvas mouse position (bug 2: outside reuses it, never (0,0)).
        mouse_pos: (f64, f64),
        last_inside: Option<(f64, f64)>,
        chars: Vec<u32>,
        host: WebHost,
        /// rAF accumulator deadline.
        next_step_ms: f64,
        quit: bool,
        /// The game asked to quit and the in-canvas confirmation box
        /// (`quit_dialog_message_and_style`) is open. The sim is paused
        /// until the player clicks Quit (sets `quit = true` -> frame 0
        /// reloads to title) or Cancel / Esc (resumes live).
        quit_pending: bool,
        quit_was_pending: bool,
        /// In-game Settings panel (0.3.1): state/geometry in
        /// `gmrt::settings`, paint in `gmgfx::settings_paint`. While
        /// open the sim keeps running behind it; clicks arrive via
        /// `settings_click` and return an action id for the page.
        settings: gmrt::settings::Settings,
        /// Opening-press gate for the suspended dialog (mirrors the
        /// native modal): presses are ignored until the click that
        /// opened the box has been released. Re-armed on the
        /// closed→open transition in tick.
        dialog_gate: gmgfx::message_paint::ClickGate,
        dialog_was_open: bool,
        /// True once at least one real present has filled `rgba` (the
        /// zero-step present skip in `tick` must never skip the first).
        presented_once: bool,
        /// Pixels of the last stepped frame, captured before the
        /// first suspended present (dialog/settings open, sim not
        /// stepping). Every suspended tick restores them before
        /// repainting overlay + cursor, so repeated blits cannot
        /// accumulate on the canvas (cursor trail). Dropped on the
        /// next stepped present; recaptured when the size changes.
        frozen_base: Option<Vec<u8>>,
        /// Reusable RGBA present buffer.
        rgba: Vec<u8>,
        /// Active local save slot (0..3), mirrored to `monkeystory-active-slot.txt`.
        active_slot: u8,
        /// State shared across multi-step slot/cloud/compare flows.
        selected_local_slot: u8,
        selected_cloud_slot: u8,
        selected_cloud_write_id: String,
        last_copy_code: String,
        pending_import_bytes: Option<Vec<u8>>,
        pending_import_summary: Option<gmrt::save::SaveSummary>,
        pending_import_source: String,
        pending_import_slot: u8,
        cloud_bank: gmrt::slots::CloudSlotBank,
    }

    impl App {
        fn new() -> Self {
            App {
                game: None,
                assets: None,
                scene: None,
                audio: None,
                keys: Default::default(),
                pressed: Vec::new(),
                released: Vec::new(),
                mouse: Default::default(),
                mouse_pressed: Vec::new(),
                mouse_released: Vec::new(),
                wheel_up: false,
                wheel_down: false,
                mouse_pos: (0.0, 0.0),
                last_inside: None,
                chars: Vec::new(),
                host: WebHost::new(),
                next_step_ms: 0.0,
                quit: false,
                quit_pending: false,
                quit_was_pending: false,
                settings: gmrt::settings::Settings::new(true, "Dynamic"),
                dialog_gate: gmgfx::message_paint::ClickGate::new(false),
                dialog_was_open: false,
                presented_once: false,
                frozen_base: None,
                rgba: Vec::new(),
                active_slot: 0,
                selected_local_slot: 0,
                selected_cloud_slot: 0,
                selected_cloud_write_id: String::new(),
                last_copy_code: String::new(),
                pending_import_bytes: None,
                pending_import_summary: None,
                pending_import_source: String::new(),
                pending_import_slot: 0,
                cloud_bank: gmrt::slots::CloudSlotBank::default(),
            }
        }

        fn boot(&mut self, files: &HashMap<String, Arc<[u8]>>) -> Result<(), String> {
            let dir = gmrt::world::persistent_data_dir();
            gmrt::slots::migrate_legacy_save_if_needed(&dir);
            self.active_slot = gmrt::slots::active_slot(&dir);
            let read = |path: &str| files.get(path).map(Arc::clone);
            let mut game = mkboot::tree::load_tree_from(&read).map_err(|e| e.to_string())?;
            let mut textures: gmgfx::texture::SpriteTable = mkboot::textures(&game).into();
            let backgrounds: gmgfx::texture::BackgroundTable = mkboot::backgrounds(&game).into();
            let fonts = mkboot::fonts(&game);
            gmgfx::settings_paint::install_menu_entry_art(&mut textures);
            let mut audio: Option<Box<dyn gmrt::audio::Backend>> =
                Some(Box::new(audio::WebAudioBackend::new(&game)));
            self.assets = Some(Assets {
                textures: Arc::new(textures),
                backgrounds: Arc::new(backgrounds),
                fonts,
            });
            let slot = *game.room_order.first().ok_or("empty room order")? as usize;
            let assets = self.assets.as_ref().unwrap();
            let scene = Scene::enter_with(
                &game,
                assets,
                slot,
                Vec::new(),
                true,
                None,
                None,
                None,
                &mut audio,
                &self.host,
                None,
                self.active_slot,
            )
            .map_err(|e| e.to_string())?;
            self.audio = audio;
            self.scene = Some(scene);
            game.shed_payloads();
            self.game = Some(game);
            Ok(())
        }

        /// Map canvas pixels to surface (port) coordinates, like mobile's
        /// `to_surface` without the window: the page sends canvas-relative
        /// coordinates already scaled to surface size. View inverse applied
        /// here so game events see room coordinates.
        fn to_surface(&self, x: f64, y: f64) -> (f64, f64) {
            match self.scene.as_ref().and_then(|s| s.renderer.view.as_ref()) {
                Some(v) => (
                    (x - v.px) / v.sx + v.x as f64,
                    (y - v.py) / v.sy + v.y as f64,
                ),
                None => (x, y),
            }
        }

        fn surface_size(&self) -> (u32, u32) {
            self.scene.as_ref().map(|s| s.surface).unwrap_or((640, 480))
        }

        fn is_on_title(&self) -> bool {
            let (Some(game), Some(scene)) = (self.game.as_ref(), self.scene.as_ref()) else {
                return true;
            };
            let first = game.room_order.first().copied().unwrap_or(0) as usize;
            if scene.slot == first {
                return true;
            }
            game.rooms
                .get(scene.slot)
                .and_then(|r| r.as_ref())
                .map(|r| r.name == "Monkey Story" || r.name == "Inputname")
                .unwrap_or(false)
        }

        fn open_local_slot_picker(
            &mut self,
            flow: gmrt::settings::SlotPickerFlow,
            status: impl Into<String>,
        ) {
            let dir = gmrt::world::persistent_data_dir();
            let summaries = gmrt::slots::read_local_summaries(&dir);
            let now = gmrt::save::wall_now_ms();
            self.settings
                .show_slot_picker(flow, summaries, self.active_slot, status, now);
        }

        fn save_live_to_slot(&mut self, slot: u8) -> Result<(), String> {
            let Some(scene) = self.scene.as_mut() else {
                return Err("No active game session.".into());
            };
            let save = scene.world.capture_save();
            let bytes = gmrt::save::to_bytes(&save);
            let dir = gmrt::world::persistent_data_dir();
            gmrt::slots::write_local_slot(&dir, slot, &bytes).map_err(|e| e.to_string())?;
            gmrt::slots::set_active_slot(&dir, slot);
            self.active_slot = slot;
            scene.world.active_save_slot = Some(slot);
            Ok(())
        }

        fn load_local_slot_live(&mut self, slot: u8) -> Result<(), String> {
            let dir = gmrt::world::persistent_data_dir();
            let Some(bytes) = gmrt::slots::read_local_slot(&dir, slot) else {
                return Err(format!("Slot {} is empty.", slot + 1));
            };
            let Some(save) = gmrt::save::from_bytes(&bytes) else {
                return Err(format!("Slot {} is corrupted.", slot + 1));
            };
            let (Some(game), Some(assets), Some(scene)) = (
                self.game.as_ref(),
                self.assets.as_ref(),
                self.scene.as_mut(),
            ) else {
                return Err("Game not ready.".into());
            };
            if save.game_id != scene.world.game_id {
                return Err("That save is for a different game version.".into());
            }
            let target = save.room;
            if target < 0 || !scene.world.room_order.contains(&target) {
                return Err("That save points to an invalid room.".into());
            }
            gmrt::slots::set_active_slot(&dir, slot);
            self.active_slot = slot;
            scene.world.pending_load = Some(save);
            let mut audio = self.audio.take();
            let ok = scene.handover(
                game,
                assets,
                target as usize,
                false,
                &mut audio,
                &self.host,
                slot,
            );
            self.audio = audio;
            if !ok {
                return Err(format!("Failed to load Slot {}.", slot + 1));
            }
            self.clear_input();
            self.settings.close();
            self.frozen_base = None;
            self.next_step_ms = 0.0;
            Ok(())
        }

        fn start_new_game_in_slot(&mut self, slot: u8) -> Result<(), String> {
            let dir = gmrt::world::persistent_data_dir();
            gmrt::slots::set_active_slot(&dir, slot);
            self.active_slot = slot;
            let (Some(game), Some(assets), Some(scene)) = (
                self.game.as_ref(),
                self.assets.as_ref(),
                self.scene.as_mut(),
            ) else {
                return Err("Game not ready.".into());
            };
            let first = game.room_order.first().copied().unwrap_or(0) as usize;
            let inputname = game
                .rooms
                .iter()
                .position(|r| r.as_ref().map(|r| r.name == "Inputname").unwrap_or(false))
                .ok_or("Inputname room not found.")?;
            let mut audio = self.audio.take();
            if scene.slot != first {
                // Clean restart through the Title room first so persistent
                // HUD drops and Prep/cursorobject initialize freshly.
                let _ = scene.handover(game, assets, first, true, &mut audio, &self.host, slot);
            }
            let ok = scene.handover(game, assets, inputname, false, &mut audio, &self.host, slot);
            self.audio = audio;
            if !ok {
                return Err("Failed to start new game.".into());
            }
            self.clear_input();
            self.settings.close();
            self.frozen_base = None;
            self.next_step_ms = 0.0;
            Ok(())
        }

        fn begin_import_bytes(&mut self, bytes: Vec<u8>, source: String) -> Result<(), String> {
            let Some(summary) = gmrt::save::SaveSummary::from_bytes(&bytes, 0) else {
                return Err("That is not a valid MonkeyStory save.".into());
            };
            self.pending_import_bytes = Some(bytes);
            self.pending_import_summary = Some(summary);
            self.pending_import_source = source.clone();
            self.open_local_slot_picker(gmrt::settings::SlotPickerFlow::ImportDest { source }, "");
            Ok(())
        }

        fn commit_import_to_slot(&mut self, slot: u8, bytes: Vec<u8>) -> Result<(), String> {
            let dir = gmrt::world::persistent_data_dir();
            gmrt::slots::write_local_slot(&dir, slot, &bytes).map_err(|e| e.to_string())?;
            let on_title = self.is_on_title();
            if !on_title && slot == self.active_slot && self.load_local_slot_live(slot).is_ok() {
                return Ok(());
            }
            if on_title {
                self.open_local_slot_picker(
                    gmrt::settings::SlotPickerFlow::TitleLoad,
                    format!("Imported into Slot {}. Click Load to play!", slot + 1),
                );
            } else {
                self.settings.show_notice(
                    "Import complete",
                    format!("Saved to Slot {}. Use Save Slots to load it.", slot + 1),
                    false,
                );
            }
            Ok(())
        }

        fn handle_settings_click(&mut self, x: f64, y: f64) -> u8 {
            use gmrt::settings::{SettingsAction, SettingsView, SlotPickerFlow};
            if !self.settings.is_open() {
                return 0;
            }
            let (w, h) = self.surface_size();
            let flow_before = match &self.settings.view {
                SettingsView::SlotPicker { flow, .. } => Some(flow.clone()),
                _ => None,
            };
            let action = self.settings.click(x, y, w as f64, h as f64);
            if !self.settings.is_open() {
                self.next_step_ms = 0.0;
            }
            let Some(action) = action else {
                return 0;
            };
            match action {
                SettingsAction::CycleResolution => 1,
                SettingsAction::OpenSaveSlots => {
                    let flow = if self.is_on_title() {
                        SlotPickerFlow::TitleLoad
                    } else {
                        SlotPickerFlow::ManageLocal
                    };
                    self.open_local_slot_picker(flow, "");
                    0
                }
                SettingsAction::SaveToSlot(slot) => {
                    match self.save_live_to_slot(slot) {
                        Ok(()) => self.open_local_slot_picker(
                            SlotPickerFlow::ManageLocal,
                            format!("Saved to Slot {}!", slot + 1),
                        ),
                        Err(e) => self.open_local_slot_picker(
                            SlotPickerFlow::ManageLocal,
                            format!("Save failed: {e}"),
                        ),
                    }
                    0
                }
                SettingsAction::LoadFromSlot(slot) => {
                    if let Err(e) = self.load_local_slot_live(slot) {
                        self.settings.show_notice("Load failed", e, false);
                    }
                    0
                }
                SettingsAction::NewGameSlot(slot) => {
                    if let Err(e) = self.start_new_game_in_slot(slot) {
                        self.settings.show_notice("New Game failed", e, false);
                    }
                    0
                }
                SettingsAction::OpenSettingsFromTitle => 0,
                SettingsAction::ExportSave => {
                    self.open_local_slot_picker(SlotPickerFlow::ExportFile, "");
                    0
                }
                SettingsAction::ExportCode => {
                    self.open_local_slot_picker(SlotPickerFlow::ExportCode, "");
                    0
                }
                SettingsAction::ImportSave => 3,
                SettingsAction::ImportCode => {
                    self.settings
                        .show_paste_code("", "Press Ctrl+V / Cmd+V or click Paste.");
                    5
                }
                SettingsAction::CloudUpload => {
                    self.open_local_slot_picker(SlotPickerFlow::CloudUploadLocal, "");
                    0
                }
                SettingsAction::CloudDownload => 7,
                SettingsAction::Close => 8,
                SettingsAction::CopyCodeAgain => 9,
                SettingsAction::PasteFromClipboard => 10,
                SettingsAction::ConfirmPasteImport => {
                    let text = self.settings.paste_input().to_string();
                    let Some(bytes) = gmrt::save::import_code(&text) else {
                        self.settings
                            .set_status("That code is not valid (corrupted or truncated?).");
                        return 0;
                    };
                    if let Err(e) = self.begin_import_bytes(bytes, "SAVE CODE".into()) {
                        self.settings.set_status(e);
                    }
                    0
                }
                SettingsAction::BackToMain => 12,
                SettingsAction::PickSlot(slot) => {
                    let Some(flow) = flow_before else {
                        return 0;
                    };
                    let dir = gmrt::world::persistent_data_dir();
                    match flow {
                        SlotPickerFlow::ExportFile => {
                            self.selected_local_slot = slot;
                            2
                        }
                        SlotPickerFlow::ExportCode => {
                            let Some(bytes) = gmrt::slots::read_local_slot(&dir, slot) else {
                                return 0;
                            };
                            let Some(code) = gmrt::save::export_code(&bytes) else {
                                self.settings.show_notice(
                                    "Copy transfer code",
                                    format!("Could not encode Slot {}.", slot + 1),
                                    false,
                                );
                                return 0;
                            };
                            self.selected_local_slot = slot;
                            self.last_copy_code = code.clone();
                            self.settings.show_copy_code(code, "Copying...");
                            4
                        }
                        SlotPickerFlow::CloudUploadLocal => {
                            if gmrt::slots::read_local_slot(&dir, slot).is_none() {
                                return 0;
                            }
                            self.selected_local_slot = slot;
                            6
                        }
                        SlotPickerFlow::CloudUploadTarget { local_slot, .. } => {
                            self.selected_local_slot = local_slot;
                            self.selected_cloud_slot = slot;
                            self.selected_cloud_write_id = self
                                .cloud_bank
                                .write_ids
                                .get(slot as usize)
                                .and_then(|o| o.clone())
                                .unwrap_or_default();
                            13
                        }
                        SlotPickerFlow::CloudDownloadSource => {
                            let Some(bytes) = self
                                .cloud_bank
                                .bytes
                                .get(slot as usize)
                                .and_then(|o| o.clone())
                            else {
                                return 0;
                            };
                            let fallback_ms = self
                                .cloud_bank
                                .summaries
                                .get(slot as usize)
                                .and_then(|s| s.as_ref())
                                .map(|s| s.saved_at_ms)
                                .unwrap_or(0);
                            let Some(summary) =
                                gmrt::save::SaveSummary::from_bytes(&bytes, fallback_ms)
                            else {
                                self.settings.show_notice(
                                    "Cloud Download",
                                    format!("Cloud Slot {} is not a valid save.", slot + 1),
                                    false,
                                );
                                return 0;
                            };
                            let source = format!("CLOUD SLOT {}", slot + 1);
                            self.pending_import_bytes = Some(bytes);
                            self.pending_import_summary = Some(summary);
                            self.pending_import_source = source.clone();
                            self.open_local_slot_picker(SlotPickerFlow::ImportDest { source }, "");
                            0
                        }
                        SlotPickerFlow::ImportDest { source } => {
                            let Some(bytes) = self.pending_import_bytes.clone() else {
                                self.settings.view = SettingsView::Main;
                                return 0;
                            };
                            let Some(incoming) = self.pending_import_summary.clone() else {
                                self.settings.view = SettingsView::Main;
                                return 0;
                            };
                            if let Some(existing_bytes) = gmrt::slots::read_local_slot(&dir, slot) {
                                let current = gmrt::save::SaveSummary::from_bytes(
                                    &existing_bytes,
                                    gmrt::save::file_mtime_ms(&gmrt::slots::local_slot_path(
                                        &dir, slot,
                                    )),
                                )
                                .unwrap_or_default();
                                self.pending_import_slot = slot;
                                self.settings.show_compare(
                                    slot,
                                    source,
                                    current,
                                    incoming,
                                    gmrt::save::wall_now_ms(),
                                );
                            } else {
                                self.pending_import_bytes = None;
                                self.pending_import_summary = None;
                                if let Err(e) = self.commit_import_to_slot(slot, bytes) {
                                    self.settings.show_notice("Import failed", e, false);
                                }
                            }
                            0
                        }
                        _ => 0,
                    }
                }
                SettingsAction::CompareKeepCurrent => {
                    let slot = self.pending_import_slot;
                    self.pending_import_bytes = None;
                    self.pending_import_summary = None;
                    if self.is_on_title() {
                        self.open_local_slot_picker(
                            SlotPickerFlow::TitleLoad,
                            format!("Kept existing Slot {} save.", slot + 1),
                        );
                    } else {
                        self.settings.show_notice(
                            "Import cancelled",
                            format!("Kept existing Slot {} save.", slot + 1),
                            false,
                        );
                    }
                    0
                }
                SettingsAction::CompareUseIncoming => {
                    let slot = self.pending_import_slot;
                    let bytes = self.pending_import_bytes.take();
                    self.pending_import_summary = None;
                    if let Some(bytes) = bytes {
                        if let Err(e) = self.commit_import_to_slot(slot, bytes) {
                            self.settings.show_notice("Import failed", e, false);
                        }
                    } else {
                        self.settings.view = SettingsView::Main;
                    }
                    0
                }
            }
        }

        /// Drop every held/edge key and mouse button (blur / handover reset).
        fn clear_input(&mut self) {
            self.keys.clear();
            self.pressed.clear();
            self.released.clear();
            self.mouse.clear();
            self.mouse_pressed.clear();
            self.mouse_released.clear();
            self.wheel_up = false;
            self.wheel_down = false;
        }

        /// Dismiss the open dialog with `answer` and resume the
        /// suspended statement. Enter/button clicks route here so the
        /// player's typed text reaches the game instead of a default.
        fn dismiss_dialog(&mut self) {
            let Some(answer) = self.host.pending_answer() else {
                self.host.dismiss();
                return;
            };
            self.dismiss_with(answer);
        }

        fn dismiss_with(&mut self, answer: Answer) {
            self.host.dismiss();
            if let Some(scene) = self.scene.as_mut() {
                let _ = scene.world.resume_dialog(answer);
            }
        }

        /// Pointer press while a dialog is open: gated, then routed by
        /// the shared click rule (prompt buttons submit; anything else
        /// is focus). Returns true when consumed by the dialog.
        fn dialog_press(&mut self, x: f64, y: f64) -> bool {
            if !self.host.open() {
                return false;
            }
            if !self.dialog_gate.accepts_press() {
                return true;
            }
            let (sw, sh) = self.surface_size();
            if let Some(answer) = self.host.click_answer(x, y, sw, sh) {
                self.dismiss_with(answer);
            }
            true
        }

        /// One rAF tick: run up to `max_steps` fixed 30 Hz steps (Review
        /// Focus 1: a backgrounded tab resumes without a catch-up spiral),
        /// handle room change/restart/quit, paint the message overlay, and
        /// refill the RGBA present buffer. Returns false once quit.
        fn tick(&mut self, now_ms: f64) -> bool {
            if self.quit {
                return false;
            }
            let (Some(game), Some(assets), Some(scene)) = (
                self.game.as_ref(),
                self.assets.as_ref(),
                self.scene.as_mut(),
            ) else {
                return !self.quit;
            };
            // Settings open: the sim keeps running behind the panel
            // (cursor follows the mouse); the panel paints after the
            // frame below, under the cursor.
            let speed = room_ref(game, scene.slot).speed.max(1) as f64;
            let seat = 1000.0 / speed;
            if self.next_step_ms == 0.0 {
                self.next_step_ms = now_ms + seat;
            }
            let mut steps = 0;
            // A suspended dialog (deferring host) or quit confirmation
            // pauses the sim: the box stays up until dismissed. Re-anchor
            // so no catch-up burst fires, and drain queued edges so they
            // cannot replay as fresh presses after resume.
            let modal_paused = scene.world.dialog_pending() || self.quit_pending;
            if modal_paused {
                self.next_step_ms = now_ms + seat;
                self.pressed.clear();
                self.released.clear();
                self.mouse_pressed.clear();
                self.mouse_released.clear();
                self.wheel_up = false;
                self.wheel_down = false;
            }
            while now_ms >= self.next_step_ms
                && steps < 3
                && !scene.world.dialog_pending()
                && !self.quit_pending
            {
                let input = Input {
                    keys: self.keys.iter().copied().collect(),
                    pressed: std::mem::take(&mut self.pressed),
                    released: std::mem::take(&mut self.released),
                    mouse: self.mouse.iter().copied().collect(),
                    mouse_pressed: std::mem::take(&mut self.mouse_pressed),
                    mouse_released: std::mem::take(&mut self.mouse_released),
                    mouse_x: self.mouse_pos.0,
                    mouse_y: self.mouse_pos.1,
                    chars: std::mem::take(&mut self.chars),
                    wheel_up: std::mem::take(&mut self.wheel_up),
                    wheel_down: std::mem::take(&mut self.wheel_down),
                };
                // Pass-23 pre-raster skip, armed only with no message open
                // (mobile/desktop parity; the overlay paints into the
                // canvas after the frame, outside the signature).
                scene.world.skip_signature = !self.host.open() && !self.settings.is_open();
                let target = scene.step(&input);
                let restart = scene.world.restart;
                let quit = scene.world.quit;
                scene.world.restart = false;
                scene.world.quit = false;
                let mut handover_happened = false;
                let mut audio = self.audio.take();
                if quit {
                    // Suspend for the page's quit confirmation (web
                    // modal): the sim state is kept intact so a
                    // cancelled quit resumes seamlessly; `frame`
                    // packs MAX and `confirm_quit` resolves it.
                    self.quit_pending = true;
                } else if let Some(target) = target {
                    let slot = if target < 0 {
                        scene.slot
                    } else {
                        target as usize
                    };
                    if game.rooms.get(slot).and_then(|r| r.as_ref()).is_none() {
                        // Empty slot: skip (desktop/mobile behaviour).
                    } else {
                        if scene.handover(
                            game,
                            assets,
                            slot,
                            false,
                            &mut audio,
                            &self.host,
                            self.active_slot,
                        ) {
                            handover_happened = true;
                        }
                    }
                } else if restart {
                    let first = game.room_order.first().copied().unwrap_or(0) as usize;
                    if scene.handover(
                        game,
                        assets,
                        first,
                        true,
                        &mut audio,
                        &self.host,
                        self.active_slot,
                    ) {
                        handover_happened = true;
                    }
                }
                self.audio = audio;
                if handover_happened {
                    // The runner clears the key/mouse tables on every room
                    // entry (reset_input) and requires release+repress; drop
                    // the web held/edge state too. Otherwise a keyup swallowed
                    // by a modal/settings/focus loss survives restart -> title
                    // -> load: the first handover masks it in the title, the
                    // second sees an empty outgoing table and unmasks it, and
                    // the stuck key blocks the no-key standing event forever.
                    self.keys.clear();
                    self.pressed.clear();
                    self.released.clear();
                    self.mouse.clear();
                    self.mouse_pressed.clear();
                    self.mouse_released.clear();
                    self.wheel_up = false;
                    self.wheel_down = false;
                }
                if self.quit || self.quit_pending {
                    break;
                }
                self.next_step_ms += seat;
                steps += 1;
            }
            // Arm the opening-press gate on the closed→open transition:
            // the press that opened this box, still held, must not
            // answer the dialog it just opened.
            let open_now = self.host.open();
            let quit_now = self.quit_pending;
            if (open_now && !self.dialog_was_open) || (quit_now && !self.quit_was_pending) {
                self.dialog_gate = gmgfx::message_paint::ClickGate::new(!self.mouse.is_empty());
                // Re-rasterize the last presented frame WITHOUT the trailing
                // cursorobject ops before capturing the frozen modal base: the
                // dialog suspends before present, so the canvas still holds
                // the previous frame with the engine cursor baked at the click
                // spot. present_without_cursor replays world+overlay minus the
                // cursor tail so the frozen background has no baked hand under
                // the live modal cursor.
                let background = FrameBackground {
                    colour: scene.colour,
                    layers: &scene.room.backgrounds,
                    room: (scene.room_width, scene.room_height),
                };
                gmrt::frame::present_without_cursor(
                    &scene.world,
                    &mut scene.renderer,
                    (scene.room_width, scene.room_height),
                    Some(&background),
                );
                self.frozen_base = Some(scene.renderer.canvas.pixels.clone());
            }
            self.dialog_was_open = open_now;
            self.quit_was_pending = quit_now;
            if now_ms >= self.next_step_ms {
                // Fell behind by more than the cap: re-anchor (Review Focus 1).
                self.next_step_ms = now_ms + seat;
            }
            // Message + Settings + Quit overlays painted into the canvas
            // before present (mobile parity; never into the recorded draw
            // list).
            if let Some(gmvm::value::Value::Real(n)) = scene.world.globals.get("ms_settings_open") {
                if *n != 0.0 {
                    scene
                        .world
                        .globals
                        .insert("ms_settings_open".into(), gmvm::value::Value::Real(0.0));
                    self.settings.open();
                }
            }
            if let Some(gmvm::value::Value::Real(n)) = scene.world.globals.get("ms_load_slots_open")
            {
                if *n != 0.0 {
                    scene
                        .world
                        .globals
                        .insert("ms_load_slots_open".into(), gmvm::value::Value::Real(0.0));
                    let dir = gmrt::world::persistent_data_dir();
                    let summaries = gmrt::slots::read_local_summaries(&dir);
                    self.settings.show_slot_picker(
                        gmrt::settings::SlotPickerFlow::TitleLoad,
                        summaries,
                        self.active_slot,
                        "",
                        gmrt::save::wall_now_ms(),
                    );
                }
            }
            let message_open = self.host.open();
            let settings_open = self.settings.is_open();
            if steps > 0 && !message_open && !quit_now {
                // A fresh stepped frame with no modal supersedes any frozen base.
                self.frozen_base = None;
            }
            if steps > 0 || message_open || quit_now || settings_open || !self.presented_once {
                if message_open || quit_now || steps == 0 {
                    frozen_prepare(&mut self.frozen_base, &mut scene.renderer.canvas.pixels);
                }
                self.host.overlay(
                    &mut scene.renderer.canvas,
                    &scene.renderer.fonts,
                    &assets.backgrounds,
                );
                if message_open {
                    Self::paint_web_cursor_at(scene, assets, self.mouse_pos);
                }
                if quit_now {
                    let (qmsg, qstyle) = quit_dialog_message_and_style();
                    gmgfx::message_paint::paint_box(
                        &mut scene.renderer.canvas,
                        &qmsg,
                        &qstyle,
                        &scene.renderer.fonts,
                        Some(&assets.backgrounds),
                        None,
                    );
                    Self::paint_web_cursor_at(scene, assets, self.mouse_pos);
                }
                if settings_open && !quit_now {
                    if let Some(f) =
                        gmgfx::settings_paint::pick_font(&scene.renderer.fonts, "Arial", 10, false)
                    {
                        let font = Arc::new(f.clone());
                        gmgfx::settings_paint::paint_settings(
                            &mut scene.renderer.canvas,
                            &font,
                            &font,
                            &self.settings,
                            Some(&assets.backgrounds),
                        );
                        Self::paint_web_cursor(scene, assets);
                    }
                }
                self.present_rgba();
                self.presented_once = true;
            }
            !self.quit
        }

        /// Re-blit the cursor at a live surface position over the
        /// message overlay. The surface position is room/view space;
        /// map it through the view inverse the same way instance
        /// positions map forward in `paint_web_cursor`.
        fn paint_web_cursor_at(scene: &mut Scene, assets: &Assets, mouse: (f64, f64)) {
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
                let (mut sx, mut sy) = mouse;
                if let Some(v) = &scene.renderer.view {
                    sx = (mouse.0 - v.x as f64) * v.sx + v.px;
                    sy = (mouse.1 - v.y as f64) * v.sy + v.py;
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
                &assets.textures,
                sprite,
                frame,
                origin,
                sx,
                sy,
            );
        }

        /// Re-blit the game's cursor over the Settings panel (#6).
        fn paint_web_cursor(scene: &mut Scene, assets: &Assets) {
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
                &assets.textures,
                sprite,
                frame,
                origin,
                sx,
                sy,
            );
        }

        /// BGRA (canvas) → RGBA (putImageData) into the reusable buffer.
        fn present_rgba(&mut self) {
            let Some(scene) = self.scene.as_ref() else {
                return;
            };
            let (w, h) = scene.surface;
            let px = &scene.renderer.canvas.pixels;
            self.rgba.clear();
            self.rgba.resize((w * h * 4) as usize, 0);
            for i in 0..(w * h) as usize {
                let (b, g, r, a) = (px[i * 4], px[i * 4 + 1], px[i * 4 + 2], px[i * 4 + 3]);
                self.rgba[i * 4] = r;
                self.rgba[i * 4 + 1] = g;
                self.rgba[i * 4 + 2] = b;
                self.rgba[i * 4 + 3] = a;
            }
        }
    }

    // ---------------------------------------------------------------- exports

    thread_local! {
        static APP: std::cell::RefCell<Option<App>> = const { std::cell::RefCell::new(None) };
    }

    fn with_app<R>(f: impl FnOnce(&mut App) -> R) -> Option<R> {
        APP.with(|a| a.borrow_mut().as_mut().map(f))
    }

    /// Boot from the fetched pack bytes. Returns Ok("") on success or an
    /// error string the page shows in its loading UI (never a half-booted
    /// black canvas — Review Focus 3).
    #[wasm_bindgen]
    pub fn init(pack: &[u8]) -> String {
        let files = match parse_pack(pack) {
            Ok(f) => f,
            Err(e) => return format!("pack error: {e}"),
        };
        let mut app = App::new();
        match app.boot(&files) {
            Ok(()) => {
                APP.with(|a| *a.borrow_mut() = Some(app));
                String::new()
            }
            Err(e) => format!("boot error: {e}"),
        }
    }

    /// One rAF tick. Returns the surface `(w, h)` packed as `w<<32|h`, or 0
    /// when there is nothing to present / the game quit (page reloads to
    /// title). While `quit_pending` is true, the in-canvas confirmation
    /// dialog is painted and `frame` keeps returning `(w, h)`.
    #[wasm_bindgen]
    pub fn frame(now_ms: f64) -> u64 {
        with_app(|app| {
            if !app.tick(now_ms) {
                return 0;
            }
            let (w, h) = app.surface_size();
            ((w as u64) << 32) | h as u64
        })
        .unwrap_or(0)
    }

    /// The game asked to quit (in-game Quit button / `game_end`): true
    /// while the in-canvas confirmation dialog is open.
    #[wasm_bindgen]
    pub fn quit_pending() -> bool {
        with_app(|app| app.quit_pending).unwrap_or(false)
    }

    /// Resolve a pending quit: `true` confirms (the next `frame`
    /// returns 0 and the page reloads to title); `false` cancels (the
    /// sim resumes cleanly). No-op when nothing is pending.
    #[wasm_bindgen]
    pub fn confirm_quit(confirm: bool) {
        with_app(|app| {
            if !app.quit_pending {
                return;
            }
            app.quit_pending = false;
            app.frozen_base = None;
            if confirm {
                app.quit = true;
            } else {
                // Cancel: re-anchor the step clock so the suspended
                // interval does not replay as a catch-up burst.
                app.next_step_ms = 0.0;
            }
        });
    }

    /// Settings panel (0.3.1): open it. The page calls this via its
    /// Settings toolbar button; in-game, the menu entry opens it
    /// through the world's `ms_settings_open` signal (`tick` polls
    /// it). The page syncs its `settingsOpenJs` mirror from
    /// [`settings_is_open`] each frame.
    #[wasm_bindgen]
    pub fn settings_open() {
        with_app(|app| app.settings.open());
    }

    /// Close the panel and resume (re-anchor the step clock).
    #[wasm_bindgen]
    pub fn settings_close() {
        with_app(|app| {
            app.settings.close();
            app.next_step_ms = 0.0;
        });
    }

    /// Sync the resolution label the panel shows (page owns the mode).
    #[wasm_bindgen]
    pub fn settings_set_resolution(label: &str) {
        with_app(|app| app.settings.res_label = label.to_string());
    }

    /// Feed the browser's `Date.now()` wall clock into `gmrt::save` so
    /// saved timestamps and relative age strings work on wasm32.
    #[wasm_bindgen]
    pub fn set_wall_clock_ms(ms: f64) {
        if ms.is_finite() && ms > 0.0 {
            gmrt::save::set_wall_clock_ms(ms as u64);
        }
    }

    #[wasm_bindgen]
    pub fn read_slot_bytes(slot: u8) -> Vec<u8> {
        gmrt::slots::read_local_slot(&gmrt::world::persistent_data_dir(), slot).unwrap_or_default()
    }

    #[wasm_bindgen]
    pub fn save_slot_filename(slot: u8) -> String {
        format!("monkeystory_slot{}.msav", (slot as usize).min(2) + 1)
    }

    #[wasm_bindgen]
    pub fn cloud_slot_filename(slot: u8) -> String {
        gmrt::slots::cloud_slot_name(slot).to_string()
    }

    #[wasm_bindgen]
    pub fn settings_selected_slot() -> u8 {
        with_app(|app| app.selected_local_slot).unwrap_or(0)
    }

    #[wasm_bindgen]
    pub fn settings_selected_cloud_slot() -> u8 {
        with_app(|app| app.selected_cloud_slot).unwrap_or(0)
    }

    #[wasm_bindgen]
    pub fn settings_selected_cloud_write_id() -> String {
        with_app(|app| app.selected_cloud_write_id.clone()).unwrap_or_default()
    }

    #[wasm_bindgen]
    pub fn settings_last_copy_code() -> String {
        with_app(|app| app.last_copy_code.clone()).unwrap_or_default()
    }

    #[wasm_bindgen]
    pub fn settings_begin_import_bytes(bytes: &[u8], source: &str) -> String {
        with_app(
            |app| match app.begin_import_bytes(bytes.to_vec(), source.to_string()) {
                Ok(()) => String::new(),
                Err(e) => e,
            },
        )
        .unwrap_or_else(|| "Game not ready.".into())
    }

    #[wasm_bindgen]
    pub fn settings_cloud_reset_bank() {
        with_app(|app| {
            app.cloud_bank = gmrt::slots::CloudSlotBank::default();
        });
    }

    #[wasm_bindgen]
    pub fn settings_cloud_set_slot(slot: u8, bytes: &[u8], write_id: &str, modified_ms: f64) {
        let idx = slot as usize;
        if idx >= gmrt::slots::CLOUD_SLOT_COUNT {
            return;
        }
        with_app(|app| {
            let wid = if write_id.trim().is_empty() {
                None
            } else {
                Some(write_id.trim().to_string())
            };
            app.cloud_bank.write_ids[idx] = wid;
            if !bytes.is_empty() {
                let fallback_ms = if modified_ms.is_finite() && modified_ms > 0.0 {
                    modified_ms as u64
                } else {
                    0
                };
                if let Some(sum) = gmrt::save::SaveSummary::from_bytes(bytes, fallback_ms) {
                    app.cloud_bank.bytes[idx] = Some(bytes.to_vec());
                    app.cloud_bank.summaries[idx] = Some(sum);
                }
            }
        });
    }

    #[wasm_bindgen]
    pub fn settings_cloud_open_upload_target() {
        with_app(|app| {
            let local_slot = app.selected_local_slot;
            let dir = gmrt::world::persistent_data_dir();
            let local_summary = gmrt::slots::read_local_slot(&dir, local_slot)
                .and_then(|b| gmrt::save::SaveSummary::from_bytes(&b, 0))
                .map(|s| s.short_stats())
                .unwrap_or_else(|| "Unknown save".into());
            let slots = app.cloud_bank.summaries.clone();
            let now = gmrt::save::wall_now_ms();
            app.settings.show_slot_picker(
                gmrt::settings::SlotPickerFlow::CloudUploadTarget {
                    local_slot,
                    local_summary,
                },
                slots,
                0,
                "",
                now,
            );
        });
    }

    #[wasm_bindgen]
    pub fn settings_cloud_open_download_source() -> bool {
        with_app(|app| {
            if app.cloud_bank.summaries.iter().all(Option::is_none) {
                app.settings.show_notice(
                    "Cloud Download",
                    "No cloud saves found in Google Drive yet. Upload first.",
                    false,
                );
                return false;
            }
            let slots = app.cloud_bank.summaries.clone();
            let now = gmrt::save::wall_now_ms();
            app.settings.show_slot_picker(
                gmrt::settings::SlotPickerFlow::CloudDownloadSource,
                slots,
                0,
                "",
                now,
            );
            true
        })
        .unwrap_or(false)
    }

    /// Panel click at surface coords -> action id the page executes:
    /// 0 handled/none, 1 cycle-resolution, 2 export-save, 3 import-save,
    /// 4 export-code, 5 import-code, 6 cloud-upload-fetch,
    /// 7 cloud-download-fetch, 8 close, 9 copy-code-again,
    /// 10 paste-from-clipboard, 11 confirm-paste-import, 12 back-to-main,
    /// 13 cloud-upload-commit.
    #[wasm_bindgen]
    pub fn settings_click(x: f64, y: f64) -> u8 {
        with_app(|app| app.handle_settings_click(x, y)).unwrap_or(0)
    }

    #[wasm_bindgen]
    pub fn settings_show_copy(code: &str, status: &str) {
        with_app(|app| app.settings.show_copy_code(code, status));
    }

    #[wasm_bindgen]
    pub fn settings_show_paste(input: &str, status: &str) {
        with_app(|app| app.settings.show_paste_code(input, status));
    }

    #[wasm_bindgen]
    pub fn settings_set_paste_input(input: &str) {
        with_app(|app| app.settings.set_paste_input(input));
    }

    #[wasm_bindgen]
    pub fn settings_paste_input() -> String {
        with_app(|app| app.settings.paste_input().to_string()).unwrap_or_default()
    }

    #[wasm_bindgen]
    pub fn settings_set_status(status: &str) {
        with_app(|app| app.settings.set_status(status));
    }

    #[wasm_bindgen]
    pub fn settings_show_notice(title: &str, body: &str, busy: bool) {
        with_app(|app| app.settings.show_notice(title, body, busy));
    }

    /// Return from a sub-view to `Main`, or close the panel from `Main`.
    /// Returns `true` if the panel remains open.
    #[wasm_bindgen]
    pub fn settings_back_or_close() -> bool {
        with_app(|app| {
            let still_open = app.settings.back_or_close();
            if !still_open {
                app.next_step_ms = 0.0;
            }
            still_open
        })
        .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn settings_paste_is_open() -> bool {
        with_app(|app| app.settings.is_paste_open()).unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn settings_copy_is_open() -> bool {
        with_app(|app| app.settings.is_copy_open()).unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn settings_paste_box_at(x: f64, y: f64) -> bool {
        with_app(|app| {
            let (sw, sh) = app.surface_size();
            app.settings.paste_box_contains(x, y, sw as f64, sh as f64)
        })
        .unwrap_or(false)
    }

    #[wasm_bindgen]
    pub fn settings_confirm_paste_import() {
        with_app(|app| {
            let text = app.settings.paste_input().to_string();
            let Some(bytes) = gmrt::save::import_code(&text) else {
                app.settings
                    .set_status("That code is not valid (corrupted or truncated?).");
                return;
            };
            if let Err(e) = app.begin_import_bytes(bytes, "SAVE CODE".into()) {
                app.settings.set_status(e);
            }
        });
    }

    /// Is the Settings panel open? The page mirrors this into its
    /// `settingsOpenJs` so clicks route to the panel (and keys are
    /// gated) exactly while wasm has it open — including when the
    /// in-game menu entry opened it.
    #[wasm_bindgen]
    pub fn settings_is_open() -> bool {
        with_app(|app| app.settings.is_open()).unwrap_or(false)
    }

    /// Is an input prompt (get_string/get_integer) open? The page
    /// polls this each frame and focuses its hidden text input exactly
    /// then — focusing a text input is what raises the soft keyboard
    /// on touch devices (there is no other way to type the Load name).
    #[wasm_bindgen]
    pub fn prompt_is_open() -> bool {
        with_app(|app| app.host.prompt_open()).unwrap_or(false)
    }

    /// Is surface point `(x, y)` inside the open prompt's edit field?
    /// The page re-raises its hidden input (soft keyboard) only for
    /// edit-field taps; taps elsewhere must not pop the keyboard.
    #[wasm_bindgen]
    pub fn prompt_edit_at(x: f64, y: f64) -> bool {
        with_app(|app| {
            let (sw, sh) = app.surface_size();
            app.host.prompt_edit_at(x, y, sw, sh)
        })
        .unwrap_or(false)
    }

    /// Full-value text from the page's prompt input (`input` event):
    /// replaces the edit field, so deletion/autocorrect/composition
    /// in the input are reflected exactly once.
    #[wasm_bindgen]
    pub fn set_prompt_text(text: &str) {
        with_app(|app| app.host.set_prompt_text(text));
    }

    /// Enter in the page's prompt input: submit like the native modal.
    #[wasm_bindgen]
    pub fn submit_prompt() {
        with_app(|app| {
            if app.host.open() {
                app.dismiss_dialog();
            }
        });
    }

    /// Kept for ABI compatibility: there is no floating affordance
    /// any more, so this is always false.
    #[wasm_bindgen]
    pub fn settings_button_visible() -> bool {
        false
    }

    /// The RGBA present buffer after `frame` (BGRA canvas swizzled).
    #[wasm_bindgen]
    pub fn present_rgba() -> Vec<u8> {
        with_app(|app| app.rgba.clone()).unwrap_or_default()
    }

    /// Current presentation resolution mode label ("1x"/"2x"/"Dynamic")
    /// and its persisted id. The page owns the mode (`localStorage`,
    /// key `monkeystory-resolution` — shell state, never a save) and
    /// CSS sizing; Rust only supplies the canonical names/factors via
    /// `gmrt::resolution`, so web and native cannot drift apart.
    #[wasm_bindgen]
    pub fn resolution_name(id: u8) -> String {
        gmrt::resolution::res_scale_name(id).to_string()
    }

    /// Exact integer multiplier for a mode id (0 = Dynamic/fit).
    #[wasm_bindgen]
    pub fn resolution_factor(id: u8) -> u32 {
        gmrt::resolution::res_scale_factor(id)
    }

    /// Normalise an id read from `localStorage` (0..=2 pass through,
    /// anything else is Dynamic). Same rule as the native sidecar.
    #[wasm_bindgen]
    pub fn resolution_normalise(id: u8) -> u8 {
        gmrt::resolution::normalise_res_scale(id)
    }

    #[wasm_bindgen]
    pub fn on_key(code: &str, down: bool) {
        let Some(vk) = keys::vk_from_code(code) else {
            return;
        };
        with_app(|app| {
            if down && vk == 27 && app.quit_pending {
                app.quit_pending = false;
                app.frozen_base = None;
                app.next_step_ms = 0.0;
                return;
            }
            if app.quit_pending || app.settings.is_open() {
                if !down {
                    app.keys.remove(&vk);
                }
                return;
            }
            if down {
                if app.keys.insert(vk) {
                    app.pressed.push(vk);
                }
            } else if app.keys.remove(&vk) {
                app.released.push(vk);
            }
            // Typed characters for prompts/name entry (keyboard_string).
            if down {
                if let Some(c) = typed_char(vk, app.keys.contains(&16)) {
                    app.chars.push(c as u32);
                    app.host.commit_text(&c.to_string());
                }
                // Backspace edits the open prompt (the hidden prompt
                // input path owns its own deletion; this covers keys
                // arriving while it is not focused).
                if vk == 8 && app.host.prompt_open() {
                    app.host.backspace();
                }
            }
            // Enter submits an open prompt/message, like the native modal.
            if down && vk == 13 && app.host.open() {
                app.dismiss_dialog();
            }
        });
    }

    fn typed_char(vk: u32, shift: bool) -> Option<char> {
        match vk {
            48..=57 => Some(if shift {
                ")!@#$%^&*(".as_bytes()[(vk - 48) as usize] as char
            } else {
                vk as u8 as char
            }),
            96..=105 => Some(((vk - 96 + 48) as u8) as char),
            65..=90 => {
                let c = vk as u8 as char;
                Some(if shift { c } else { c.to_ascii_lowercase() })
            }
            32 => Some(' '),
            _ => None,
        }
    }

    /// Mouse/click in canvas-surface pixels. `inside=false` (pointer left
    /// the canvas) retains the last inside position (bug 2); the page hides
    /// the platform cursor inside the canvas via CSS.
    #[wasm_bindgen]
    pub fn on_mouse(x: f64, y: f64, button: i32, down: bool, inside: bool) {
        with_app(|app| {
            if inside {
                let (sx, sy) = app.to_surface(x, y);
                app.mouse_pos = (sx, sy);
                app.last_inside = Some((sx, sy));
            } else if let Some(last) = app.last_inside {
                app.mouse_pos = last;
            }
            if button >= 0 {
                let b = button as u32;
                if down {
                    if app.quit_pending {
                        if !app.dialog_gate.accepts_press() {
                            return;
                        }
                        let (sw, sh) = app.surface_size();
                        let (_, qstyle) = quit_dialog_message_and_style();
                        let rect = gmgfx::message_paint::box_rect(sw, sh, &qstyle);
                        let rects = gmgfx::message_paint::button_rects(rect, 2);
                        let hit = |r: (u32, u32, u32, u32)| {
                            let (px, py) = app.mouse_pos;
                            px >= r.0 as f64
                                && px < (r.0 + r.2) as f64
                                && py >= r.1 as f64
                                && py < (r.1 + r.3) as f64
                        };
                        if hit(rects[0]) {
                            app.quit_pending = false;
                            app.frozen_base = None;
                            app.quit = true;
                        } else if hit(rects[1]) {
                            app.quit_pending = false;
                            app.frozen_base = None;
                            app.next_step_ms = 0.0;
                        }
                        return;
                    }
                    if app.dialog_press(app.mouse_pos.0, app.mouse_pos.1) {
                        return;
                    }
                    if app.mouse.insert(b) {
                        app.mouse_pressed.push(b);
                    }
                } else {
                    app.dialog_gate.release();
                    if app.mouse.remove(&b) {
                        app.mouse_released.push(b);
                    }
                }
            }
        });
    }

    #[wasm_bindgen]
    pub fn on_wheel(delta_y: f64) {
        with_app(|app| {
            if delta_y < 0.0 {
                app.wheel_up = true;
            } else if delta_y > 0.0 {
                app.wheel_down = true;
            }
        });
    }

    /// First user gesture: resume the AudioContext (autoplay policy).
    /// The live backend sits in `scene.world.audio` while a scene is
    /// active (`app.audio` only holds it transiently during handovers),
    /// so unlock both — unlocking only `app.audio` was a silent no-op.
    #[wasm_bindgen]
    pub fn unlock_audio() {
        with_app(|app| {
            if let Some(backend) = app.audio.as_mut() {
                backend.unlock();
            }
            if let Some(scene) = app.scene.as_mut() {
                scene.world.audio.unlock();
            }
        });
    }

    /// Audio backend snapshot for smoke probes (web/README).
    #[wasm_bindgen]
    pub fn audio_debug_state() -> String {
        with_app(|app| match app.scene.as_ref() {
            Some(scene) => scene.world.audio.debug_state(),
            None => match app.audio.as_ref() {
                Some(backend) => backend.debug_state(),
                None => "no backend".to_string(),
            },
        })
        .unwrap_or_else(|| "no app".to_string())
    }

    /// Drop all held/edge keys and mouse buttons (page blur / tab hide).
    #[wasm_bindgen]
    pub fn clear_input() {
        with_app(|app| app.clear_input());
    }

    /// Read-only player/input ground truth for browser E2E: held App keys,
    /// engine keys, the stale mask, Monkey sprite/anim/sblowr and the
    /// SCOREKEEP attack-reset alarm.
    #[wasm_bindgen]
    pub fn debug_player_state() -> String {
        with_app(|app| {
            let app_keys: Vec<u32> = app.keys.iter().copied().collect();
            let Some(scene) = app.scene.as_ref() else {
                return format!("app_keys={app_keys:?} no scene");
            };
            let w = &scene.world;
            let mut monkey = None;
            let mut scorekeep = None;
            for inst in w.live() {
                let name = w
                    .objects
                    .get(inst.object)
                    .map(|o| o.name.as_str())
                    .unwrap_or("");
                if name == "Monkey" && monkey.is_none() {
                    monkey = Some(inst);
                } else if name == "SCOREKEEP" && scorekeep.is_none() {
                    scorekeep = Some(inst);
                }
            }
            let (sprite, anim, sblowr) = match monkey {
                Some(m) => {
                    let num = |k: &str| match m.vars.get(k) {
                        Some(gmvm::value::Value::Real(n)) => format!("{n}"),
                        Some(v) => format!("{v:?}"),
                        None => "absent".to_string(),
                    };
                    (m.sprite_index, num("anim"), num("sblowr"))
                }
                None => (-1, "absent".to_string(), "absent".to_string()),
            };
            let alarm7 = scorekeep
                .and_then(|s| s.alarm(7))
                .map(|v| v.to_string())
                .unwrap_or_else(|| "none".to_string());
            let input_keys = w.input.keys.clone();
            let stale: Vec<u32> = w.stale_keys.iter().copied().collect();
            format!(
                "app_keys={app_keys:?} input_keys={input_keys:?} stale={stale:?} monkey_sprite={sprite} anim={anim} sblowr={sblowr} scorekeep_alarm7={alarm7}"
            )
        })
        .unwrap_or_else(|| "no app".to_string())
    }

    /// Monotonic in-memory save-write revision (`game_save` count). The page
    /// polls it to mirror saves to IndexedDB immediately after an in-game
    /// Quit/autosave instead of waiting for the 5 s timer.
    #[wasm_bindgen]
    pub fn save_revision() -> u32 {
        gmrt::save::mem_revision()
    }

    /// Snapshot the in-memory save files for the page to mirror into
    /// IndexedDB. Encoding: be32 name-len, name, u32 LE data-len, data —
    /// length-prefixed because save bytes contain NULs.
    #[wasm_bindgen]
    pub fn take_save_bytes() -> Vec<u8> {
        let mut out = Vec::new();
        for (name, bytes) in gmrt::save::mem_snapshot() {
            out.extend_from_slice(&(name.len() as u32).to_le_bytes());
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            out.extend_from_slice(&bytes);
        }
        out
    }

    /// Restore save files mirrored from IndexedDB (same encoding as
    /// `take_save_bytes`). Missing/garbled input is a no-op (Review Focus 5:
    /// a cleared save store boots to title, never crashes).
    #[wasm_bindgen]
    pub fn restore_save_bytes(blob: &[u8]) {
        let mut files = Vec::new();
        let mut at = 0usize;
        let take = |at: &mut usize, n: usize| -> Option<&[u8]> {
            let end = at.checked_add(n)?;
            let s = blob.get(*at..end)?;
            *at = end;
            Some(s)
        };
        while at < blob.len() {
            let Some(nl) = take(&mut at, 4) else { break };
            let name_len = u32::from_le_bytes(nl.try_into().unwrap()) as usize;
            let Some(name_bytes) = take(&mut at, name_len) else {
                break;
            };
            let name = String::from_utf8_lossy(name_bytes).into_owned();
            let Some(dl) = take(&mut at, 4) else { break };
            let data_len = u32::from_le_bytes(dl.try_into().unwrap()) as usize;
            let Some(data) = take(&mut at, data_len) else {
                break;
            };
            files.push((name, data.to_vec()));
        }
        gmrt::save::mem_restore(files);
    }

    /// Names of the save slots currently held (the game's own file names).
    #[wasm_bindgen]
    pub fn save_slots() -> Vec<String> {
        gmrt::save::mem_snapshot()
            .into_iter()
            .map(|(name, _)| name)
            .collect()
    }

    /// Pack one (slot, bytes) pair in `restore_save_bytes` encoding, so
    /// the page can import a file/code/cloud save without reimplementing
    /// the framing.
    #[wasm_bindgen]
    pub fn pack_for_restore(slot: &str, bytes: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(slot.len() + bytes.len() + 8);
        out.extend_from_slice(&(slot.len() as u32).to_le_bytes());
        out.extend_from_slice(slot.as_bytes());
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(bytes);
        out
    }

    /// Transfer-code text for raw save bytes (empty when not a save).
    #[wasm_bindgen]
    pub fn bytes_to_code(bytes: &[u8]) -> String {
        if !gmrt::save::looks_like_save(bytes) {
            return String::new();
        }
        gmrt::save::export_code(bytes).unwrap_or_default()
    }

    /// Save bytes decoded from a transfer code (empty when invalid).
    #[wasm_bindgen]
    pub fn code_to_bytes(text: &str) -> Vec<u8> {
        gmrt::save::import_code(text).unwrap_or_default()
    }

    /// Whether these bytes are a save `game_load` would accept.
    #[wasm_bindgen]
    pub fn bytes_are_save(bytes: &[u8]) -> bool {
        gmrt::save::looks_like_save(bytes)
    }
}

#[cfg(target_arch = "wasm32")]
pub use shell::{
    bytes_are_save, bytes_to_code, cloud_slot_filename, code_to_bytes, frame, init, on_key,
    on_mouse, on_wheel, pack_for_restore, present_rgba, read_slot_bytes, resolution_factor,
    resolution_name, resolution_normalise, restore_save_bytes, save_slot_filename, save_slots,
    set_wall_clock_ms, settings_begin_import_bytes, settings_cloud_open_download_source,
    settings_cloud_open_upload_target, settings_cloud_reset_bank, settings_cloud_set_slot,
    settings_last_copy_code, settings_selected_cloud_slot, settings_selected_cloud_write_id,
    settings_selected_slot, take_save_bytes, unlock_audio,
};

#[cfg(test)]
mod pack_tests {
    use super::*;

    fn pack(entries: &[(&str, &[u8])]) -> Vec<u8> {
        mkboot::pack::write_pack(
            entries
                .iter()
                .map(|(n, d)| (n.to_string(), d.to_vec()))
                .collect(),
        )
    }

    /// Kills: the pack reader drifting from the pack writer (the page's
    /// `build.sh` format): magic, count, then (name_len, name, len, data).
    #[test]
    fn a_pack_round_trips() {
        let bytes = pack(&[("a.txt", b"hello"), ("dir/b.bin", &[0, 1, 2, 255])]);
        let map = parse_pack(&bytes).expect("valid pack");
        assert_eq!(map["a.txt"].as_ref(), b"hello");
        assert_eq!(map["dir/b.bin"].as_ref(), &[0, 1, 2, 255]);
    }

    /// Kills: truncated or foreign input being half-accepted. Bad magic and
    /// short reads are errors, never partial maps.
    #[test]
    fn bad_packs_are_rejected_whole() {
        assert!(parse_pack(b"").is_err(), "empty input");
        assert!(parse_pack(b"NOPE12345678").is_err(), "bad magic");
        let good = pack(&[("a", b"12345")]);
        assert!(
            parse_pack(&good[..good.len() - 2]).is_err(),
            "truncated data"
        );
        assert!(parse_pack(&good[..6]).is_err(), "truncated header");
        assert_eq!(
            parse_pack(&pack(&[])).unwrap().len(),
            0,
            "empty pack is valid"
        );
    }
}

#[cfg(test)]
mod frozen_frame_tests {
    use super::*;

    /// Kills: suspended-dialog presents repainting the overlay (and
    /// the live cursor blit) onto the previous tick's canvas, so
    /// every mouse move left a permanent cursor trail. Restore must
    /// bring the canvas back to the captured stepped frame every
    /// tick, and a size change must recapture, never mis-restore.
    #[test]
    fn frozen_restore_erases_repeated_blits() {
        let mut base: Option<Vec<u8>> = None;
        let mut px = vec![0u8, 10, 20, 255, 30, 40, 50, 255];
        frozen_prepare(&mut base, &mut px);
        // Simulate two suspended ticks painting over the frame.
        for tick in 0..2 {
            px[0] = 200 + tick;
            px[4] = 100 + tick;
            frozen_prepare(&mut base, &mut px);
            assert_eq!(
                px,
                [0, 10, 20, 255, 30, 40, 50, 255],
                "tick {tick} left a trail"
            );
        }
        // Size change (room change): recapture the new frame whole.
        let mut px2 = vec![9u8; 4];
        frozen_prepare(&mut base, &mut px2);
        px2[0] = 77;
        frozen_prepare(&mut base, &mut px2);
        assert_eq!(px2, [9u8; 4]);
    }
}
