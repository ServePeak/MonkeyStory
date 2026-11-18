//! A real backend, behind the `real` feature so the default build has no audio
//! dependency and the headless tests stay hermetic.
//!
//! Music is decoded from the extracted file (which is what MCI was handed) and
//! effects from bytes, which is the runner's split.

use crate::backend::Backend;
use rodio::Source;
use std::collections::BTreeMap;
use std::io::Cursor;

pub struct RodioBackend {
    _stream: rodio::OutputStream,
    handle: rodio::OutputStreamHandle,
    sinks: BTreeMap<String, rodio::Sink>,
    /// MCI has one music channel; remember which sink owns it.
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
            sinks: BTreeMap::new(),
            music: None,
        })
    }

    fn sink(&mut self, name: &str) -> Option<&mut rodio::Sink> {
        if !self.sinks.contains_key(name) {
            let sink = rodio::Sink::try_new(&self.handle).ok()?;
            self.sinks.insert(name.to_string(), sink);
        }
        self.sinks.get_mut(name)
    }
}

impl Backend for RodioBackend {
    fn play_music(&mut self, name: &str, path: &str, looping: bool) -> bool {
        let Ok(file) = std::fs::File::open(path) else { return false };
        let Ok(source) = rodio::Decoder::new(std::io::BufReader::new(file)) else { return false };
        self.stop_music();
        let Some(sink) = self.sink(name) else { return false };
        // Looping music repeats the decoded source; the loop flag is the
        // MCI play parameter the runner passes.
        if looping {
            sink.append(source.repeat_infinite());
        } else {
            sink.append(source.buffered());
        }
        sink.play();
        self.music = Some(name.to_string());
        true
    }

    fn stop_music(&mut self) {
        if let Some(name) = self.music.take() {
            self.stop(&name);
        }
    }

    fn play_effect(&mut self, name: &str, bytes: &[u8], looping: bool) {
        let Ok(source) = rodio::Decoder::new(Cursor::new(bytes.to_vec())) else { return };
        let Some(sink) = self.sink(name) else { return };
        // `sound_loop` on a memory sound is `sndPlaySound` with the loop flag.
        if looping {
            sink.append(source.repeat_infinite());
        } else {
            sink.append(source.buffered());
        }
        sink.play();
    }

    fn stop(&mut self, name: &str) {
        if let Some(sink) = self.sinks.get(name) {
            sink.stop();
        }
        self.sinks.remove(name);
    }

    fn stop_all(&mut self) {
        for (_, sink) in self.sinks.iter() {
            sink.stop();
        }
        self.sinks.clear();
        self.music = None;
    }

    fn is_playing(&self, name: &str) -> bool {
        self.sinks.get(name).map(|s| !s.empty()).unwrap_or(false)
    }
}

impl std::fmt::Debug for RodioBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RodioBackend")
    }
}
