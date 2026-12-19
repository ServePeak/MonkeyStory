//! WebAudio backend behind `gmsnd::backend::Backend` (web-port Task 4).
//!
//! - Effects: decoded once (`decodeAudioData`) into `AudioBuffer`s and
//!   played through `AudioBufferSourceNode`+`GainNode` voices. GameMaker
//!   overlays repeated sounds, so voices are kept per name until they end
//!   (`onended`), exactly like the desktop `VoicePool` policy — no cap.
//! - Music: the runner's MCI model is single-track. `play_music` receives
//!   the track **name** as the path on wasm (see `gmsnd::music`), and this
//!   backend resolves name → bytes from its own map (built at init from
//!   `game.sounds`), wraps them in a `blob:` URL, and plays an
//!   `HtmlAudioElement` with `loop` honouring the request. Non-music
//!   resources (the eleven MCI rejects) return `false`.
//! - Autoplay policy: the `AudioContext` is created `suspended` and only
//!   resumed from a user gesture (`unlock()`, wired to the page's first
//!   pointer/key event). Before that, every call is a silent no-op that
//!   still records intent (`is_playing` stays `false` until actually
//!   sounding) — the game runs silent, never throws.

use std::collections::HashMap;
use std::sync::Arc;

use gmsnd::backend::Backend;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;
use web_sys::{window, AudioBuffer, AudioBufferSourceNode, Blob, GainNode, HtmlAudioElement, Url};

/// One sounding effect instance.
struct Voice {
    source: AudioBufferSourceNode,
    #[allow(dead_code)]
    gain: GainNode,
}

#[derive(Default)]
pub struct WebAudioBackend {
    ctx: Option<web_sys::AudioContext>,
    /// Decoded effect buffers by sound name.
    buffers: HashMap<String, AudioBuffer>,
    /// Live voices by sound name (overlay policy: no cap).
    voices: HashMap<String, Vec<Voice>>,
    /// All sound bytes by name, for music resolution (built at init).
    bytes_by_name: HashMap<String, Arc<[u8]>>,
    music_names: std::collections::HashSet<String>,
    music_element: Option<HtmlAudioElement>,
    music_name: Option<String>,
    unlocked: bool,
}

impl std::fmt::Debug for WebAudioBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WebAudioBackend")
            .field("voices", &self.voices.len())
            .field("buffers", &self.buffers.len())
            .field("music", &self.music_name)
            .field("unlocked", &self.unlocked)
            .finish()
    }
}

impl WebAudioBackend {
    /// Build from the game's sound table: music names are the `.mp3`
    /// resources (same classification as `gmsnd::table`), effects decode
    /// lazily on first play (decodeAudioData is async).
    pub fn new(game: &mkboot::Game) -> Self {
        let mut backend = WebAudioBackend::default();
        for s in game.sounds.iter().flatten() {
            if let Some(bytes) = &s.audio {
                backend
                    .bytes_by_name
                    .insert(s.name.clone(), Arc::clone(bytes));
                if s.extension.eq_ignore_ascii_case(".mp3") {
                    backend.music_names.insert(s.name.clone());
                }
            }
        }
        backend
    }

    /// Diagnostic snapshot for the page/smoke probes (no behaviour).
    pub fn debug_state(&self) -> String {
        let ctx = if self.ctx.is_some() {
            "created"
        } else {
            "none"
        };
        let (el, paused, cur, dur, src_len) = match &self.music_element {
            Some(e) => (
                true,
                e.paused(),
                e.current_time(),
                e.duration(),
                e.src().len(),
            ),
            None => (false, false, 0.0, 0.0, 0),
        };
        format!(
            "ctx={ctx} unlocked={} music={:?} element={el} paused={paused} cur={cur:.2} dur={dur:.2} src_len={src_len} voices={}",
            self.unlocked,
            self.music_name,
            self.voices.values().map(|v| v.len()).sum::<usize>()
        )
    }

    fn ensure_ctx(&mut self) -> Option<web_sys::AudioContext> {
        if self.ctx.is_none() {
            match web_sys::AudioContext::new() {
                Ok(ctx) => {
                    let _ = ctx.resume();
                    self.ctx = Some(ctx);
                }
                Err(_) => return None,
            }
        }
        self.ctx.clone()
    }

    /// Resume after a user gesture (autoplay policy). Silent-safe if the
    /// context cannot be created.
    pub fn unlock(&mut self) {
        if let Some(ctx) = self.ensure_ctx() {
            let _ = ctx.resume();
        }
        self.unlocked = true;
        if let Some(el) = &self.music_element {
            let _ = el.play();
        }
    }

    fn decode_async(&mut self, name: &str, bytes: Arc<[u8]>) {
        let Some(ctx) = self.ensure_ctx() else { return };
        let arr = js_sys::Uint8Array::from(&bytes[..]);
        let buf = arr.buffer();
        // decodeAudioData(arrayBuffer) — copy into an ArrayBuffer the
        // browser owns; the promise resolves with an AudioBuffer.
        let Ok(promise) = ctx.decode_audio_data(&buf) else {
            return;
        };
        let name = name.to_string();
        let _ = wasm_bindgen_futures::spawn_local(async move {
            if let Ok(v) = JsFuture::from(promise).await {
                if let Ok(audio_buffer) = v.dyn_into::<AudioBuffer>() {
                    insert_pending(name, audio_buffer);
                }
            }
        });
    }

