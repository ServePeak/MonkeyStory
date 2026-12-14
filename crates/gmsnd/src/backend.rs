//! The playback seam. Music is handed over as a file path (the runner's MCI
//! model); effects as bytes (its `sndPlaySound` model).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    Music {
        name: String,
        path: String,
        looping: bool,
        bytes: usize,
    },
    Effect {
        name: String,
        bytes: usize,
        looping: bool,
    },
    Stop {
        name: String,
    },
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
    /// Play an effect whose bytes belong to the shared sound table. A backend
    /// that needs an owning source overrides this to keep the refcount; the
    /// default is the borrowed form. D12.
    fn play_effect_shared(&mut self, name: &str, bytes: Arc<[u8]>, looping: bool) {
        self.play_effect(name, &bytes, looping);
    }
    fn stop(&mut self, name: &str);
    fn stop_all(&mut self);
    fn is_playing(&self, name: &str) -> bool;
    /// Resume after a user gesture (browser autoplay policy). Only the
    /// web backend overrides this; native backends are always live.
    fn unlock(&mut self) {}
    /// One-line diagnostic snapshot for smoke probes (empty by default).
    fn debug_state(&self) -> String {
        String::new()
    }
}

/// One playing instance. `rodio::Sink` is one in the real backend; tests use
/// an inert voice so the overlay policy can be exercised without a device.
pub trait Voice {
    fn is_empty(&self) -> bool;
    fn stop(&self);
}

/// Every live voice for a sound name. GameMaker's `sound_play` starts a new
/// instance each time, so a repeated hit overlays itself; a single sink per
/// name made the second hit wait for the first to finish. `stop(name)` stops
/// all of that name's voices, which is what `sound_stop` does.
#[derive(Debug)]
pub struct VoicePool<S> {
    by_name: BTreeMap<String, Vec<S>>,
}

impl<S: Voice> Default for VoicePool<S> {
    fn default() -> Self {
        Self {
            by_name: BTreeMap::new(),
        }
    }
}

impl<S: Voice> VoicePool<S> {
    pub fn add(&mut self, name: String, voice: S) {
        let voices = self.by_name.entry(name).or_default();
        voices.retain(|v| !v.is_empty());
        voices.push(voice);
    }

    pub fn stop(&mut self, name: &str) {
        if let Some(voices) = self.by_name.remove(name) {
            for voice in &voices {
                voice.stop();
            }
        }
    }

    pub fn stop_all(&mut self) {
        for voices in self.by_name.values() {
            for voice in voices {
                voice.stop();
            }
        }
        self.by_name.clear();
    }

    pub fn is_playing(&self, name: &str) -> bool {
        self.by_name
            .get(name)
            .map(|voices| voices.iter().any(|v| !v.is_empty()))
            .unwrap_or(false)
    }

    #[cfg(test)]
    fn len(&self, name: &str) -> usize {
        self.by_name.get(name).map(Vec::len).unwrap_or(0)
    }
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
            bytes: std::fs::metadata(path)
                .map(|m| m.len() as usize)
                .unwrap_or(0),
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
            self.calls
                .lock()
                .unwrap()
                .push(Call::Stop { name: name.clone() });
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
        self.calls.lock().unwrap().push(Call::Stop {
            name: name.to_string(),
        });
        self.playing.lock().unwrap().remove(name);
        // The real backend drops the MCI channel here. Leaving `music` set
        // made the next `play_music` emit a second Stop for the same name.
        let mut music = self.music.lock().unwrap();
        if music.as_deref() == Some(name) {
            *music = None;
        }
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

#[cfg(test)]
mod tests {
    use super::{Voice, VoicePool};
    use std::cell::Cell;
    use std::rc::Rc;

    struct FakeVoice(Rc<Cell<bool>>);
    impl Voice for FakeVoice {
        fn is_empty(&self) -> bool {
            self.0.get()
        }
        fn stop(&self) {
            self.0.set(true);
        }
    }

    /// Kills: a map with one sink per name and `append`, where a second hit of
    /// the same sound waited in that sound's queue instead of starting
    /// alongside the first. The pool must hold two voices for two plays.
    #[test]
    fn a_repeated_effect_overlays_instead_of_queueing() {
        let mut pool = VoicePool::default();
        let first = Rc::new(Cell::new(false));
        let second = Rc::new(Cell::new(false));
        pool.add("Hit".into(), FakeVoice(first.clone()));
        pool.add("Hit".into(), FakeVoice(second.clone()));
        assert_eq!(pool.len("Hit"), 2, "two live voices");
        assert!(pool.is_playing("Hit"));

        // Finishing the first does not make the second start later: it was
        // already its own voice. A new hit prunes the finished one.
        first.set(true);
        assert!(pool.is_playing("Hit"), "the second voice is still audible");
        pool.add("Hit".into(), FakeVoice(Rc::new(Cell::new(false))));
        assert_eq!(pool.len("Hit"), 2, "finished voices are pruned");

        pool.stop("Hit");
        assert!(!pool.is_playing("Hit"));
    }
}
