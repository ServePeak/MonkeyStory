//! The mobile shell: the same game core (gmrt's frame loop, gmgfx's
//! CPU canvas) driven by a winit event loop and presented through
//! softbuffer. winit 0.30 covers Android (NativeActivity) and iOS
//! natively; this crate builds as a static/cdylib for both targets.
//!
//! The room-flow logic mirrors the desktop shell's (Scene::enter, the
//! room-change handover, the per-room speed pacing) because the
//! desktop main.rs is a binary; the core crates are shared verbatim.

use std::num::NonZeroU32;
use std::sync::Arc;

use gmrt::frame::{frame, Input};
use gmsnd::backend::NullBackend;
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
    backgrounds: std::collections::BTreeMap<u32, gmgfx::texture::Texture>,
}

fn room_ref(game: &mkboot::Game, slot: usize) -> &gmdata::room::Room {
    game.rooms
        .get(slot)
        .and_then(|r| r.as_ref())
        .or_else(|| game.rooms.iter().flatten().next())
        .expect("the game has no rooms")
}

/// The game's resource maps, loaded once at boot and shared by every
/// room change.
struct Assets {
    textures: std::collections::BTreeMap<i32, Vec<gmgfx::texture::Texture>>,
    backgrounds: std::collections::BTreeMap<u32, gmgfx::texture::Texture>,
}

impl Scene {
    fn enter(
        game: &mkboot::Game,
        assets: &Assets,
        slot: usize,
        carried: Vec<gmrt::instance::Instance>,
        first_boot: bool,
        globals: Option<(f64, f64, f64, std::collections::HashMap<String, gmvm::value::Value>)>,
        audio: &mut Option<Box<dyn gmrt::audio::Backend>>,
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
        // The room's Create/Room Start events read the game-wide counters and
        // explicit globals, so seed them before either runs — the desktop shell
        // does the same, and doing it afterwards let a room start against zeroed
        // lives/health.
        if let Some((lives, score, health, globals)) = globals {
            world.lives = lives;
            world.score = score;
            world.health = health;
            world.globals = globals;
        }
        if let Some(backend) = audio.take() {
            world.audio = backend;
        }
        mkboot::start_with(&mut world, room, first_boot)?;
        let views = gmrt::view::Views::from_room(room);
        let surface = views.surface(room.width, room.height);
        let mut renderer = gmgfx::renderer::FrameRenderer::capture(&world, surface.0, surface.1);
        renderer.textures = assets.textures.clone();
        renderer.fonts = mkboot::fonts(game);
        if views.draw_rect().is_some() {
            renderer.view = Some(gmgfx::renderer::ViewRect::of(&views.list[0]));
        }
        renderer.room(room.colour, &assets.backgrounds);
        renderer.layers(true, &room.backgrounds, &assets.backgrounds, (room.width, room.height));
        Ok(Scene {
            slot,
            name: room.name.clone(),
            world,
            renderer,
            room_width: room.width,
            room_height: room.height,
            surface,
            colour: room.colour,
            backgrounds: assets.backgrounds.clone(),
        })
    }

    /// Run one frame; return a requested room-change target, if any.
    fn step(&mut self, input: &Input) -> Option<usize> {
        self.renderer.room(self.colour, &self.backgrounds);
        frame(
            &mut self.world,
            &mut self.renderer,
            input,
            (self.room_width, self.room_height),
        )
        .ok()?;
        self.world.room_change.take().map(|t| t.max(0) as usize)
    }

    /// Hand the world over to the target room, keeping the persistent
    /// instances and the runner's globals.
    fn handover(
        &mut self,
        game: &mkboot::Game,
        assets: &Assets,
        slot: usize,
        audio: &mut Option<Box<dyn gmrt::audio::Backend>>,
    ) {
        let _ = mkboot::end_room(&mut self.world, false);
        let carried = self.world.take_persistent();
        let (lives, score, health) = (self.world.lives, self.world.score, self.world.health);
        let globals = self.world.globals.clone();
        *audio = Some(self.world.audio_for_handover());
        if let Ok(next) = Scene::enter(
            game,
            assets,
            slot,
            carried,
            false,
            Some((lives, score, health, globals)),
            audio,
        ) {
            *self = next;
        }
    }
}

/// The Windows virtual-key numbers the game's own events use, mapped
/// from winit's physical-key positions.
fn vk_code(key: PhysicalKey) -> Option<u32> {
    let PhysicalKey::Code(code) = key else { return None };
    use winit::keyboard::KeyCode as K;
    Some(match code {
        K::KeyA => 65, K::KeyB => 66, K::KeyC => 67, K::KeyD => 68,
        K::KeyE => 69, K::KeyF => 70, K::KeyG => 71, K::KeyH => 72,
        K::KeyI => 73, K::KeyJ => 74, K::KeyK => 75, K::KeyL => 76,
        K::KeyM => 77, K::KeyN => 78, K::KeyO => 79, K::KeyP => 80,
        K::KeyQ => 81, K::KeyR => 82, K::KeyS => 83, K::KeyT => 84,
        K::KeyU => 85, K::KeyV => 86, K::KeyW => 87, K::KeyX => 88,
        K::KeyY => 89, K::KeyZ => 90,
        K::Digit0 => 48, K::Digit1 => 49, K::Digit2 => 50, K::Digit3 => 51,
        K::Digit4 => 52, K::Digit5 => 53, K::Digit6 => 54, K::Digit7 => 55,
        K::Digit8 => 56, K::Digit9 => 57,
        K::Space => 32, K::Enter => 13, K::Backspace => 8,
        K::ShiftLeft | K::ShiftRight => 16,
        K::ControlLeft | K::ControlRight => 17,
        K::AltLeft | K::AltRight => 18,
        K::Escape => 27,
        K::ArrowLeft => 37, K::ArrowUp => 38, K::ArrowRight => 39, K::ArrowDown => 40,
        K::F1 => 112, K::F2 => 113, K::F3 => 114, K::F4 => 115,
        K::F5 => 116, K::F6 => 117, K::F7 => 118, K::F8 => 119,
        K::F9 => 120, K::F10 => 121, K::F11 => 122, K::F12 => 123,
        _ => return None,
    })
}

