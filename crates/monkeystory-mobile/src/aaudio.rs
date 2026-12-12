//! Android audio without oboe's C++ build: AAudio through ndk's pure-Rust
//! bindings, and pure-Rust decoding through symphonia. The runner hands music
//! as a file path (MCI) and effects as bytes (sndPlaySound); both become a
//! mono f32 sample buffer that the data callback mixes.

use crate::audio_decode::{decode, resample, DecodeCache, STREAM_RATE};
use crate::audio_mixer::{mix, Voice};
use gmrt::audio::Backend;
use ndk::audio::{
    AudioCallbackResult, AudioDirection, AudioFormat, AudioStream, AudioStreamBuilder,
};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

#[derive(Debug)]
pub struct AAudioBackend {
    voices: Arc<Mutex<BTreeMap<String, Vec<Voice>>>>,
    /// Effects decoded once; a repeated play shares the samples (D19).
    cache: DecodeCache,
    /// The music channel is single, so its samples get one slot: replaying the
    /// same track does not decode it again.
    music_pcm: Option<(String, Arc<[f32]>)>,
    music: Option<String>,
    // Kept alive for the lifetime of the backend: dropping it stops the device.
    _stream: AudioStream,
}

impl AAudioBackend {
    /// `None` when the device cannot be opened; the caller falls back to the
    /// recording backend rather than pretending audio works.
    pub fn new() -> Option<Self> {
        let voices: Arc<Mutex<BTreeMap<String, Vec<Voice>>>> =
            Arc::new(Mutex::new(BTreeMap::new()));
        let callback_voices = voices.clone();
        let builder = AudioStreamBuilder::new()
            .ok()?
            .direction(AudioDirection::Output)
            .format(AudioFormat::PCM_Float)
            .channel_count(1)
            .sample_rate(STREAM_RATE as i32)
            .data_callback(Box::new(move |_stream, data, frames| {
                // SAFETY: AAudio owns `data` for the callback's duration
                // with `frames` float samples in it (negative counts are
                // clamped); the slice never escapes this closure.
                let out = unsafe {
                    std::slice::from_raw_parts_mut(data as *mut f32, frames.max(0) as usize)
                };
                out.fill(0.0);
                let mut voices = callback_voices.lock().unwrap();
                // Keep the name keys: `stop(name)` looks voices up by the
                // sound's name, so only the per-name lists are mixed in place.
                mix(voices.values_mut(), out);
                voices.retain(|_, list| !list.is_empty());
                AudioCallbackResult::Continue
            }));
        let stream = builder.open_stream().ok()?;
        stream.request_start().ok()?;
        Some(AAudioBackend {
            voices,
            cache: DecodeCache::new(),
            music_pcm: None,
            music: None,
            _stream: stream,
        })
    }

    fn add(&mut self, name: &str, pcm: Arc<[f32]>, looping: bool) {
        self.voices
            .lock()
            .unwrap()
            .entry(name.to_string())
            .or_default()
            .push(Voice::from_shared(pcm, looping));
    }
}

impl Backend for AAudioBackend {
    fn play_music(&mut self, name: &str, path: &str, looping: bool) -> bool {
        let pcm = match &self.music_pcm {
            Some((cached, pcm)) if cached == name => Arc::clone(pcm),
            _ => {
                let Ok(bytes) = std::fs::read(path) else {
                    return false;
                };
                let Some(decoded) = decode(&bytes) else {
                    return false;
                };
                let pcm: Arc<[f32]> =
                    resample(&decoded.pcm, decoded.sample_rate, STREAM_RATE).into();
                self.music_pcm = Some((name.to_string(), Arc::clone(&pcm)));
                pcm
            }
        };
        self.stop_music();
        self.add(name, pcm, looping);
        self.music = Some(name.to_string());
        true
    }

    fn stop_music(&mut self) {
        if let Some(name) = self.music.take() {
            self.stop(&name);
        }
    }

    fn play_effect(&mut self, name: &str, bytes: &[u8], looping: bool) {
        if let Some(pcm) = self.cache.decode(name, bytes) {
            self.add(name, pcm, looping);
        }
    }

    fn stop(&mut self, name: &str) {
        self.voices.lock().unwrap().remove(name);
    }

    fn stop_all(&mut self) {
        self.voices.lock().unwrap().clear();
        self.music = None;
    }

    fn is_playing(&self, name: &str) -> bool {
        self.voices
            .lock()
            .unwrap()
            .get(name)
            .map(|voices| voices.iter().any(|voice| !voice.finished()))
            .unwrap_or(false)
    }
}