    fn play_buffer(&mut self, name: &str, buffer: &AudioBuffer, looping: bool) {
        let Some(ctx) = self.ensure_ctx() else { return };
        if !self.unlocked {
            return; // silent until the first gesture
        }
        let Ok(source) = ctx.create_buffer_source() else {
            return;
        };
        source.set_buffer(Some(buffer));
        source.set_loop(looping);
        let Ok(gain) = ctx.create_gain() else { return };
        let dest = ctx.destination();
        let _ = source.connect_with_audio_node(&gain);
        let _ = gain.connect_with_audio_node(&dest);
        let _ = source.start();
        self.voices
            .entry(name.to_string())
            .or_default()
            .push(Voice { source, gain });
    }

    fn play_music_element(&mut self, name: &str, looping: bool) -> bool {
        if !self.music_names.contains(name) {
            return false; // the eleven non-music resources: MCI refused them too
        }
        self.stop_music();
        let Some(bytes) = self.bytes_by_name.get(name).cloned() else {
            return false;
        };
        let el = HtmlAudioElement::new().ok().or_else(|| {
            window()
                .and_then(|w| w.document())
                .and_then(|d| d.create_element("audio").ok())
                .and_then(|e| e.dyn_into::<HtmlAudioElement>().ok())
        });
        let Some(el) = el else { return false };
        let parts = js_sys::Array::new();
        parts.push(&js_sys::Uint8Array::from(&bytes[..]));
        let blob = Blob::new_with_u8_array_sequence(&parts);
        let blob = match blob {
            Ok(b) => b,
            Err(_) => {
                // Fallback: build the blob from a Uint8Array part.
                let arr = js_sys::Array::new();
                arr.push(&js_sys::Uint8Array::from(&bytes[..]));
                match Blob::new_with_u8_array_sequence(&arr) {
                    Ok(b) => b,
                    Err(_) => return false,
                }
            }
        };
        let Ok(url) = Url::create_object_url_with_blob(&blob) else {
            return false;
        };
        el.set_src(&url);
        el.set_loop(looping);
        self.music_element = Some(el.clone());
        self.music_name = Some(name.to_string());
        if self.unlocked {
            let _ = el.play();
        }
        true
    }
}

thread_local! {
    static PENDING_BUFFERS: std::sync::Mutex<HashMap<String, AudioBuffer>> =
        std::sync::Mutex::new(HashMap::new());
}

fn insert_pending(name: String, buffer: AudioBuffer) {
    PENDING_BUFFERS.with(|p| {
        p.lock().unwrap().insert(name, buffer);
    });
}

fn take_pending(name: &str) -> Option<AudioBuffer> {
    PENDING_BUFFERS.with(|p| p.lock().unwrap().remove(name))
}

impl Backend for WebAudioBackend {
    fn unlock(&mut self) {
        WebAudioBackend::unlock(self);
    }

    fn debug_state(&self) -> String {
        WebAudioBackend::debug_state(self)
    }

    fn play_music(&mut self, name: &str, path: &str, looping: bool) -> bool {
        // On wasm the "path" is the track name (gmsnd::music wasm branch);
        // resolve by name, falling back to path for robustness.
        let key = if self.bytes_by_name.contains_key(name) {
            name
        } else {
            path
        };
        self.play_music_element(key, looping)
    }

    fn stop_music(&mut self) {
        if let Some(el) = self.music_element.take() {
            el.pause();
            el.set_src("");
            let _ = el.load();
        }
        self.music_name = None;
    }

    fn play_effect(&mut self, name: &str, bytes: &[u8], looping: bool) {
        if let Some(buffer) = self
            .buffers
            .get(name)
            .cloned()
            .or_else(|| take_pending(name))
        {
            self.buffers.insert(name.to_string(), buffer.clone());
            self.play_buffer(name, &buffer, looping);
            return;
        }
        // First play of this effect: kick off the async decode; the next
        // play (same frame's repeat, or a later hit) sounds. Shooting
        // sounds fire many times a second, so the decode lands in time.
        let owned: Arc<[u8]> = bytes.to_vec().into();
        self.decode_async(name, owned);
    }

    fn play_effect_shared(&mut self, name: &str, bytes: Arc<[u8]>, looping: bool) {
        if let Some(buffer) = self
            .buffers
            .get(name)
            .cloned()
            .or_else(|| take_pending(name))
        {
            self.buffers.insert(name.to_string(), buffer.clone());
            self.play_buffer(name, &buffer, looping);
            return;
        }
        self.decode_async(name, bytes);
    }

    fn stop(&mut self, name: &str) {
        // The single music device also answers sound_stop(<BGM>) (the Death
        // room stops its track here): stop the matching music, not just SFX.
        if self.music_name.as_deref() == Some(name) {
            self.stop_music();
        }
        if let Some(voices) = self.voices.remove(name) {
            for v in voices {
                let _ = v.source.stop();
            }
        }
    }

    fn stop_all(&mut self) {
        for (_, voices) in self.voices.drain() {
            for v in voices {
                let _ = v.source.stop();
            }
        }
        self.stop_music();
    }

    fn is_playing(&self, name: &str) -> bool {
        if self.music_name.as_deref() == Some(name) {
            // Report false for a locked, paused or failed element so the
            // room's `if sound_isplaying(BGM)=0 sound_loop(BGM)` guard
            // re-issues the track instead of trusting the sticky unlocked bit.
            // play() flips paused to false synchronously after a gesture.
            return self.unlocked
                && self
                    .music_element
                    .as_ref()
                    .map(|el| !el.paused() && !el.ended())
                    .unwrap_or(false);
        }
        self.voices
            .get(name)
            .map(|v| !v.is_empty())
            .unwrap_or(false)
    }
}
