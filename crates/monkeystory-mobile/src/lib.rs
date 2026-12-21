//! The mobile shell: the same game core (gmrt's frame loop, gmgfx's
//! CPU canvas) driven by a winit event loop and presented through
//! softbuffer. winit 0.30 covers Android (NativeActivity) and iOS
//! natively; this crate builds as a static/cdylib for both targets.
//!
//! The room-flow logic mirrors the desktop shell's (Scene::enter, the
//! room-change handover, the per-room speed pacing) because the
//! desktop main.rs is a binary; the core crates are shared verbatim.

pub mod audio_decode;
pub mod audio_mixer;

#[cfg(target_os = "android")]
mod aaudio;

use std::num::NonZeroU32;
use std::sync::Arc;

use gmrt::frame::{frame_with_background, FrameBackground, Input};
use gmrt::message::{Answer, Message, MessageHost, Style};
use gmsnd::backend::NullBackend;
use parking_lot::Mutex;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::window::{Window, WindowId};

/// A room the shell is currently playing, with everything the frame
/// loop and the room-change handover need.
struct Scene {
    slot: usize,
    name: String,
    world: gmrt::world::World,
    renderer: gmgfx::renderer::FrameRenderer,
    room_width: u32,
    room_height: u32,
    surface: (u32, u32),
    colour: u32,
    /// The room record itself, shared with the game (E3): its layers, views and
    /// tiles are borrowed from here instead of copied into the scene.
    room: Arc<gmdata::room::Room>,
}

fn room_ref(game: &mkboot::Game, slot: usize) -> &Arc<gmdata::room::Room> {
    game.rooms
        .get(slot)
        .and_then(|r| r.as_ref())
        .or_else(|| game.rooms.iter().flatten().next())
        .expect("the game has no rooms")
}

/// The game's resource maps, loaded once at boot and shared by every
/// room change.
struct Assets {
    textures: std::sync::Arc<gmgfx::texture::SpriteTable>,
    backgrounds: std::sync::Arc<gmgfx::texture::BackgroundTable>,
    fonts: std::collections::BTreeMap<i32, std::sync::Arc<gmdata::font::Font>>,
}

/// The game's message boxes, shown over the frame the player is looking at.
///
/// The runner blocks inside `ask` until the player clicks. A winit event loop
/// delivers events on the same thread that runs `tick`, so blocking there
/// would deadlock: no click could ever arrive. The host therefore answers
/// synchronously (as the headless host does) but publishes the message to an
/// overlay, which is drawn every frame and dismissed by a tap or Enter, and
/// feeds IME text back into prompts. That makes every `show_message` and
/// `get_string` visible and lets the player read and dismiss it; a fully
/// modal replay of the interrupted GML frame would need a resumable VM.
#[derive(Debug, Clone)]
struct MobileHost {
    shared: Arc<Mutex<HostState>>,
    /// Characters committed by the IME since the last prompt.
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

impl MobileHost {
    fn new() -> Self {
        MobileHost {
            shared: Arc::new(Mutex::new(HostState::default())),
            typed: Arc::new(Mutex::new(String::new())),
        }
    }

    fn open(&self) -> bool {
        self.shared.lock().current.is_some()
    }

    /// A tap or Enter closes the displayed box.
    fn dismiss(&self) {
        self.typed.lock().clear();
        let mut state = self.shared.lock();
        state.current = None;
        state.typed.clear();
    }
    /// The answer the suspended dialog gets on dismissal: typed text
    /// for prompts (falling back to the game's default), `button`.
    fn pending_answer(&self) -> Option<Answer> {
        self.answer_for_button(1)
    }
    fn answer_for_button(&self, button: i32) -> Option<Answer> {
        let state = self.shared.lock();
        let message = state.current.as_ref()?;
        let text = if message.input.is_some() {
            if state.typed.is_empty() {
                message.default.clone()
            } else {
                state.typed.clone()
            }
        } else {
            message.default.clone()
        };
        Some(Answer { button, text })
    }
    /// Answer if a click at surface `(x, y)` dismisses the open dialog
    /// (prompt: buttons only; plain message: anywhere). `None` = focus.
    fn click_answer(&self, x: f64, y: f64, surface_w: u32, surface_h: u32) -> Option<Answer> {
        let state = self.shared.lock();
        let message = state.current.as_ref()?;
        let button =
            gmgfx::message_paint::click_button(message, &state.style, surface_w, surface_h, x, y)?;
        let text = if message.input.is_some() {
            if state.typed.is_empty() {
                message.default.clone()
            } else {
                state.typed.clone()
            }
        } else {
            message.default.clone()
        };
        Some(Answer { button, text })
    }

    fn commit_text(&self, text: &str) {
        let mut typed = self.typed.lock();
        typed.push_str(text);
        // Reflect the characters in the edit field while the prompt is shown.
        let mut state = self.shared.lock();
        if state
            .current
            .as_ref()
            .map(|m| m.input.is_some())
            .unwrap_or(false)
        {
            state.typed.push_str(text);
        }
    }

    /// Backspace in the edit field: pop one character from both buffers.
    fn backspace(&self) {
        self.typed.lock().pop();
        self.shared.lock().typed.pop();
    }

    /// Replace the edit field outright (the web hidden input owns its
    /// value — deletion, autocorrect and composition included — and
    /// reports the full string; appending would double-type).
    fn set_prompt_text(&self, text: &str) {
        *self.typed.lock() = text.to_string();
        self.shared.lock().typed = text.to_string();
    }

