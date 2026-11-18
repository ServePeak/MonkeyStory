//! The playback seam. Music is handed over as a file path (the runner's MCI
//! model); effects as bytes (its `sndPlaySound` model).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    Music { name: String, path: String, looping: bool, bytes: usize },
    Effect { name: String, bytes: usize, looping: bool },
    Stop { name: String },
    StopAll,
}

/// What a platform backend must provide.
pub trait Backend: std::fmt::Debug {
    /// Play music from a file. Returns false when the file cannot be opened —
    /// which is what MCI does with the eleven resources that are not music.
    fn play_music(&mut self, name: &str, path: &str, looping: bool) -> bool;
    /// Stop the music channel before another track starts. The runner's MCI
    /// player is a single device: `FUN_004859bc` calls `FUN_00483f28` on the
    /// current music before opening the next file, so starting B does not leave
    /// A audible underneath it.
    fn stop_music(&mut self) {}
    fn play_effect(&mut self, name: &str, bytes: &[u8], looping: bool);
    fn stop(&mut self, name: &str);
    fn stop_all(&mut self);
    fn is_playing(&self, name: &str) -> bool;
}

/// A backend that records what it was asked and never makes a sound. It is the
/// test double, and it refuses music whose file it has not been given, so the
/// unplayable-track behaviour can be exercised.
#[derive(Debug, Default, Clone)]
pub struct NullBackend {
    pub calls: Arc<Mutex<Vec<Call>>>,
    pub playing: Arc<Mutex<BTreeMap<String, bool>>>,
    /// The music channel, which is single: a new track replaces it.
    pub music: Arc<Mutex<Option<String>>>,
    /// Names whose playback must fail, standing in for MCI's refusal.
    pub refuse: Arc<Mutex<Vec<String>>>,
}

impl NullBackend {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }

    pub fn refuse(&self, name: &str) {
        self.refuse.lock().unwrap().push(name.to_string());
    }
}

impl Backend for NullBackend {
    fn play_music(&mut self, name: &str, path: &str, looping: bool) -> bool {
        self.calls.lock().unwrap().push(Call::Music {
            name: name.to_string(),
            path: path.to_string(),
            looping,
            bytes: std::fs::metadata(path).map(|m| m.len() as usize).unwrap_or(0),
        });
        if self.refuse.lock().unwrap().iter().any(|n| n == name) {
            return false;
        }
        self.playing.lock().unwrap().insert(name.to_string(), true);
        *self.music.lock().unwrap() = Some(name.to_string());
        true
    }

    fn stop_music(&mut self) {
        if let Some(name) = self.music.lock().unwrap().take() {
            self.calls.lock().unwrap().push(Call::Stop { name: name.clone() });
            self.playing.lock().unwrap().remove(&name);
        }
    }

    fn play_effect(&mut self, name: &str, bytes: &[u8], looping: bool) {
        self.calls.lock().unwrap().push(Call::Effect {
            name: name.to_string(),
            bytes: bytes.len(),
            looping,
        });
        self.playing.lock().unwrap().insert(name.to_string(), true);
    }

    fn stop(&mut self, name: &str) {
        self.calls.lock().unwrap().push(Call::Stop { name: name.to_string() });
        self.playing.lock().unwrap().remove(name);
    }

    fn stop_all(&mut self) {
        self.calls.lock().unwrap().push(Call::StopAll);
        self.playing.lock().unwrap().clear();
        *self.music.lock().unwrap() = None;
    }

    fn is_playing(&self, name: &str) -> bool {
        *self.playing.lock().unwrap().get(name).unwrap_or(&false)
    }
}