struct App {
    game: Option<mkboot::Game>,
    assets: Option<Assets>,
    exe: std::path::PathBuf,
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
    next_frame: std::time::Instant,
}

impl App {
    fn new(exe: std::path::PathBuf) -> Self {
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
            next_frame: std::time::Instant::now(),
        }
    }

    /// The window's pixels to the room's surface: the game's own
    /// coordinates the events read.
    fn to_surface(&self, x: f64, y: f64) -> (f64, f64) {
        let (sw, sh) = self
            .scene
            .as_ref()
            .map(|s| s.surface)
            .unwrap_or((640, 480));
        match self.window.as_ref().map(|w| w.inner_size()) {
            Some(size) if size.width > 0 && size.height > 0 => (
                x * sw as f64 / size.width as f64,
                y * sh as f64 / size.height as f64,
            ),
            _ => (x, y),
        }
    }


    fn boot(&mut self, event_loop: &ActiveEventLoop) {
        if self.game.is_none() {
            match mkboot::load(&self.exe) {
                Ok((game, _stream)) => {
                    let textures = mkboot::textures(&game);
                    let backgrounds = mkboot::backgrounds(&game);
                    self.assets = Some(Assets { textures, backgrounds });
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
                let mut audio = Some(Box::new(NullBackend::new()) as Box<dyn gmrt::audio::Backend>);
                match Scene::enter(game, assets, slot, Vec::new(), true, None, &mut audio) {
                    Ok(scene) => {
                        eprintln!("booted: {} ({}x{})", scene.name, scene.surface.0, scene.surface.1);
                        self.scene = Some(scene);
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
        let Some(game) = self.game.as_ref() else { return };
        let Some(assets) = self.assets.as_ref() else { return };
        let Some(scene) = self.scene.as_mut() else { return };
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
        if let Some(target) = scene.step(&input) {
            let mut audio = self.audio.take();
            scene.handover(game, assets, target, &mut audio);
            self.audio = audio;
        }
        // Present the canvas (BGRA bytes) as 0RGB u32.
        if let (Some(window), Some(surface)) = (self.window.as_ref(), self.surface.as_mut()) {
            let (w, h) = (scene.surface.0, scene.surface.1);
            if w > 0 && h > 0
                && surface
                    .resize(NonZeroU32::new(w).unwrap(), NonZeroU32::new(h).unwrap())
                    .is_ok()
            {
                let mut buf = surface.buffer_mut().expect("buffer");
                let px = &scene.renderer.canvas.pixels;
                let slice = buf.as_mut();
                for i in 0..slice.len() {
                    let b = px[i * 4] as u32;
                    let g = px[i * 4 + 1] as u32;
                    let r = px[i * 4 + 2] as u32;
                    slice[i] = (r << 16) | (g << 8) | b;
                }
                let _ = buf.present();
            }
            window.request_redraw();
        }
        event_loop.set_control_flow(ControlFlow::Poll);
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        self.boot(event_loop);
    }

    fn window_event(&mut self, _loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::KeyboardInput { event, .. } => {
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
                        if self.mouse.insert(b) {
                            self.mouse_pressed.push(b);
                        }
                    }
                    ElementState::Released => {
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
                        if self.mouse.insert(0) {
                            self.mouse_pressed.push(0);
                        }
                    }
                    TouchPhase::Ended | TouchPhase::Cancelled => {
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
                // The name entry: the game reads typed characters.
                self.chars.extend(text.chars().map(|c| c as u32));
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.tick(event_loop);
    }
}

/// Find the game exe next to the shell, like the desktop's own search.
pub fn exe_path() -> std::path::PathBuf {
    if let Ok(exe) = std::env::var("MONKEYSTORY_EXE") {
        return std::path::PathBuf::from(exe);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for candidate in [
                "MonkeyStoryv400.exe",
                "../MonkeyStoryv400.exe",
                "assets/MonkeyStoryv400.exe",
            ] {
                let p = dir.join(candidate);
                if p.exists() {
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
    let mut app = App::new(exe_path());
    event_loop.run_app(&mut app)?;
    Ok(())
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    run()
}

/// The Android entry point: the game's own run, on the NativeActivity's
/// dedicated thread.
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
fn android_main(app: winit::platform::android::activity::AndroidApp) {
    use winit::platform::android::EventLoopBuilderExtAndroid;
    let event_loop = EventLoop::builder().with_android_app(app).build().expect("event loop");
    let mut app_state = App::new(exe_path());
    event_loop.run_app(&mut app_state).expect("run");
}