    /// Paint the box over the last frame, just before it is presented:
    /// the shared Load-style painter (background + styled fonts),
    /// so the prompt looks like the game's own, not an invented box.
    fn overlay(
        &self,
        canvas: &mut gmgfx::canvas::Canvas,
        fonts: &std::collections::BTreeMap<i32, std::sync::Arc<gmdata::font::Font>>,
        backgrounds: &gmgfx::texture::BackgroundTable,
    ) {
        let state = self.shared.lock();
        let Some(message) = state.current.as_ref() else {
            return;
        };
        let typed = if message.input.is_some() {
            if state.typed.is_empty() {
                Some(message.default.as_str())
            } else {
                Some(state.typed.as_str())
            }
        } else {
            None
        };
        gmgfx::message_paint::paint_box(
            canvas,
            message,
            &state.style,
            fonts,
            Some(backgrounds),
            typed,
        );
    }
}

impl MessageHost for MobileHost {
    fn ask(&mut self, message: &Message) -> Answer {
        // Deferring host: `ask_dialog` calls this only to publish; the
        // real answer arrives via `pending_answer` on dismissal.
        let seeded = if message.input.is_some() {
            std::mem::take(&mut *self.typed.lock())
        } else {
            String::new()
        };
        let mut state = self.shared.lock();
        state.seen.push(message.text.clone());
        state.current = Some(message.clone());
        state.typed = seeded;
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

impl Scene {
    fn enter(
        game: &mkboot::Game,
        assets: &Assets,
        slot: usize,
        carried: Vec<gmrt::instance::Instance>,
        first_boot: bool,
        globals: Option<(
            f64,
            f64,
            f64,
            std::collections::HashMap<String, gmvm::value::Value>,
            u32,
        )>,
        draw: Option<gmrt::draw::State>,
        canvas: Option<gmgfx::canvas::Canvas>,
        audio: &mut Option<Box<dyn gmrt::audio::Backend>>,
        host: &MobileHost,
    ) -> Result<Scene, Box<dyn std::error::Error>> {
        Self::enter_with(
            game, assets, slot, carried, first_boot, globals, draw, canvas, audio, host, None,
        )
    }

    /// A `game_load` handover. The runner's reload state (`-300` ->
    /// `FUN_0053e51c` -> `FUN_004e58c5`) rebuilds the saved room straight from
    /// the dump: no room creation code, no Create/Room Start, no carried
    /// instances. Entering the room normally first would run all of them.
    fn enter_loaded(
        game: &mkboot::Game,
        assets: &Assets,
        slot: usize,
        save: gmrt::save::Save,
        rng: u32,
        draw: Option<gmrt::draw::State>,
        canvas: Option<gmgfx::canvas::Canvas>,
        audio: &mut Option<Box<dyn gmrt::audio::Backend>>,
        host: &MobileHost,
    ) -> Result<Scene, Box<dyn std::error::Error>> {
        Self::enter_with(
            game,
            assets,
            slot,
            Vec::new(),
            false,
            None,
            draw,
            canvas,
            audio,
            host,
            Some((save, rng)),
        )
    }

    fn enter_with(
        game: &mkboot::Game,
        assets: &Assets,
        slot: usize,
        carried: Vec<gmrt::instance::Instance>,
        first_boot: bool,
        globals: Option<(
            f64,
            f64,
            f64,
            std::collections::HashMap<String, gmvm::value::Value>,
            u32,
        )>,
        draw: Option<gmrt::draw::State>,
        canvas: Option<gmgfx::canvas::Canvas>,
        audio: &mut Option<Box<dyn gmrt::audio::Backend>>,
        host: &MobileHost,
        load: Option<(gmrt::save::Save, u32)>,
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
        // The runner's draw state is process-global; a new room's World starts
        // at the defaults unless the outgoing values are carried in.
        if let Some(draw) = draw {
            world.draw.state = draw;
        }
        if let Some(backend) = audio.take() {
            world.audio = backend;
        }
        // The player-facing host must be in the world before Create/Room Start:
        // the title's Inputname creation code calls `get_string`.
        world.messages = Box::new(host.clone());
        // Settings lives inside the game menu (0.3.1): inject its
        // entry before Create/Room Start run.
        world.enable_settings_menu();
        world.active_save_slot =
            Some(gmrt::slots::active_slot(&gmrt::world::persistent_data_dir()));
        if let Some((save, rng)) = load {
            // DAT_00589008 is process-global: the save has no RNG field and the
            // runner's reload path never writes the seed, so a load keeps the
            // live sequence rather than restarting at zero.
            world.rng = rng;
            let save_room = save.room;
            world.pending_load = Some(save);
            if !world.apply_pending_load() {
                return Err(
                    format!("the save names room {save_room}, but {slot} was entered").into(),
                );
            }
            // The runner's reload rebuilds the saved room from its dump and
            // runs none of the room's creation code, but the mobile shell
            // carries a single music channel across the title -> Load
            // handover (`audio_for_handover`), so the carried title track
            // would keep playing into the field. Playable-room creation code
            // is only BGM sync (sound_loop/sound_stop/sound_isplaying); re-run
            // just that after the restore to switch the track. Audio calls
            // only: no sim/draw state changes, and the gmrt silent-load parity
            // path (`apply_pending_load`) is untouched. Mirrors monkeystory-web.
            if !room.creation_code.is_empty() {
                world.run_code(&room.creation_code)?;
            }
        } else {
            // The room's Create/Room Start events read the game-wide counters and
            // explicit globals, so seed them before either runs — the desktop shell
            // does the same, and doing it afterwards let a room start against zeroed
            // lives/health.
            if let Some((lives, score, health, globals, rng)) = globals {
                world.lives = lives;
                world.score = score;
                world.health = health;
                world.globals = globals;
                // DAT_00589008 is process-global: a fresh zeroed seed made the
                // first dice roll in every room a guaranteed success.
                world.rng = rng;
            }
            mkboot::start_with(&mut world, room, first_boot)?;
        }
        let views = gmrt::view::Views::from_room(room);
        let surface = views.surface(room.width, room.height);
        // E2: a room change hands the outgoing surface over, so entering a
        // room resizes the canvas instead of zeroing another 1.17 MB.
        let mut renderer = match canvas {
            Some(canvas) => {
                let mut reused = gmgfx::renderer::FrameRenderer::blank();
                reused.canvas = canvas;
                reused.capture_into(&world, surface.0, surface.1);
                reused
            }
            None => gmgfx::renderer::FrameRenderer::capture(&world, surface.0, surface.1),
        };
        renderer.textures = std::sync::Arc::clone(&assets.textures);
        renderer.fonts = assets.fonts.clone();
        if views.draw_rect().is_some() {
            renderer.view = Some(gmgfx::renderer::ViewRect::of(&views.list[0]));
        }
        renderer.room(room.colour, &assets.backgrounds);
        // Bug 5 (mobile audit): compose the destination's first picture now,
        // like the desktop shell, instead of presenting the bare clear colour
        // until the next tick's step runs the draw pass.
        {
            let background = gmrt::frame::FrameBackground {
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
            name: room.name.clone(),
            world,
            renderer,
            room_width: room.width,
            room_height: room.height,
            surface,
            colour: room.colour,
            room: Arc::clone(room),
        })
    }

    /// Run one frame; return the raw room-change target, if any.
    fn step(&mut self, input: &Input) -> Option<i32> {
        // The frame loop redraws the background layers every frame; drawing
        // them only at boot made every later frame show just the clear colour.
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

    /// Hand the world over to the target room, keeping the persistent
    /// instances and the runner's globals.
    fn handover(
        &mut self,
        game: &mkboot::Game,
        assets: &Assets,
        slot: usize,
        first_boot: bool,
        audio: &mut Option<Box<dyn gmrt::audio::Backend>>,
        host: &MobileHost,
    ) -> bool {
        // One room-state word in the runner: a warp requested after a load
        // replaces it, so the dump applies only to its own room.
        let pending = self.world.pending_load.take();
        let loaded = pending.filter(|save| save.room == slot as i32);
        // The entry reset clears the runner's key table; the keys the old
        // room still reports as down are stale until released and pressed.
        let outgoing_input = self.world.input.clone();
        let draw = self.world.draw.state.clone();
        // The surface the room being left drew into is reused by the room being
        // entered (E2); the desktop shell hands its canvas over the same way.
        let mut canvas = Some(std::mem::replace(
            &mut self.renderer.canvas,
            gmgfx::canvas::Canvas::new(0, 0),
        ));
        let next = if let Some(save) = loaded {
            *audio = Some(self.world.audio_for_handover());
            Scene::enter_loaded(
                game,
                assets,
                slot,
                save,
                self.world.rng,
                Some(draw),
                canvas.take(),
                audio,
                host,
            )
        } else {
            // `FUN_0053e270(1)` on a restart fires Room End and Game End; a
            // plain room change (`first_boot == false`) fires Room End only.
            // The restart then drops every persistent copy
            // (`FUN_0053e404` boots the title fresh); carrying them would
            // draw the cage HUD (Monkey, SCOREKEEP, draw.bars, ...) on
            // the title screen and break re-entry.
            let _ = mkboot::end_room(&mut self.world, first_boot);
            let carried = if first_boot {
                let _ = self.world.take_persistent();
                Vec::new()
            } else {
                self.world.take_persistent()
            };
            let (lives, score, health) = (self.world.lives, self.world.score, self.world.health);
            let (globals, rng) = (self.world.globals.clone(), self.world.rng);
            *audio = Some(self.world.audio_for_handover());
            Scene::enter(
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
            )
        };
        match next {
            Ok(next) => {
                *self = next;
                self.world.stale_held_input(&outgoing_input);
                true
            }
            Err(e) => {
                eprintln!("handover to room {slot} failed: {e}");
                // The failed entry consumed the surface; give the room we stay
                // in one of its own size rather than a zero-sized canvas.
                self.renderer.canvas = gmgfx::canvas::Canvas::new(self.surface.0, self.surface.1);
                false
            }
        }
    }
}

/// The Windows virtual-key numbers the game's own events use, mapped
/// from winit's physical-key positions.
fn vk_code(key: PhysicalKey) -> Option<u32> {
    let PhysicalKey::Code(code) = key else {
        return None;
    };
    use winit::keyboard::KeyCode as K;
    Some(match code {
        K::KeyA => 65,
        K::KeyB => 66,
        K::KeyC => 67,
        K::KeyD => 68,
        K::KeyE => 69,
        K::KeyF => 70,
        K::KeyG => 71,
        K::KeyH => 72,
        K::KeyI => 73,
        K::KeyJ => 74,
        K::KeyK => 75,
        K::KeyL => 76,
        K::KeyM => 77,
        K::KeyN => 78,
        K::KeyO => 79,
        K::KeyP => 80,
        K::KeyQ => 81,
        K::KeyR => 82,
        K::KeyS => 83,
        K::KeyT => 84,
        K::KeyU => 85,
        K::KeyV => 86,
        K::KeyW => 87,
        K::KeyX => 88,
        K::KeyY => 89,
        K::KeyZ => 90,
        K::Digit0 => 48,
        K::Digit1 => 49,
        K::Digit2 => 50,
        K::Digit3 => 51,
        K::Digit4 => 52,
        K::Digit5 => 53,
        K::Digit6 => 54,
        K::Digit7 => 55,
        K::Digit8 => 56,
        K::Digit9 => 57,
        K::Space => 32,
        K::Enter => 13,
        K::Backspace => 8,
        K::ShiftLeft | K::ShiftRight => 16,
        K::ControlLeft | K::ControlRight => 17,
        K::AltLeft | K::AltRight => 18,
        K::Escape => 27,
        K::ArrowLeft => 37,
        K::ArrowUp => 38,
        K::ArrowRight => 39,
        K::ArrowDown => 40,
        K::F1 => 112,
        K::F2 => 113,
        K::F3 => 114,
        K::F4 => 115,
        K::F5 => 116,
        K::F6 => 117,
        K::F7 => 118,
        K::F8 => 119,
        K::F9 => 120,
        K::F10 => 121,
        K::F11 => 122,
        K::F12 => 123,
        // The game binds these too; dropping them made mobile silently ignore
        // menu/scroll keys the desktop front end sends.
        K::PageUp => 33,
        K::PageDown => 34,
        K::End => 35,
        K::Home => 36,
        K::Insert => 45,
        K::Delete => 46,
        K::Numpad0 => 96,
        K::Numpad1 => 97,
        K::Numpad2 => 98,
        K::Numpad3 => 99,
        K::Numpad4 => 100,
        K::Numpad5 => 101,
        K::Numpad6 => 102,
        K::Numpad7 => 103,
        K::Numpad8 => 104,
        K::Numpad9 => 105,
        K::NumpadAdd => 107,
        K::NumpadDecimal => 110,
        _ => return None,
    })
}

/// A synthetic dialog the mobile shell put up for a save transfer.
/// Its dismissal completes the transfer (see `App::dismiss_with`)
/// instead of resuming a game dialog.
#[derive(Debug, Clone)]
enum TransferCompletion {
    /// Plain status message; text is the status line shown.
    Status(String),
    /// Text prompt asking for a pasted transfer code.
    PasteCode,
}

/// The outcome of a completed transfer, acted on by the tick loop.
#[derive(Debug, Clone)]
enum TransferResult {
    /// Raw save bytes picked through SAF, ready to validate + write.
    FileImport(Vec<u8>),
    /// Pasted transfer-code text, ready to decode + write.
    CodeImport(String),
}

/// One parsed SAF mailbox result (see `android/TransferBridge.java`
/// for the wire format this mirrors).
#[derive(Debug, Clone, PartialEq)]
struct MailboxResult {
    kind: String,
    file_name: String,
    byte_len: usize,
    payload: Option<String>,
}

/// Parse the mailbox `result.txt` header line:
/// `ok <kind> <filename> <bytes>` — anything else (cancel, error,
/// garbage) is `None`. The payload is the bridge's side file read by
/// the caller, never part of the header.
fn parse_mailbox_result(header: &str, payload: Option<&str>) -> Option<MailboxResult> {
    let mut fields = header.split_whitespace();
    if fields.next()? != "ok" {
        return None;
    }
    let kind = fields.next()?.to_string();
    let file_name = fields.next()?.to_string();
    let byte_len: usize = fields.next()?.parse().ok()?;
    Some(MailboxResult {
        kind,
        file_name,
        byte_len,
        payload: payload.map(str::to_string),
    })
}

/// Harvest one finished SAF transfer from the mailbox, if the
/// bridge activity has written one. Consumes (deletes) the result
/// files so a stale result is never replayed. Free function over
/// disjoint fields so `tick` can call it while `scene` is borrowed.
/// A `pending …` header (pre-written by Rust before launch) means
/// the bridge has not reported yet and is left in place.
fn poll_mailbox(mailbox: &Option<std::path::PathBuf>, result: &mut Option<TransferResult>) {
    let Some(mailbox) = mailbox.clone() else {
        eprintln!("transfer: mailbox not configured");
        return;
    };
    let header_path = mailbox.join("result.txt");
    let Ok(header) = std::fs::read_to_string(&header_path) else {
        return;
    };
    let first = header.lines().next().unwrap_or("").to_string();
    if first.starts_with("pending") {
        return;
    }
    eprintln!(
        "transfer: mailbox result {first:?} in {}",
        mailbox.display()
    );
    let payload_path = mailbox.join("payload.bin");
    let payload = std::fs::read(&payload_path).ok();
    let _ = std::fs::remove_file(&header_path);
    let _ = std::fs::remove_file(&payload_path);
    let Some(parsed) = parse_mailbox_result(&first, None) else {
        eprintln!("transfer: ignoring malformed mailbox result {first:?}");
        return;
    };
    if parsed.kind == "import" {
        match payload {
            Some(bytes) => {
                eprintln!(
                    "transfer: import payload {} bytes from {}",
                    bytes.len(),
                    parsed.file_name
                );
                *result = Some(TransferResult::FileImport(bytes));
            }
            None => {
                eprintln!("transfer: import result had no payload.bin");
                *result = Some(TransferResult::FileImport(Vec::new()));
            }
        }
    }
    // `export` results need no follow-up here: the bridge already
    // wrote the bytes to the user's chosen URI; the "Exporting…"
    // status dialog the action showed is the confirmation.
}

/// Show a synthetic status dialog and mark it as the pending transfer
/// completion, so its dismissal routes through `dismiss_with`'s
/// synthetic branch instead of resuming a game dialog.
fn show_status(host: &mut MobileHost, pending: &mut Option<TransferCompletion>, text: &str) {
    host.ask(&Message::message(text.to_string()));
    *pending = Some(TransferCompletion::Status(text.to_string()));
}

/// Run one Settings save/cloud action on the mobile shell.
///
/// File export/import go through the Android Storage Access Framework
/// bridge (the user picks the destination/source; no storage
/// permission is needed or requested — scoped storage grants access
/// to exactly the chosen URI). Codes go through the clipboard.
/// Run a slot-targeted mobile file/code export action.
fn export_slot_action(
    host: &mut MobileHost,
    pending: &mut Option<TransferCompletion>,
    _mailbox: &Option<std::path::PathBuf>,
    #[cfg(target_os = "android")] android_app: &Option<
        winit::platform::android::activity::AndroidApp,
    >,
    slot: u8,
    as_code: bool,
) {
    let dir = gmrt::world::persistent_data_dir();
    let Some(bytes) = gmrt::slots::read_local_slot(&dir, slot) else {
        show_status(
            host,
            pending,
            &format!("Slot {} is empty - save in game first.", slot + 1),
        );
        return;
    };
    let _name = format!("monkeystory_slot{}.msav", slot + 1);
    if !as_code {
        #[cfg(target_os = "android")]
        {
            if android_export(android_app, _mailbox, &_name, &bytes) {
                show_status(host, pending, &format!("Exporting {_name}..."));
            } else {
                show_status(host, pending, "Export unavailable on this device.");
            }
        }
        #[cfg(not(target_os = "android"))]
        {
            let _ = bytes;
            show_status(
                host,
                pending,
                "File export is Android-only here; use a transfer code.",
            );
        }
    } else {
        match gmrt::save::export_code(&bytes) {
            Some(code) => {
                #[cfg(target_os = "android")]
                let copied = android_clipboard_set(android_app, &code);
                #[cfg(not(target_os = "android"))]
                let copied = false;
                #[cfg(not(target_os = "android"))]
                let _ = &code;
                if copied {
                    show_status(
                        host,
                        pending,
                        &format!("Transfer code for Slot {} copied to clipboard.", slot + 1),
                    );
                } else {
                    show_status(
                        host,
                        pending,
                        "Clipboard unavailable; use Export save instead.",
                    );
                }
            }
            None => show_status(host, pending, "That save cannot be coded."),
        }
    }
}

/// Decode a completed mobile SAF/paste import into raw save bytes + source label.
fn decode_transfer_result(result: TransferResult) -> Result<(Vec<u8>, &'static str), String> {
    let (bytes, source) = match result {
        TransferResult::FileImport(bytes) => (bytes, "SAVE FILE"),
        TransferResult::CodeImport(text) => match gmrt::save::import_code(&text) {
            Some(bytes) => (bytes, "SAVE CODE"),
            None => return Err("That code is not valid (corrupted or truncated?).".into()),
        },
    };
    if !gmrt::save::looks_like_save(&bytes) {
        return Err("That file is not a MonkeyStory save.".into());
    }
    Ok((bytes, source))
}

fn mobile_open_local_picker(
    settings: &mut gmrt::settings::Settings,
    active_slot: u8,
    flow: gmrt::settings::SlotPickerFlow,
    status: impl Into<String>,
) {
    let dir = gmrt::world::persistent_data_dir();
    let summaries = gmrt::slots::read_local_summaries(&dir);
    settings.show_slot_picker(
        flow,
        summaries,
        active_slot,
        status,
        gmrt::save::wall_now_ms(),
    );
}

fn mobile_is_on_title(game: &mkboot::Game, scene: &Scene) -> bool {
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

/// Cloud has no mobile sign-in flow yet and says so in a dialog
/// instead of silently doing nothing.
fn save_action(
    host: &mut MobileHost,
    pending: &mut Option<TransferCompletion>,
    _mailbox: &Option<std::path::PathBuf>,
    #[cfg(target_os = "android")] android_app: &Option<
        winit::platform::android::activity::AndroidApp,
    >,
    action: gmrt::settings::SettingsAction,
) {
    use gmrt::settings::SettingsAction;
    match action {
        SettingsAction::ExportSave => {
            let dir = gmrt::world::persistent_data_dir();
            let Some(slot) = gmrt::save::newest_save_slot(&dir) else {
                show_status(host, pending, "No save yet — save in game first.");
                return;
            };
            match gmrt::save::read_bytes_at(&dir.join(&slot)) {
                Ok(Some(bytes)) => {
                    #[cfg(target_os = "android")]
                    {
                        if android_export(android_app, _mailbox, &slot, &bytes) {
                            show_status(host, pending, &format!("Exporting {slot}…"));
                        } else {
                            show_status(host, pending, "Export unavailable on this device.");
                        }
                    }
                    #[cfg(not(target_os = "android"))]
                    {
                        let _ = bytes;
                        show_status(
                            host,
                            pending,
                            "File export is Android-only here; use a transfer code.",
                        );
                    }
                }
                _ => show_status(host, pending, "Could not read the current save."),
            }
        }
        SettingsAction::ImportSave => {
            #[cfg(target_os = "android")]
            {
                if android_import(android_app, _mailbox) {
                    show_status(host, pending, "Choose a save file…");
                } else {
                    show_status(host, pending, "Import unavailable on this device.");
                }
            }
            #[cfg(not(target_os = "android"))]
            {
                show_status(
                    host,
                    pending,
                    "File import is Android-only here; paste a transfer code.",
                );
            }
        }
        SettingsAction::ExportCode => {
            let dir = gmrt::world::persistent_data_dir();
            let Some(slot) = gmrt::save::newest_save_slot(&dir) else {
                show_status(host, pending, "No save yet — save in game first.");
                return;
            };
            match gmrt::save::read_bytes_at(&dir.join(&slot)) {
                Ok(Some(bytes)) => match gmrt::save::export_code(&bytes) {
                    Some(code) => {
                        #[cfg(target_os = "android")]
                        let copied = android_clipboard_set(android_app, &code);
                        #[cfg(not(target_os = "android"))]
                        let copied = false;
                        #[cfg(not(target_os = "android"))]
                        let _ = &code;
                        if copied {
                            show_status(
                                host,
                                pending,
                                &format!("Transfer code for {slot} copied to the clipboard."),
                            );
                        } else {
                            show_status(
                                host,
                                pending,
                                "Clipboard unavailable; use Export save instead.",
                            );
                        }
                    }
                    None => show_status(host, pending, "That save cannot be coded."),
                },
                _ => show_status(host, pending, "Could not read the current save."),
            }
        }
        SettingsAction::ImportCode => {
            host.ask(&Message::input(
                "Paste transfer code:",
                "",
                gmrt::message::Input::Text,
            ));
            *pending = Some(TransferCompletion::PasteCode);
        }
        SettingsAction::CloudUpload | SettingsAction::CloudDownload => {
            show_status(
                host,
                pending,
                "Cloud saves are not wired on mobile yet — export the save file or a transfer code instead.",
            );
        }
        _ => {}
    }
}

/// Act on a completed import: decode codes, validate raw bytes, write
/// the newest slot (or `imported.msav`), and return the status line.
fn apply_transfer_result(result: TransferResult) -> String {
    let bytes = match result {
        TransferResult::FileImport(bytes) => bytes,
        TransferResult::CodeImport(text) => match gmrt::save::import_code(&text) {
            Some(bytes) => bytes,
            None => return "That code is not valid (corrupted or truncated?).".into(),
        },
    };
    if !gmrt::save::looks_like_save(&bytes) {
        return "That file is not a MonkeyStory save.".into();
    }
    let dir = gmrt::world::persistent_data_dir();
    let slot = gmrt::save::newest_save_slot(&dir).unwrap_or_else(|| "imported.msav".into());
    match gmrt::save::write_bytes_at(&dir.join(&slot), &bytes) {
        Ok(()) => format!("Imported into slot {slot}."),
        Err(e) => format!("Import failed: {e}"),
    }
}

// ---------------------------------------------------------------------
// Android SAF + clipboard bridge.
//
// NativeActivity cannot receive `startActivityForResult` results, so
// file pickers run in a tiny Java activity (`android/TransferBridge.java`)
// that copies the picked file's bytes (import) or writes the export
// bytes (export) through the granted URI, then leaves a mailbox in
// the app's private cache dir for `poll_mailbox` to consume. No
// storage permission is involved: SAF grants access to exactly the
// file the user picked.
// ---------------------------------------------------------------------
// Off-Android the call sites in `save_action` are cfg'd out with the
// real bridge, so no stubs are needed here.

#[cfg(target_os = "android")]
fn android_export(
    app: &Option<winit::platform::android::activity::AndroidApp>,
    mailbox: &Option<std::path::PathBuf>,
    slot: &str,
    bytes: &[u8],
) -> bool {
    let (Some(app), Some(mailbox)) = (app, mailbox) else {
        return false;
    };
    let _ = std::fs::create_dir_all(mailbox);
    let payload = mailbox.join("payload.bin");
    if std::fs::write(&payload, bytes).is_err() {
        return false;
    }
    let result = mailbox.join("result.txt");
    let _ = std::fs::write(&result, format!("pending export {slot}\n"));
    android_jni_launch(app, "export", mailbox, slot)
}

#[cfg(target_os = "android")]
fn android_import(
    app: &Option<winit::platform::android::activity::AndroidApp>,
    mailbox: &Option<std::path::PathBuf>,
) -> bool {
    let (Some(app), Some(mailbox)) = (app, mailbox) else {
        return false;
    };
    let _ = std::fs::create_dir_all(mailbox);
    let result = mailbox.join("result.txt");
    let _ = std::fs::write(&result, "pending import\n");
    android_jni_launch(app, "import", mailbox, "")
}

#[cfg(target_os = "android")]
fn android_clipboard_set(
    app: &Option<winit::platform::android::activity::AndroidApp>,
    text: &str,
) -> bool {
    let Some(app) = app else { return false };
    android_jni_clipboard(app, text)
}

/// Launch `TransferBridgeActivity` via an explicit Intent, posted to
/// the UI thread. Returns false if the bridge class is missing (APK
/// built without the dex) or any JNI call fails — the caller shows an
/// honest status. The bridge reports back through the mailbox files;
/// `android_export`/`android_import` pre-wrote a `pending …` header
/// so a bridge that never runs cannot fake a result.
#[cfg(target_os = "android")]
fn android_jni_launch(
    app: &winit::platform::android::activity::AndroidApp,
    mode: &str,
    mailbox: &std::path::Path,
    slot: &str,
) -> bool {
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let result = vm.attach_current_thread(|env| -> jni::errors::Result<bool> {
        launch_inner(env, app, mode, mailbox, slot)
    });
    match result {
        Ok(v) => v,
        Err(e) => {
            eprintln!("transfer: launch attach/inner failed: {e:?}");
            false
        }
    }
}

#[cfg(target_os = "android")]
fn launch_inner(
    env: &mut jni::Env,
    app: &winit::platform::android::activity::AndroidApp,
    mode: &str,
    mailbox: &std::path::Path,
    slot: &str,
) -> jni::errors::Result<bool> {
    use jni::objects::{JObject, JString, JValue};
    // `activity_as_ptr` is the jobject handle value itself; the cast
    // API wants a reference to the handle slot, not a deref of it.
    let activity_handle = app.activity_as_ptr() as jni::sys::jobject;
    let activity = unsafe { env.as_cast_raw::<JObject>(&activity_handle) }?;
    // ComponentName(context, "com.servepeak.monkeystory.TransferBridgeActivity")
    let pkg = env.new_string("com.servepeak.monkeystory")?;
    let cls_name = env.new_string("com.servepeak.monkeystory.TransferBridgeActivity")?;
    let comp_class = env.find_class(jni::jni_str!("android/content/ComponentName"))?;
    let comp = env.new_object(
        &comp_class,
        jni::jni_sig!("(Ljava/lang/String;Ljava/lang/String;)V"),
        &[
            JValue::Object(&JObject::from(pkg)),
            JValue::Object(&JObject::from(cls_name)),
        ],
    )?;
    // Intent().setComponent(comp).putExtra("mode", ..).putExtra("mailbox", ..).putExtra("slot", ..)
    let intent_class = env.find_class(jni::jni_str!("android/content/Intent"))?;
    let intent = env.new_object(&intent_class, jni::jni_sig!("()V"), &[])?;
    let put_str = |env: &mut jni::Env, target: &JObject, key: &str, val: &str| -> bool {
        let Ok(k) = env.new_string(key) else {
            return false;
        };
        let Ok(v) = env.new_string(val) else {
            return false;
        };
        env.call_method(
            target,
            jni::jni_str!("putExtra"),
            jni::jni_sig!("(Ljava/lang/String;Ljava/lang/String;)Landroid/content/Intent;"),
            &[JValue::Object(&k), JValue::Object(&v)],
        )
        .is_ok()
    };
    env.call_method(
        &intent,
        jni::jni_str!("setComponent"),
        jni::jni_sig!("(Landroid/content/ComponentName;)Landroid/content/Intent;"),
        &[JValue::Object(&comp)],
    )?;
    if !put_str(env, &intent, "mode", mode)
        || !put_str(env, &intent, "mailbox", &mailbox.to_string_lossy())
        || !put_str(env, &intent, "slot", slot)
    {
        eprintln!("transfer: putExtra failed");
        return Ok(false);
    }
    // Load the bridge through the Activity's classloader and invoke
    // its static launcher reflectively on the Class object: this
    // thread was attached by us, so FindClass sees only the system
    // loader, and jni 0.22's call_static_method takes the class by
    // name rather than by Class object.
    let loader = env
        .call_method(
            &activity,
            jni::jni_str!("getClassLoader"),
            jni::jni_sig!("()Ljava/lang/ClassLoader;"),
            &[],
        )?
        .l()?;
    let bridge_name = env.new_string("com.servepeak.monkeystory.TransferBridgeActivity")?;
    let bridge_class = env
        .call_method(
            &loader,
            jni::jni_str!("loadClass"),
            jni::jni_sig!("(Ljava/lang/String;)Ljava/lang/Class;"),
            &[JValue::Object(&bridge_name)],
        )?
        .l()?;
    // Parameter types: Activity.class, Intent.class (framework
    // classes, findable by name).
    let activity_class = env.find_class(jni::jni_str!("android/app/Activity"))?;
    let intent_param_class = env.find_class(jni::jni_str!("android/content/Intent"))?;
    let class_class = env.find_class(jni::jni_str!("java/lang/Class"))?;
    let param_types = env.new_object_array(
        2,
        jni::objects::JClass::from(class_class),
        jni::objects::JObject::from(activity_class),
    )?;
    env.set_object_array_element(
        &param_types,
        1,
        jni::objects::JObject::from(intent_param_class),
    )?;
    let method_name = env.new_string("launchFromNative")?;
    let method = env
        .call_method(
            &bridge_class,
            jni::jni_str!("getMethod"),
            jni::jni_sig!("(Ljava/lang/String;[Ljava/lang/Class;)Ljava/lang/reflect/Method;"),
            &[JValue::Object(&method_name), JValue::Object(&param_types)],
        )?
        .l()?;
    // Object[] args = { activity, intent }
    let object_class = env.find_class(jni::jni_str!("java/lang/Object"))?;
    let args = env.new_object_array(2, jni::objects::JClass::from(object_class), activity)?;
    env.set_object_array_element(&args, 1, intent)?;
    let result = env.call_method(
        &method,
        jni::jni_str!("invoke"),
        jni::jni_sig!("(Ljava/lang/Object;[Ljava/lang/Object;)Ljava/lang/Object;"),
        &[
            JValue::Object(&jni::objects::JObject::default()),
            JValue::Object(&args),
        ],
    );
    match result {
        Ok(v) => {
            let obj = v.l()?;
            // Boolean -> booleanValue()
            let b = env
                .call_method(
                    &obj,
                    jni::jni_str!("booleanValue"),
                    jni::jni_sig!("()Z"),
                    &[],
                )?
                .z()?;
            Ok(b)
        }
        Err(e) => {
            eprintln!("transfer: launchFromNative invoke failed: {e:?}");
            Ok(false)
        }
    }
}

/// Copy `text` to the clipboard on the UI thread via `ClipboardManager`.
#[cfg(target_os = "android")]
fn android_jni_clipboard(app: &winit::platform::android::activity::AndroidApp, text: &str) -> bool {
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) };
    vm.attach_current_thread(|env| clipboard_inner(env, app, text))
        .unwrap_or(false)
}

#[cfg(target_os = "android")]
fn clipboard_inner(
    env: &mut jni::Env,
    app: &winit::platform::android::activity::AndroidApp,
    text: &str,
) -> jni::errors::Result<bool> {
    let text_j = env.new_string(text)?;
    // ClipboardManager via the activity's system service. Kept to
    // framework calls only (no app classes): the bridge activity is
    // not needed for text.
    let ctx_class = env.find_class(jni::jni_str!("android/content/Context"))?;
    let activity_handle = app.activity_as_ptr() as jni::sys::jobject;
    let activity = unsafe { env.as_cast_raw::<jni::objects::JObject>(&activity_handle) }?;
    let clip_service = env
        .get_static_field(
            &ctx_class,
            jni::jni_str!("CLIPBOARD_SERVICE"),
            jni::jni_sig!("Ljava/lang/String;"),
        )?
        .l()?;
    let service = env
        .call_method(
            &activity,
            jni::jni_str!("getSystemService"),
            jni::jni_sig!("(Ljava/lang/String;)Ljava/lang/Object;"),
            &[jni::objects::JValue::Object(&clip_service)],
        )?
        .l()?;
    let clip_class = env.find_class(jni::jni_str!("android/content/ClipData"))?;
    let label = env.new_string("MonkeyStory save")?;
    let clip = env
        .call_static_method(
            &clip_class,
            jni::jni_str!("newPlainText"),
            jni::jni_sig!(
                "(Ljava/lang/CharSequence;Ljava/lang/CharSequence;)Landroid/content/ClipData;"
            ),
            &[
                jni::objects::JValue::Object(&label),
                jni::objects::JValue::Object(&text_j),
            ],
        )?
        .l()?;
    env.call_method(
        &service,
        jni::jni_str!("setPrimaryClip"),
        jni::jni_sig!("(Landroid/content/ClipData;)V"),
        &[jni::objects::JValue::Object(&clip)],
    )?;
    Ok(true)
}
struct App {
    game: Option<mkboot::Game>,
    assets: Option<Assets>,
    exe: Option<std::path::PathBuf>,
    scene: Option<Scene>,
    window: Option<Arc<Window>>,
    surface: Option<softbuffer::Surface<Arc<Window>, Arc<Window>>>,
    audio: Option<Box<dyn gmrt::audio::Backend>>,
    keys: std::collections::BTreeSet<u32>,
    pressed: Vec<u32>,
    released: Vec<u32>,
    mouse: std::collections::BTreeSet<u32>,
    mouse_pressed: Vec<u32>,
    mouse_released: Vec<u32>,
    wheel_up: bool,
    wheel_down: bool,
    mouse_pos: (f64, f64),
    chars: Vec<u32>,
    host: MobileHost,
    /// In-game Settings panel (0.3.1): shared state in
    /// `gmrt::settings`, paint in `gmgfx::settings_paint`. While open
    /// the sim is suspended; taps route through `settings_click`.
    /// Resolution cycling is a no-op here (mobile always fits).
    settings: gmrt::settings::Settings,
    /// Opening-press gate for the suspended dialog (mirrors the native
    /// modal): presses are ignored until the click that opened the box
    /// has been released. Re-armed on the closed→open transition in tick.
    dialog_gate: gmgfx::message_paint::ClickGate,
    dialog_was_open: bool,
    next_frame: std::time::Instant,
    /// Mobile save transfer (0.3.1): a synthetic dialog the shell put
    /// up itself (status/paste-code) whose dismissal completes the
    /// transfer instead of resuming a game dialog. `None` = the open
    /// dialog, if any, belongs to the game.
    transfer_pending: Option<TransferCompletion>,
    /// The outcome of the last completed transfer, consumed by the
    /// tick handler that acts on it (import writes the slot, etc.).
    transfer_result: Option<TransferResult>,
    /// Android SAF bridge state (null off-Android): the activity
    /// handle kept from `android_main` plus the mailbox directory.
    #[cfg(target_os = "android")]
    android_app: Option<winit::platform::android::activity::AndroidApp>,
    transfer_mailbox: Option<std::path::PathBuf>,
    active_slot: u8,
    pending_import_bytes: Option<Vec<u8>>,
    pending_import_summary: Option<gmrt::save::SaveSummary>,
    pending_import_slot: u8,
}

impl App {
    fn new(exe: Option<std::path::PathBuf>) -> Self {
        Self {
            game: None,
            assets: None,
            exe,
            scene: None,
            window: None,
            surface: None,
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
            chars: Vec::new(),
            host: MobileHost::new(),
            settings: gmrt::settings::Settings::new(true, "Dynamic"),
            dialog_gate: gmgfx::message_paint::ClickGate::new(false),
            dialog_was_open: false,
            next_frame: std::time::Instant::now(),
            transfer_pending: None,
            transfer_result: None,
            #[cfg(target_os = "android")]
            android_app: None,
            transfer_mailbox: None,
            active_slot: 0,
            pending_import_bytes: None,
            pending_import_summary: None,
            pending_import_slot: 0,
        }
    }

    /// Dismiss the open dialog with `answer` and resume the suspended
    /// statement (Enter/button taps route here).
    fn dismiss_dialog(&mut self) {
        let Some(answer) = self.host.pending_answer() else {
            self.host.dismiss();
            return;
        };
        self.dismiss_with(answer);
    }

    fn dismiss_with(&mut self, answer: Answer) {
        // Capture the typed text BEFORE dismiss clears the host state:
        // a paste-code completion needs the answer it was dismissed
        // with.
        let typed = answer.text.clone();
        self.host.dismiss();
        // A synthetic transfer dialog completes here instead of
        // resuming a game dialog that does not exist. The game's own
        // dialogs have `transfer_pending == None` and resume as before.
        if self.transfer_pending.is_some() {
            if matches!(self.transfer_pending, Some(TransferCompletion::PasteCode)) {
                self.transfer_result = Some(TransferResult::CodeImport(typed));
            }
            self.transfer_pending = None;
            return;
        }
        if let Some(scene) = self.scene.as_mut() {
            let _ = scene.world.resume_dialog(answer);
        }
    }

    /// If the open dialog is a synthetic transfer dialog and it has
    /// been dismissed, consume the completion exactly once. Paste-code
    /// already stashed its text in `dismiss_with`; this only clears
    /// the pending marker for status dialogs dismissed by other paths.
    fn take_completed_transfer(&mut self) -> bool {
        if self.transfer_pending.is_none() || self.host.open() {
            return false;
        }
        self.transfer_pending = None;
        true
    }

    /// Pointer press while a dialog is open: gated, then routed by the
    /// shared click rule (prompt buttons submit; anything else is
    /// focus). Returns true when the press was consumed by the dialog.
    fn dialog_press(&mut self, x: f64, y: f64) -> bool {
        if !self.host.open() {
            return false;
        }
        if !self.dialog_gate.accepts_press() {
            return true;
        }
        let (sw, sh) = self.scene.as_ref().map(|s| s.surface).unwrap_or((640, 480));
        if let Some(answer) = self.host.click_answer(x, y, sw, sh) {
            self.dismiss_with(answer);
        }
        true
    }

    /// The window's pixels to the room's surface: the game's own
    /// coordinates the events read.
    /// The fitted stage rect `(x, y, w, h)` in window physical px:
    /// the surface letterbox-fitted into the window. Display and
    /// input both derive from this one rect, so they cannot drift
    /// (HunterStory's stretch-shader vs letterbox-input bug).
    /// Mobile always fits the screen regardless of the persisted
    /// resolution mode (the mode is read/parsed for a shared data
    /// dir, never applied by resizing a fullscreen window).
    fn stage_rect(&self) -> Option<(f64, f64, f64, f64)> {
        let (sw, sh) = self.scene.as_ref().map(|s| s.surface).unwrap_or((640, 480));
        let size = self.window.as_ref().map(|w| w.inner_size())?;
        if size.width == 0 || size.height == 0 || sw == 0 || sh == 0 {
            return None;
        }
        let (scale, ox, oy) = gmrt::resolution::letterbox_fit(
            sw as f64,
            sh as f64,
            size.width as f64,
            size.height as f64,
        );
        Some((ox, oy, sw as f64 * scale, sh as f64 * scale))
    }

    /// The window's pixels to the room's surface: the game's own
    /// coordinates the events read.
    fn to_surface(&self, x: f64, y: f64) -> (f64, f64) {
        let (sw, _sh) = self.scene.as_ref().map(|s| s.surface).unwrap_or((640, 480));
        let (sx, sy) = match self.stage_rect() {
            Some((ox, oy, w, h)) if w > 0.0 && h > 0.0 => {
                gmrt::resolution::letterbox_to_stage(x, y, w / sw as f64, ox, oy)
            }
            _ => (x, y),
        };
        // Window/surface pixels are still view (port) coordinates. The
        // desktop shell maps through the view inverse so the game's mouse
        // events see room coordinates; do the same here.
        match self.scene.as_ref().and_then(|s| s.renderer.view.as_ref()) {
            Some(v) => (
                (sx - v.px) / v.sx + v.x as f64,
                (sy - v.py) / v.sy + v.y as f64,
            ),
            None => (sx, sy),
        }
    }

    fn boot(&mut self, event_loop: &ActiveEventLoop) {
        if self.game.is_none() {
            // E4: the container is released record by record as it decodes,
            // so its raw payloads never sit beside the decoded game.
            match mkboot::boot_game(self.exe.as_deref(), &[]) {
                Ok(game) => {
                    let dir = gmrt::world::persistent_data_dir();
                    gmrt::slots::migrate_legacy_save_if_needed(&dir);
                    self.active_slot = gmrt::slots::active_slot(&dir);
                    let mut textures: gmgfx::texture::SpriteTable = mkboot::textures(&game).into();
                    let backgrounds: gmgfx::texture::BackgroundTable =
                        mkboot::backgrounds(&game).into();
                    let fonts = mkboot::fonts(&game);
                    gmgfx::settings_paint::install_menu_entry_art(&mut textures);
                    self.assets = Some(Assets {
                        textures: std::sync::Arc::new(textures),
                        backgrounds: std::sync::Arc::new(backgrounds),
                        fonts,
                    });
                    self.game = Some(game);
                }
                Err(e) => {
                    eprintln!("load failed: {e}");
                    event_loop.exit();
                    return;
                }
            }
        }
        let game = self.game.as_ref().unwrap();
        let assets = self.assets.as_ref().unwrap();
        let attrs = Window::default_attributes()
            .with_title("Monkey Story")
            .with_inner_size(winit::dpi::LogicalSize::new(640.0, 480.0));
        match event_loop.create_window(attrs) {
            Ok(window) => {
                let window = Arc::new(window);
                match softbuffer::Context::new(window.clone())
                    .and_then(|ctx| softbuffer::Surface::new(&ctx, window.clone()))
                {
                    Ok(surface) => self.surface = Some(surface),
                    Err(e) => eprintln!("surface failed: {e}"),
                }
                self.window = Some(window);
                let slot = *game.room_order.first().expect("room order") as usize;
                let mut audio: Option<Box<dyn gmrt::audio::Backend>> = {
                    #[cfg(target_os = "android")]
                    {
                        match aaudio::AAudioBackend::new() {
                            Some(real) => Some(Box::new(real)),
                            None => Some(Box::new(NullBackend::new())),
                        }
                    }
                    #[cfg(not(target_os = "android"))]
                    {
                        Some(Box::new(NullBackend::new()))
                    }
                };
                match Scene::enter(
                    game,
                    assets,
                    slot,
                    Vec::new(),
                    true,
                    None,
                    None,
                    None,
                    &mut audio,
                    &self.host,
                ) {
                    Ok(scene) => {
                        eprintln!(
                            "booted: {} ({}x{})",
                            scene.name, scene.surface.0, scene.surface.1
                        );
                        self.scene = Some(scene);
                        // The first scene built the world and warmed every
                        // per-game cache; the runtime now works from the
                        // shared tables, so Game's own payload references
                        // can go (see `Game::shed_payloads`).
                        if let Some(g) = self.game.as_mut() {
                            g.shed_payloads();
                        }
                    }
                    Err(e) => eprintln!("enter failed: {e}"),
                }
            }
            Err(e) => {
                eprintln!("window failed: {e}");
                event_loop.exit();
            }
        }
    }

    /// One paced frame: run it, handle the room change, present.
    fn tick(&mut self, event_loop: &ActiveEventLoop) {
        let Some(game) = self.game.as_ref() else {
            return;
        };
        let Some(assets) = self.assets.as_ref() else {
            return;
        };
        // Fitted stage rect for this tick's present, computed before
        // the mutable scene borrow below (`stage_rect` reads
        // `self.scene`/`self.window`, which conflict with it).
        let stage = self.stage_rect();
        let Some(scene) = self.scene.as_mut() else {
            return;
        };
        // Pace to the room's own speed, like the runner and the desktop
        // shell do.
        let speed = room_ref(game, scene.slot).speed.max(1) as u64;
        let seat = std::time::Duration::from_millis(1000 / speed);
        let now = std::time::Instant::now();
        if now < self.next_frame {
            return;
        }
        self.next_frame = now + seat;
        // Build the input before the mutable scene borrow.
        let mut input = Input {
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
        // Settings (0.4.0): 3 local save slots, compare-and-choose on
        // occupied import destination, SAF file pickers & clipboard codes.
        // Cloud sign-in is not wired on mobile yet and explains honestly.
        if self.settings.enabled {
            use gmrt::settings::{SettingsAction, SettingsView, SlotPickerFlow};
            let (sw, sh) = (scene.surface.0 as f64, scene.surface.1 as f64);
            if self.settings.is_open() {
                if input.mouse_pressed.contains(&0) {
                    input.mouse_pressed.retain(|k| *k != 0);
                    let flow_before = match &self.settings.view {
                        SettingsView::SlotPicker { flow, .. } => Some(flow.clone()),
                        _ => None,
                    };
                    if let Some(action) = self.settings.click(input.mouse_x, input.mouse_y, sw, sh)
                    {
                        let dir = gmrt::world::persistent_data_dir();
                        match action {
                            SettingsAction::CycleResolution => {}
                            SettingsAction::OpenSaveSlots => {
                                let flow = if mobile_is_on_title(game, scene) {
                                    SlotPickerFlow::TitleLoad
                                } else {
                                    SlotPickerFlow::ManageLocal
                                };
                                mobile_open_local_picker(
                                    &mut self.settings,
                                    self.active_slot,
                                    flow,
                                    "",
                                );
                            }
                            SettingsAction::SaveToSlot(slot) => {
                                let save = scene.world.capture_save();
                                let bytes = gmrt::save::to_bytes(&save);
                                match gmrt::slots::write_local_slot(&dir, slot, &bytes) {
                                    Ok(()) => {
                                        gmrt::slots::set_active_slot(&dir, slot);
                                        self.active_slot = slot;
                                        scene.world.active_save_slot = Some(slot);
                                        mobile_open_local_picker(
                                            &mut self.settings,
                                            slot,
                                            SlotPickerFlow::ManageLocal,
                                            format!("Saved to Slot {}!", slot + 1),
                                        );
                                    }
                                    Err(e) => mobile_open_local_picker(
                                        &mut self.settings,
                                        self.active_slot,
                                        SlotPickerFlow::ManageLocal,
                                        format!("Save failed: {e}"),
                                    ),
                                }
                            }
                            SettingsAction::LoadFromSlot(slot) => {
                                match gmrt::slots::read_local_slot(&dir, slot)
                                    .and_then(|b| gmrt::save::from_bytes(&b))
                                {
                                    Some(save) => {
                                        if scene.world.request_load_save(save) {
                                            gmrt::slots::set_active_slot(&dir, slot);
                                            self.active_slot = slot;
                                            scene.world.active_save_slot = Some(slot);
                                            self.settings.close();
                                        } else {
                                            self.settings.show_notice(
                                                "Load failed",
                                                "That save is invalid or for a different game.",
                                                false,
                                            );
                                        }
                                    }
                                    None => self.settings.show_notice(
                                        "Load failed",
                                        format!("Slot {} is empty.", slot + 1),
                                        false,
                                    ),
                                }
                            }
                            SettingsAction::NewGameSlot(slot) => {
                                gmrt::slots::set_active_slot(&dir, slot);
                                self.active_slot = slot;
                                scene.world.active_save_slot = Some(slot);
                                let inputname = game.rooms.iter().position(|r| {
                                    r.as_ref().map(|r| r.name == "Inputname").unwrap_or(false)
                                });
                                if let Some(target) = inputname {
                                    if mobile_is_on_title(game, scene) {
                                        scene.world.room_change = Some(target as i32);
                                    } else {
                                        scene.world.restart = true;
                                    }
                                }
                                self.settings.close();
                            }
                            SettingsAction::ExportSave => mobile_open_local_picker(
                                &mut self.settings,
                                self.active_slot,
                                SlotPickerFlow::ExportFile,
                                "",
                            ),
                            SettingsAction::ExportCode => mobile_open_local_picker(
                                &mut self.settings,
                                self.active_slot,
                                SlotPickerFlow::ExportCode,
                                "",
                            ),
                            a @ (SettingsAction::ImportSave | SettingsAction::ImportCode) => {
                                save_action(
                                    &mut self.host,
                                    &mut self.transfer_pending,
                                    &self.transfer_mailbox,
                                    #[cfg(target_os = "android")]
                                    &self.android_app,
                                    a,
                                );
                            }
                            SettingsAction::CloudUpload | SettingsAction::CloudDownload => {
                                self.settings.show_notice(
                                    "Cloud Saves",
                                    "Cloud saves are not wired on mobile yet. Use Save Slots, Export save, or transfer codes.",
                                    false,
                                );
                            }
                            SettingsAction::PickSlot(slot) => {
                                if let Some(flow) = flow_before {
                                    match flow {
                                        SlotPickerFlow::ExportFile => export_slot_action(
                                            &mut self.host,
                                            &mut self.transfer_pending,
                                            &self.transfer_mailbox,
                                            #[cfg(target_os = "android")]
                                            &self.android_app,
                                            slot,
                                            false,
                                        ),
                                        SlotPickerFlow::ExportCode => export_slot_action(
                                            &mut self.host,
                                            &mut self.transfer_pending,
                                            &self.transfer_mailbox,
                                            #[cfg(target_os = "android")]
                                            &self.android_app,
                                            slot,
                                            true,
                                        ),
                                        SlotPickerFlow::ImportDest { source } => {
                                            if let (Some(bytes), Some(incoming)) = (
                                                self.pending_import_bytes.clone(),
                                                self.pending_import_summary.clone(),
                                            ) {
                                                if let Some(cur_bytes) =
                                                    gmrt::slots::read_local_slot(&dir, slot)
                                                {
                                                    let cur_path =
                                                        gmrt::slots::local_slot_path(&dir, slot);
                                                    let current =
                                                        gmrt::save::SaveSummary::from_bytes(
                                                            &cur_bytes,
                                                            gmrt::save::file_mtime_ms(&cur_path),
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
                                                    let _ = gmrt::slots::write_local_slot(
                                                        &dir, slot, &bytes,
                                                    );
                                                    if mobile_is_on_title(game, scene) {
                                                        mobile_open_local_picker(
                                                            &mut self.settings,
                                                            self.active_slot,
                                                            SlotPickerFlow::TitleLoad,
                                                            format!(
                                                                "Imported into Slot {}. Tap Load!",
                                                                slot + 1
                                                            ),
                                                        );
                                                    } else {
                                                        self.settings.show_notice(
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
                                let slot = self.pending_import_slot;
                                self.pending_import_bytes = None;
                                self.pending_import_summary = None;
                                if mobile_is_on_title(game, scene) {
                                    mobile_open_local_picker(
                                        &mut self.settings,
                                        self.active_slot,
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
                            }
                            SettingsAction::CompareUseIncoming => {
                                let slot = self.pending_import_slot;
                                self.pending_import_summary = None;
                                if let Some(bytes) = self.pending_import_bytes.take() {
                                    let _ = gmrt::slots::write_local_slot(&dir, slot, &bytes);
                                    let mut live_loaded = false;
                                    if !mobile_is_on_title(game, scene) && slot == self.active_slot
                                    {
                                        if let Some(save) = gmrt::save::from_bytes(&bytes) {
                                            if scene.world.request_load_save(save) {
                                                self.settings.close();
                                                live_loaded = true;
                                            }
                                        }
                                    }
                                    if !live_loaded {
                                        if mobile_is_on_title(game, scene) {
                                            mobile_open_local_picker(
                                                &mut self.settings,
                                                self.active_slot,
                                                SlotPickerFlow::TitleLoad,
                                                format!(
                                                    "Imported into Slot {}. Tap Load!",
                                                    slot + 1
                                                ),
                                            );
                                        } else {
                                            self.settings.show_notice(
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
                if input.pressed.contains(&27) {
                    input.pressed.retain(|k| *k != 27);
                    self.settings.back_or_close();
                }
            }
            // No floating affordance: the panel opens only from the
            // in-game menu entry or Title Load (polled after the frame).
        }
        // Mobile save transfers: harvest a finished SAF result from
        // the mailbox, then route any completed import into the 3-slot
        // destination chooser (and Compare dialog if occupied).
        poll_mailbox(&self.transfer_mailbox, &mut self.transfer_result);
        if !self.host.open() {
            self.transfer_pending = None;
            if let Some(result) = self.transfer_result.take() {
                match decode_transfer_result(result) {
                    Ok((bytes, source)) => {
                        if let Some(summary) = gmrt::save::SaveSummary::from_bytes(&bytes, 0) {
                            self.pending_import_bytes = Some(bytes);
                            self.pending_import_summary = Some(summary);
                            mobile_open_local_picker(
                                &mut self.settings,
                                self.active_slot,
                                gmrt::settings::SlotPickerFlow::ImportDest {
                                    source: source.into(),
                                },
                                "",
                            );
                        } else {
                            self.settings.show_notice(
                                "Import failed",
                                "That file is not a valid MonkeyStory save.",
                                false,
                            );
                        }
                    }
                    Err(msg) => {
                        self.settings.show_notice("Import failed", msg, false);
                    }
                }
            }
        }
        // Pass-23 pre-raster skip, armed only with no message open
        // (mirrors the desktop HUD gate: the overlay is painted into the
        // canvas after `frame()`, outside the signature, so a skip under
        // an open message could freeze stale box pixels). Set every tick
        // so opening/closing a message takes effect immediately.
        scene.world.skip_signature = !self.host.open() && !self.settings.is_open();
        // Settings open: the sim keeps running behind the panel
        // (cursor follows the touch); the panel paints below. A
        // suspended dialog instead pauses the sim until dismissal
        // resumes the asking statement (see `dismiss_dialog`); queued
        // edges are drained so they cannot replay after resume.
        let target = if scene.world.dialog_pending() {
            input.pressed.clear();
            input.released.clear();
            input.mouse_pressed.clear();
            input.mouse_released.clear();
            input.wheel_up = false;
            input.wheel_down = false;
            None
        } else {
            scene.step(&input)
        };
        // Arm the opening-press gate on the closed→open transition: if
        // the press that opened this box is still held, it must not
        // answer the dialog it just opened.
        let open_now = self.host.open();
        if open_now && !self.dialog_was_open {
            self.dialog_gate = gmgfx::message_paint::ClickGate::new(!self.mouse.is_empty());
        }
        self.dialog_was_open = open_now;
        // Read the flags after the frame: events dispatched during it are the
        // ones that requested the restart or quit.
        let restart = scene.world.restart;
        let quit = scene.world.quit;
        scene.world.restart = false;
        scene.world.quit = false;
        let mut audio = self.audio.take();
        if quit {
            event_loop.exit();
        } else if let Some(target) = target {
            // room_goto(-1) is room_restart: the runner repeats the current
            // room, not the title. An empty slot must not be entered.
            let slot = if target < 0 {
                scene.slot
            } else {
                target as usize
            };
            if game.rooms.get(slot).and_then(|r| r.as_ref()).is_none() {
                eprintln!("room change to {slot} skipped: that room slot is empty");
            } else {
                scene.handover(game, assets, slot, false, &mut audio, &self.host);
            }
        } else if restart {
            let first = game.room_order.first().copied().unwrap_or(0) as usize;
            scene.handover(game, assets, first, true, &mut audio, &self.host);
        }
        self.audio = audio;
        // Settings (0.3.1): cursor placement for the post-panel
        // re-blit, computed before the renderer is destructured
        // below (its fields borrow disjointly, its view does not).
        let cursor_place = scene
            .world
            .live()
            .find(|i| {
                scene
                    .world
                    .objects
                    .get(i.object)
                    .map(|o| o.name == "cursorobject")
                    .unwrap_or(false)
            })
            .map(|i| {
                let (mut sx, mut sy) = (i.x, i.y);
                if let Some(v) = &scene.renderer.view {
                    sx = (i.x - v.x as f64) * v.sx + v.px;
                    sy = (i.y - v.y as f64) * v.sy + v.py;
                }
                let sprite = if i.sprite_index >= 0 {
                    i.sprite_index
                } else {
                    96
                };
                let origin = scene
                    .renderer
                    .origins
                    .get(&sprite)
                    .copied()
                    .unwrap_or((0.0, 0.0));
                (
                    sprite,
                    (i.image_index.round() as i64).max(0) as usize,
                    origin,
                    sx,
                    sy,
                )
            });
        // The message box is painted over the finished frame, never into the
        // draw list the game recorded, so a modal prompt cannot change the
        // scene's draw order.
        // Borrow the font out of the renderer instead of deep-copying its six
        // glyph tables and its atlas once per simulated frame. The canvas and
        // the font map are disjoint fields.
        let gmgfx::renderer::FrameRenderer {
            canvas,
            fonts,
            textures,
            ..
        } = &mut scene.renderer;
        self.host.overlay(canvas, fonts, &assets.backgrounds);
        // Settings (0.3.1): poll the menu entry's signal, then paint
        // the Load-style panel under the cursor.
        if self.settings.enabled {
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
                    mobile_open_local_picker(
                        &mut self.settings,
                        self.active_slot,
                        gmrt::settings::SlotPickerFlow::TitleLoad,
                        "",
                    );
                }
            }
            if self.settings.is_open() {
                if let Some(f) = gmgfx::settings_paint::pick_font(fonts, "Arial", 10, false) {
                    let font = f.clone();
                    gmgfx::settings_paint::paint_settings(
                        canvas,
                        &font,
                        &font,
                        &self.settings,
                        Some(&assets.backgrounds),
                    );
                    // Cursor stays on top (#6).
                    if let Some((sprite, frame, origin, sx, sy)) = cursor_place {
                        gmgfx::settings_paint::paint_cursor(
                            canvas, textures, sprite, frame, origin, sx, sy,
                        );
                    }
                }
            }
        }
        // Present the canvas (BGRA bytes) as 0RGB u32. The softbuffer
        // surface is the window's physical size; the stage is
        // letterbox-fitted into it (nearest-neighbour) with black
        // bars, using the same [`App::stage_rect`] as input mapping,
        // so what is touched is what is shown. When the fitted rect
        // is the exact surface (square-ish windows), this is a plain
        // 1:1 blit with no resampling.
        if let (Some(window), Some(surface)) = (self.window.as_ref(), self.surface.as_mut()) {
            let (sw, sh) = (scene.surface.0, scene.surface.1);
            let win = window.inner_size();
            if sw > 0
                && sh > 0
                && win.width > 0
                && win.height > 0
                && surface
                    .resize(
                        NonZeroU32::new(win.width).unwrap(),
                        NonZeroU32::new(win.height).unwrap(),
                    )
                    .is_ok()
            {
                let (ox, oy, dw, dh) = stage.unwrap_or((0.0, 0.0, sw as f64, sh as f64));
                let px = &scene.renderer.canvas.pixels;
                let mut buf = surface.buffer_mut().expect("buffer");
                let slice = buf.as_mut();
                // Black bars everywhere, then the fitted stage.
                slice.fill(0);
                let (dw_i, dh_i) = (dw.round() as i64, dh.round() as i64);
                let (ox_i, oy_i) = (ox.round() as i64, oy.round() as i64);
                let (ww, wh) = (win.width as i64, win.height as i64);
                for dy in 0..dh_i {
                    let wy = oy_i + dy;
                    if wy < 0 || wy >= wh {
                        continue;
                    }
                    let sy = (dy * sh as i64 / dh_i.max(1)).min(sh as i64 - 1);
                    let src_row = &px[(sy as usize) * sw as usize * 4..];
                    let dst_row = &mut slice[(wy as usize) * win.width as usize..];
                    for dx in 0..dw_i {
                        let wx = ox_i + dx;
                        if wx < 0 || wx >= ww {
                            continue;
                        }
                        let sx = (dx * sw as i64 / dw_i.max(1)).min(sw as i64 - 1);
                        let s = &src_row[sx as usize * 4..sx as usize * 4 + 4];
                        let (b, g, r) = (s[0], s[1], s[2]);
                        dst_row[wx as usize] = ((r as u32) << 16) | ((g as u32) << 8) | b as u32;
                    }
                }
                let _ = buf.present();
            }
            window.request_redraw();
        }
        // Sleep until the next paced tick instead of busy-spinning between
        // 30 Hz frames; winit still wakes immediately on input events.
        event_loop.set_control_flow(ControlFlow::WaitUntil(self.next_frame));
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // Android/iOS call resumed on every return from background. Rebooting
        // there reset the player to the title and discarded all progress.
        // The window surface must still be rebuilt: backgrounding (the
        // SAF picker counts — it stops this activity) destroys the
        // underlying surface, and presenting to the stale handle stays
        // black forever.
        if self.scene.is_some() {
            if let Some(window) = self.window.clone() {
                match softbuffer::Context::new(window.clone())
                    .and_then(|ctx| softbuffer::Surface::new(&ctx, window))
                {
                    Ok(surface) => self.surface = Some(surface),
                    Err(e) => eprintln!("surface recreate failed: {e}"),
                }
            }
            return;
        }
        self.boot(event_loop);
    }

    fn window_event(&mut self, _loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed
                    && event.physical_key == PhysicalKey::Code(winit::keyboard::KeyCode::Enter)
                    && self.host.open()
                {
                    self.dismiss_dialog();
                    return;
                }
                // Backspace edits the open prompt (soft-keyboard delete
                // arrives here on Android) instead of feeding the sim.
                if event.state == ElementState::Pressed
                    && event.physical_key == PhysicalKey::Code(winit::keyboard::KeyCode::Backspace)
                    && self.host.open()
                {
                    self.host.backspace();
                    return;
                }
                if let Some(code) = vk_code(event.physical_key) {
                    match event.state {
                        ElementState::Pressed => {
                            if self.keys.insert(code) {
                                self.pressed.push(code);
                            }
                        }
                        ElementState::Released => {
                            if self.keys.remove(&code) {
                                self.released.push(code);
                            }
                        }
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.mouse_pos = self.to_surface(position.x, position.y);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let b = match button {
                    MouseButton::Left => 0u32,
                    MouseButton::Right => 1,
                    MouseButton::Middle => 2,
                    _ => 0,
                };
                match state {
                    ElementState::Pressed => {
                        if self.dialog_press(self.mouse_pos.0, self.mouse_pos.1) {
                            return;
                        }
                        if self.mouse.insert(b) {
                            self.mouse_pressed.push(b);
                        }
                    }
                    ElementState::Released => {
                        self.dialog_gate.release();
                        if self.mouse.remove(&b) {
                            self.mouse_released.push(b);
                        }
                    }
                }
            }
            WindowEvent::Touch(touch) => {
                // The touch is a mouse-left at its position: the game's
                // menus and buttons are the same input the desktop has.
                let (x, y) = self.to_surface(touch.location.x, touch.location.y);
                self.mouse_pos = (x, y);
                match touch.phase {
                    TouchPhase::Started => {
                        if self.dialog_press(x, y) {
                            return;
                        }
                        if self.mouse.insert(0) {
                            self.mouse_pressed.push(0);
                        }
                    }
                    TouchPhase::Ended | TouchPhase::Cancelled => {
                        self.dialog_gate.release();
                        if self.mouse.remove(&0) {
                            self.mouse_released.push(0);
                        }
                    }
                    TouchPhase::Moved => {}
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32,
                };
                if y > 0.0 {
                    self.wheel_up = true;
                } else if y < 0.0 {
                    self.wheel_down = true;
                }
            }
            WindowEvent::Ime(Ime::Commit(text)) => {
                // The name entry: the game reads typed characters, and an
                // open prompt reads what was typed since it was asked.
                self.chars.extend(text.chars().map(|c| c as u32));
                self.host.commit_text(&text);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.tick(event_loop);
    }
}

/// An explicit data override, if the environment names one
/// (`MONKEYSTORY_EXE` in dev). `None` means: use the embedded pack —
/// every release build carries it, so no companion file is needed.
pub fn explicit_data_path() -> Option<std::path::PathBuf> {
    std::env::var_os("MONKEYSTORY_EXE").map(std::path::PathBuf::from)
}

/// Beside-the-exe candidates for dev builds without an embedded pack.
pub fn exe_path() -> std::path::PathBuf {
    if let Some(p) = explicit_data_path() {
        return p;
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for candidate in [
                "gamedata",
                "assets/gamedata",
                "MonkeyStoryv400.exe",
                "../MonkeyStoryv400.exe",
                "assets/MonkeyStoryv400.exe",
            ] {
                let p = dir.join(candidate);
                if p.is_file()
                    || (p.is_dir()
                        && (p.join("index.bin").is_file()
                            || p.join("gamedata/index.bin").is_file()))
                {
                    return p;
                }
            }
        }
    }
    std::path::PathBuf::from("MonkeyStoryv400.exe")
}

/// Run the shell. On Android this is called from the NativeActivity
/// entry point; on iOS from the app's main.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoop::new()?;
    let mut app = App::new(explicit_data_path());
    event_loop.run_app(&mut app)?;
    Ok(())
}

#[cfg(not(target_os = "android"))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    run()
}

/// The Android entry point: the game's own run, on the NativeActivity's
/// dedicated thread.
/// Extract the game executable from the APK's assets into writable storage.
///
/// `current_exe()` on Android points at the zygote/linker, not the APK, so the
/// shell's normal search cannot find the 52 MB game file that build-apk.sh
/// packages under `assets/`. The activity's AssetManager is the only path to
/// it; writing it out once lets the unchanged `mkboot::load` read it.
#[cfg(target_os = "android")]
fn asset_exe_path(
    app: &winit::platform::android::activity::AndroidApp,
) -> Option<std::path::PathBuf> {
    use std::io::Read;
    let manager = app.asset_manager();
    // Prefer the extracted tree (docs/gamedata-tree.md) when the APK carries it.
    let root = std::env::temp_dir().join("monkeystory-gamedata");
    let mut dirs = vec![std::ffi::CString::new("gamedata").ok()?];
    let mut tree_ok = false;
    while let Some(d) = dirs.pop() {
        if let Some(mut listing) = manager.open_dir(&d) {
            // ndk 0.9: AssetDir is Iterator<Item=CString>, not Read.
            for entry_cstr in &mut listing {
                let entry = entry_cstr.to_string_lossy().into_owned();
                if entry.is_empty() {
                    continue;
                }
                let rel = format!("{}/{}", d.to_string_lossy(), entry);
                let rel_c = std::ffi::CString::new(rel.as_str())
                    .ok()
                    .unwrap_or_default();
                if rel_c.as_bytes_with_nul().is_empty() {
                    continue;
                }
                if entry.ends_with(".z") || entry == "index.bin" || entry == "records.bin" {
                    if let Some(mut asset) = manager.open(&rel_c) {
                        let mut bytes = Vec::new();
                        if asset.read_to_end(&mut bytes).ok().is_some() {
                            let dest = root.join(&rel);
                            if let Some(parent) = dest.parent() {
                                std::fs::create_dir_all(parent).ok()?;
                            }
                            std::fs::write(&dest, &bytes).ok()?;
                        }
                    }
                } else {
                    dirs.push(rel_c);
                }
            }
            tree_ok = true;
        }
    }
    if tree_ok && root.join("gamedata/index.bin").is_file() {
        eprintln!(
            "extracted gamedata tree from APK to {}",
            root.join("gamedata").display()
        );
        return Some(root.join("gamedata"));
    }
    let name = std::ffi::CString::new("MonkeyStoryv400.exe").ok()?;
    let mut asset = manager.open(&name)?;
    let mut bytes = Vec::new();
    asset.read_to_end(&mut bytes).ok()?;
    let path = root.join("MonkeyStoryv400.exe");
    std::fs::create_dir_all(path.parent()?).ok()?;
    std::fs::write(&path, &bytes).ok()?;
    eprintln!("extracted game data from APK to {}", path.display());
    Some(path)
}

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    // Embedded pack first (release builds); the APK-asset extraction
    // below is only the dev fallback when this binary carries no pack.
    let exe = if mkboot::pack::has_embedded() {
        None
    } else {
        asset_exe_path(&app)
            .map(Some)
            .unwrap_or_else(|| Some(exe_path()))
    };
    // SAF transfer mailbox in app-private cache storage (no
    // permission needed; the bridge activity shares the process).
    // Do not use std::env::temp_dir() here: on Android it follows the
    // process environment rather than Context.getCacheDir(), so the
    // Java bridge and Rust shell can disagree about the directory.
    let (mailbox, files_dir) = android_app_dirs(&app);
    let mailbox = mailbox.unwrap_or_else(|| std::env::temp_dir().join("monkeystory-transfer"));
    // Point HOME at the app files dir before any world/save code runs:
    // `persistent_data_dir()` derives the slot dir from HOME, and the
    // app process env has HOME=/ (EACCES on every save/import write).
    if let Some(files) = &files_dir {
        std::env::set_var("HOME", files);
        eprintln!("transfer: HOME {}", files.display());
    }
    match std::fs::create_dir_all(&mailbox) {
        Ok(()) => eprintln!("transfer: mailbox {} ready", mailbox.display()),
        Err(e) => eprintln!("transfer: mailbox {} create failed: {e}", mailbox.display()),
    }
    let event_loop = EventLoop::builder()
        .with_android_app(app.clone())
        .build()
        .expect("event loop");
    let mut app_state = App::new(exe);
    app_state.android_app = Some(app);
    app_state.transfer_mailbox = Some(mailbox);
    event_loop.run_app(&mut app_state).expect("run");
}

#[cfg(target_os = "android")]
fn android_app_dirs(
    app: &winit::platform::android::activity::AndroidApp,
) -> (Option<std::path::PathBuf>, Option<std::path::PathBuf>) {
    use jni::objects::{JObject, JString};
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr().cast()) };
    let result = vm.attach_current_thread(|env| -> jni::errors::Result<(String, String)> {
        let activity_handle = app.activity_as_ptr() as jni::sys::jobject;
        let activity = unsafe { env.as_cast_raw::<JObject>(&activity_handle) }?;
        let cache_dir = env
            .call_method(
                &activity,
                jni::jni_str!("getCacheDir"),
                jni::jni_sig!("()Ljava/io/File;"),
                &[],
            )?
            .l()?;
        let files_dir = env
            .call_method(
                &activity,
                jni::jni_str!("getFilesDir"),
                jni::jni_sig!("()Ljava/io/File;"),
                &[],
            )?
            .l()?;
        let abs_path = |env: &mut jni::Env, dir: &JObject| -> jni::errors::Result<String> {
            let path_obj = env
                .call_method(
                    dir,
                    jni::jni_str!("getAbsolutePath"),
                    jni::jni_sig!("()Ljava/lang/String;"),
                    &[],
                )?
                .l()?;
            let path_handle = path_obj.as_raw();
            let path = unsafe { env.as_cast_raw::<JString>(&path_handle) }?;
            Ok(path.to_string())
        };
        Ok((abs_path(env, &cache_dir)?, abs_path(env, &files_dir)?))
    });
    match result {
        Ok((cache, files)) if !cache.is_empty() && !files.is_empty() => (
            Some(std::path::PathBuf::from(cache).join("monkeystory-transfer")),
            Some(std::path::PathBuf::from(files)),
        ),
        Ok(_) => {
            eprintln!("transfer: Context cache/files dir returned no path");
            (None, None)
        }
        Err(e) => {
            eprintln!("transfer: Context dirs failed: {e:?}");
            (None, None)
        }
    }
}

#[cfg(test)]
mod host_tests {
    use super::*;
    use gmrt::message::{Input, Message};

    fn font() -> gmdata::font::Font {
        gmdata::font::Font {
            name: "test".into(),
            face: "test".into(),
            size: 10,
            bold: 0,
            italic: 0,
            first_char: 32,
            last_char: 127,
            tables: vec![vec![0; 256]; 6],
            atlas: gmdata::sprite::Bitmap::raw(16, 16, vec![255; 256].into()),
        }
    }

    #[test]
    fn a_plain_message_is_published_and_dismissed() {
        let mut host = MobileHost::new();
        assert!(!host.open());
        let answer = host.ask(&Message::message("hello"));
        assert_eq!(answer.button, 0);
        assert!(host.open());
        let seen = host.shared.lock().seen.clone();
        assert_eq!(seen, vec!["hello"]);
        let mut canvas = gmgfx::canvas::Canvas::new(320, 240);
        let fonts: std::collections::BTreeMap<i32, std::sync::Arc<gmdata::font::Font>> =
            std::collections::BTreeMap::from([(0, std::sync::Arc::new(font()))]);
        host.overlay(&mut canvas, &fonts, &gmgfx::texture::BackgroundTable::new());
        assert!(canvas.pixels.iter().any(|p| *p != 0), "a box was drawn");
        host.dismiss();
        assert!(!host.open());
    }

    #[test]
    fn a_prompt_defers_until_dismissal_with_typed_or_default_text() {
        let mut host = MobileHost::new();
        let mut prompt = Message::message("Username:");
        prompt.input = Some(Input::Text);
        prompt.default = "guest".into();
        host.commit_text("Jos");
        // Publishing only: the deferred answer arrives on dismissal.
        let _ = host.ask(&prompt);
        assert_eq!(
            host.pending_answer().map(|a| a.text),
            Some("Jos".into()),
            "IME text typed before the prompt reaches the edit field"
        );
        host.commit_text("e");
        assert_eq!(
            host.pending_answer().map(|a| a.text),
            Some("Jose".into()),
            "text typed while the prompt is open appends"
        );
        host.dismiss();
        let _ = host.ask(&prompt);
        assert_eq!(
            host.pending_answer().map(|a| a.text),
            Some("guest".into()),
            "after dismissal the default is used"
        );
    }

    /// Kills: prompt text that can only grow. Backspace (physical or
    /// soft keyboard) must pop the last character from the edit field,
    /// and a full-value replace (the web hidden input's `input` event,
    /// which owns deletion/autocorrect) must not append.
    #[test]
    fn prompt_text_can_shrink_by_backspace_and_replace() {
        let mut host = MobileHost::new();
        let mut prompt = Message::message("Username:");
        prompt.input = Some(Input::Text);
        prompt.default = "guest".into();
        let _ = host.ask(&prompt);
        host.commit_text("Jose");
        host.backspace();
        assert_eq!(
            host.pending_answer().map(|a| a.text),
            Some("Jos".into()),
            "backspace pops one character"
        );
        host.set_prompt_text("Ana");
        assert_eq!(
            host.pending_answer().map(|a| a.text),
            Some("Ana".into()),
            "full-value replace swaps the edit field"
        );
        host.backspace();
        host.backspace();
        host.backspace();
        host.backspace();
        assert_eq!(
            host.pending_answer().map(|a| a.text),
            Some("guest".into()),
            "backspace past empty falls back to the default, never panics"
        );
    }

    /// Kills: a completed transfer's synthetic message being consumed
    /// by the game's own dismissal path (which would resume_dialog a
    /// dialog that does not exist or swallow the real one), and the
    /// mailbox contract drifting from what the Java bridge writes.
    #[test]
    fn transfer_dialog_round_trip_and_mailbox_contract() {
        let mut host = MobileHost::new();
        let mut app = App::new(None);
        app.host = host.clone();
        assert!(!app.take_completed_transfer(), "nothing pending");

        // Export result shown as a synthetic dialog; dismissal routes
        // through dismiss_with (the shell's real path) and completes
        // without touching resume_dialog.
        host.ask(&Message::message("Exported save.msav"));
        assert!(host.open(), "synthetic dialog is published");
        app.transfer_pending = Some(TransferCompletion::Status("Exported save.msav".into()));
        let answer = host.pending_answer().expect("plain message answers");
        app.dismiss_with(answer);
        assert!(!host.open(), "synthetic dialog dismissed");
        assert!(app.transfer_pending.is_none(), "completion consumed");
        assert!(app.transfer_result.is_none(), "status carries no payload");

        // Paste-code prompt: the typed answer reaches the result when
        // the prompt is dismissed through the shell path.
        host.ask(&Message::input("Paste transfer code:", "", Input::Text));
        app.transfer_pending = Some(TransferCompletion::PasteCode);
        host.set_prompt_text("MSAVX/1 demo");
        let answer = host.pending_answer().expect("prompt answers");
        app.dismiss_with(answer);
        match &app.transfer_result {
            Some(TransferResult::CodeImport(text)) => assert_eq!(text, "MSAVX/1 demo"),
            other => panic!("expected code import, got {other:?}"),
        }
        app.transfer_result = None;

        // A completion left over by a non-button dismissal path is
        // consumed exactly once by the tick poll.
        app.transfer_pending = Some(TransferCompletion::Status("x".into()));
        assert!(app.take_completed_transfer(), "closed dialog completes");
        assert!(!app.take_completed_transfer(), "not twice");

        // Mailbox contract: header line fields are read back exactly.
        let parsed = parse_mailbox_result(
            "ok export save.msav 1234\nextra payload\n",
            Some("rawbytes"),
        )
        .expect("well-formed mailbox result parses");
        assert_eq!(parsed.kind, "export");
        assert_eq!(parsed.file_name, "save.msav");
        assert_eq!(parsed.byte_len, 1234);
        assert_eq!(parsed.payload.as_deref(), Some("rawbytes"));
        assert!(parse_mailbox_result("cancel import\n", None).is_none());
        assert!(parse_mailbox_result("garbage\n", None).is_none());
    }

    /// Kills: a bridge import result being deleted by the poll before
    /// its payload is read, and a header-only result disappearing
    /// without ever reaching the import validator.
    #[test]
    fn poll_mailbox_surfaces_import_payload_and_missing_payload() {
        let dir =
            std::env::temp_dir().join(format!("monkeystory-mailbox-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mailbox dir");
        let mailbox = Some(dir.clone());
        let mut result = None;

        std::fs::write(dir.join("payload.bin"), b"save-bytes").expect("payload");
        std::fs::write(dir.join("result.txt"), "ok import testsave.msav 10\n").expect("result");
        poll_mailbox(&mailbox, &mut result);
        match result.take() {
            Some(TransferResult::FileImport(bytes)) => assert_eq!(bytes, b"save-bytes"),
            other => panic!("expected file import, got {other:?}"),
        }
        assert!(!dir.join("result.txt").exists(), "result consumed");
        assert!(!dir.join("payload.bin").exists(), "payload consumed");

        std::fs::write(dir.join("result.txt"), "ok import testsave.msav 10\n")
            .expect("header-only result");
        poll_mailbox(&mailbox, &mut result);
        match result.take() {
            Some(TransferResult::FileImport(bytes)) => assert!(bytes.is_empty()),
            other => panic!("expected explicit empty import, got {other:?}"),
        }
        assert!(
            apply_transfer_result(TransferResult::FileImport(Vec::new()))
                .contains("not a MonkeyStory save"),
            "missing payload reaches validation instead of vanishing"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod decode_tests {
    use crate::audio_decode::{decode, resample};

    fn sounds() -> Vec<gmdata::sound::Sound> {
        let path = gmdata::fixtures::executable().expect("MONKEYSTORY_EXE must be set");
        let bytes = std::fs::read(path).expect("read game exe");
        let header = gmdata::container::find_header(&bytes).expect("header");
        let pre = gmdata::container::find_preamble(&bytes, header).expect("preamble");
        let data = bytes[pre.payload_offset..pre.payload_offset + pre.payload_len].to_vec();
        let stream = gmdata::stream::parse(&gmdata::container::unshuffle(&pre, data).expect("key"))
            .expect("stream");
        stream.sections[0]
            .records
            .iter()
            .filter_map(|r| gmdata::sound::read(&r.decode().ok()?).ok())
            .collect()
    }

    #[test]
    fn the_game_sounds_decode_to_samples() {
        let list = sounds();
        let jump = list.iter().find(|s| s.name == "Jump").expect("Jump sound");
        let jump = decode(&jump.audio.clone().unwrap_or_default()).expect("wav decodes");
        assert!(
            jump.pcm.len() > 100,
            "Jump produced {} samples",
            jump.pcm.len()
        );
        assert_eq!(jump.sample_rate, 22_050, "the game's effects are 22.05 kHz");
        let bgm = list
            .iter()
            .find(|s| s.name == "HenesysBGM")
            .expect("BGM sound");
        let bgm = decode(&bgm.audio.clone().unwrap_or_default()).expect("mp3 decodes");
        assert!(
            bgm.pcm.len() > 1000,
            "HenesysBGM produced {} samples",
            bgm.pcm.len()
        );
        assert_eq!(bgm.sample_rate, 22_050, "the game's music is 22.05 kHz");

        // The AAudio device is 44.1 kHz: resampling doubles the sample count
        // without changing the sound's duration. A sound played at the raw
        // rate used to finish in half the time, a full octave high.
        let stretched = resample(&jump.pcm, jump.sample_rate, 44_100);
        assert_eq!(stretched.len(), jump.pcm.len() * 2, "22.05 -> 44.1 kHz");
        assert_eq!(stretched[0], jump.pcm[0]);
        assert_eq!(
            *stretched.last().expect("non-empty"),
            *jump.pcm.last().expect("non-empty"),
            "the tail sample survives"
        );
        assert_eq!(
            resample(&jump.pcm, 44_100, 44_100),
            jump.pcm,
            "identity at the device rate"
        );
    }
}

#[cfg(test)]
mod mixer_tests {
    use crate::audio_mixer::{mix, Voice};
    use std::collections::BTreeMap;

    #[test]
    fn overlapping_voices_sum_and_the_device_clips() {
        let mut named: BTreeMap<String, Vec<Voice>> = BTreeMap::new();
        named.insert(
            "Hit".into(),
            vec![
                Voice::new(vec![0.6, 0.6], false),
                Voice::new(vec![0.6, 0.6], false),
            ],
        );
        let mut out = [0.0f32; 2];
        mix(named.values_mut(), &mut out);
        assert_eq!(out, [1.0, 1.0], "two loud hits clip at the device range");
        assert!(
            named["Hit"].iter().all(|v| v.finished()),
            "both one-shots ended"
        );
        mix(named.values_mut(), &mut out);
        assert_eq!(out, [1.0, 1.0], "finished voices are not replayed");
    }

    #[test]
    fn a_short_one_shot_leaves_the_rest_of_the_buffer_to_other_voices() {
        let mut named: BTreeMap<String, Vec<Voice>> = BTreeMap::new();
        named.insert("Blip".into(), vec![Voice::new(vec![0.1], false)]);
        named.insert("BGM".into(), vec![Voice::new(vec![0.25, 0.5, 0.75], true)]);
        let mut out = [0.0f32; 3];
        mix(named.values_mut(), &mut out);
        assert_eq!(
            out,
            [0.35, 0.5, 0.75],
            "the blip contributes only to the first frame"
        );
        assert_eq!(
            named["BGM"][0].pos, 3,
            "the loop kept stepping through the whole buffer"
        );
        mix(named.values_mut(), &mut out);
        assert_eq!(named["Blip"].len(), 0, "the spent one-shot is retired");
        assert_eq!(named["BGM"][0].pos, 6, "the loop wraps and keeps playing");
    }
}

#[cfg(test)]
mod vk_tests {
    use super::vk_code;
    use winit::keyboard::{KeyCode as K, PhysicalKey};

    fn code(k: K) -> Option<u32> {
        vk_code(PhysicalKey::Code(k))
    }

    /// Kills: the mobile shell's key map drifting from the desktop/web
    /// shells. Letters and digits are their ASCII codes; both shifts fold
    /// to VK 16, both ctrls to 17, both alts to 18, as GM has one code per
    /// modifier; unmapped keys answer None instead of a guessed code.
    #[test]
    fn mobile_vk_codes_match_the_desktop_table() {
        assert_eq!(code(K::KeyA), Some(65));
        assert_eq!(code(K::KeyZ), Some(90));
        assert_eq!(code(K::Digit0), Some(48));
        assert_eq!(code(K::Digit9), Some(57));
        assert_eq!(code(K::Space), Some(32));
        assert_eq!(code(K::Enter), Some(13));
        assert_eq!(code(K::ShiftLeft), Some(16));
        assert_eq!(code(K::ShiftRight), Some(16));
        assert_eq!(code(K::ControlLeft), Some(17));
        assert_eq!(code(K::ControlRight), Some(17));
        assert_eq!(code(K::AltLeft), Some(18));
        assert_eq!(code(K::AltRight), Some(18));
        assert_eq!(code(K::Escape), Some(27));
        assert_eq!(code(K::ArrowLeft), Some(37));
        assert_eq!(code(K::F1), Some(112));
        assert_eq!(code(K::Numpad5), Some(101));
        assert_eq!(code(K::NumLock), None, "unmapped keys are dropped");
    }
}
