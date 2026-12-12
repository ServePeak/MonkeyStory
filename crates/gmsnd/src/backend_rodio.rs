//! A real backend, behind the `real` feature so the default build has no audio
//! dependency and the headless tests stay hermetic.
//!
//! Music is decoded from the extracted file (which is what MCI was handed) and
//! effects from bytes, which is the runner's split.

use crate::backend::{Backend, Voice, VoicePool};
use rodio::Source;
use std::io::Cursor;
use std::sync::Arc;

impl Voice for rodio::Sink {
    fn is_empty(&self) -> bool {
        rodio::Sink::empty(self)
    }
    fn stop(&self) {
        rodio::Sink::stop(self)
    }
}

pub struct RodioBackend {
    _stream: rodio::OutputStream,
    handle: rodio::OutputStreamHandle,
    voices: VoicePool<rodio::Sink>,
    /// MCI has one music channel; remember which name owns it.
    music: Option<String>,
}

impl RodioBackend {
    /// None when the platform has no output device; the caller must say so
    /// rather than pretend audio works.
    pub fn new() -> Option<Self> {
        let (stream, handle) = rodio::OutputStream::try_default().ok()?;
        Some(RodioBackend {
            _stream: stream,
            handle,
            voices: VoicePool::default(),
            music: None,
        })
    }
}

impl Backend for RodioBackend {
    fn play_music(&mut self, name: &str, path: &str, looping: bool) -> bool {
        let Ok(file) = std::fs::File::open(path) else {
            return false;
        };
        let Ok(source) = rodio::Decoder::new(std::io::BufReader::new(file)) else {
            return false;
        };
        self.stop_music();
        let Ok(sink) = rodio::Sink::try_new(&self.handle) else {
            return false;
        };
        // Looping music repeats the decoded source; the loop flag is the
        // MCI play parameter the runner passes.
        if looping {
            sink.append(source.repeat_infinite());
        } else {
            sink.append(source.buffered());
        }
        sink.play();
        self.voices.add(name.to_string(), sink);
        self.music = Some(name.to_string());
        true
    }

    fn stop_music(&mut self) {
        if let Some(name) = self.music.take() {
            self.stop(&name);
        }
    }

    fn play_effect(&mut self, name: &str, bytes: &[u8], looping: bool) {
        // Game code reaches this backend only via play_effect_shared (the
        // table hands out Arc<[u8]>); the borrowed form exists for direct
        // trait callers. Route it through the shared path with one Arc
        // copy so the two bodies cannot drift, instead of duplicating the
        // sink logic with its own `bytes.to_vec()` copy.
        self.play_effect_shared(name, Arc::from(bytes), looping);
    }

    /// rodio's decoder owns its source for as long as it plays, so the old
    /// `Cursor::new(bytes.to_vec())` copied the whole sample per play. A
    /// `Cursor<Arc<[u8]>>` is an owning, `Send + Sync` source over the table's
    /// own bytes, so the play copies nothing. D12.
    fn play_effect_shared(&mut self, name: &str, bytes: Arc<[u8]>, looping: bool) {
        let Ok(source) = rodio::Decoder::new(Cursor::new(bytes)) else {
            return;
        };
        let Ok(sink) = rodio::Sink::try_new(&self.handle) else {
            return;
        };
        if looping {
            sink.append(source.repeat_infinite());
        } else {
            sink.append(source.buffered());
        }
        sink.play();
        self.voices.add(name.to_string(), sink);
    }

    fn stop(&mut self, name: &str) {
        self.voices.stop(name);
        if self.music.as_deref() == Some(name) {
            self.music = None;
        }
    }

    fn stop_all(&mut self) {
        self.voices.stop_all();
        self.music = None;
    }

    fn is_playing(&self, name: &str) -> bool {
        self.voices.is_playing(name)
    }
}

impl std::fmt::Debug for RodioBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RodioBackend")
    }
}
