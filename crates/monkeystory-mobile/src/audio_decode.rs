//! Pure-Rust audio decoding shared by the Android AAudio backend.
//! Host tests exercise it against the game's own sound records.

use std::collections::BTreeMap;
use std::io::Cursor;
use std::sync::Arc;

/// The device rate every voice is resampled to.
pub const STREAM_RATE: u32 = 44_100;

/// One decoded sound: mono f32 samples and the rate they were encoded at.
#[derive(Debug, Clone, PartialEq)]
pub struct Decoded {
    pub pcm: Vec<f32>,
    pub sample_rate: u32,
}

/// Decode one buffer (an extracted mp3 file or a WAV effect) into mono f32.
pub fn decode(bytes: &[u8]) -> Option<Decoded> {
    let hint = symphonia::core::probe::Hint::new();
    let probe = symphonia::default::get_probe()
        .format(
            &hint,
            symphonia::core::io::MediaSourceStream::new(
                Box::new(Cursor::new(bytes.to_vec())),
                symphonia::core::io::MediaSourceStreamOptions::default(),
            ),
            &symphonia::core::formats::FormatOptions::default(),
            &symphonia::core::meta::MetadataOptions::default(),
        )
        .ok()?;
    let mut reader = probe.format;
    let track = reader.default_track()?;
    let params = track.codec_params.clone();
    // The game's effects and music are 22.05 kHz. Dropping this rate and
    // feeding the samples to a 44.1 kHz device played every sound an octave
    // high and half as long.
    let sample_rate = params.sample_rate?;
    let mut decoder = symphonia::default::get_codecs()
        .make(&params, &symphonia::core::codecs::DecoderOptions::default())
        .ok()?;
    let mut pcm = Vec::new();
    loop {
        let packet = match reader.next_packet() {
            Ok(packet) => packet,
            Err(_) => break,
        };
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(_) => continue,
        };
        // `make_equivalent` only allocates an empty buffer; `convert` copies
        // the decoded samples into it. Using the former produced silence.
        let mut samples = symphonia::core::audio::AudioBuffer::<f32>::new(
            decoded.capacity() as u64,
            *decoded.spec(),
        );
        decoded.convert(&mut samples);
        let left = samples.planes().planes().first().copied().unwrap_or(&[]);
        pcm.extend_from_slice(left);
    }
    (!pcm.is_empty()).then_some(Decoded { pcm, sample_rate })
}

/// Decoded, resampled effect samples by sound name.
///
/// The Android backend decoded and resampled an effect on every `sound_play`,
/// so a repeated shot paid the decoder and the resample again. A hit here is a
/// refcount bump, and the playing `Voice` shares the buffer instead of owning a
/// copy. D19.
#[derive(Debug, Default, Clone)]
pub struct DecodeCache {
    entries: BTreeMap<String, Arc<[f32]>>,
}

impl DecodeCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, name: &str) -> Option<Arc<[f32]>> {
        self.entries.get(name).cloned()
    }

    /// The samples for `name`: a hit shares what a previous play decoded, a
    /// miss decodes and resamples once and keeps the result.
    pub fn decode(&mut self, name: &str, bytes: &[u8]) -> Option<Arc<[f32]>> {
        if let Some(pcm) = self.entries.get(name) {
            return Some(Arc::clone(pcm));
        }
        let decoded = crate::audio_decode::decode(bytes)?;
        let pcm: Arc<[f32]> = resample(&decoded.pcm, decoded.sample_rate, STREAM_RATE).into();
        self.entries.insert(name.to_string(), Arc::clone(&pcm));
        Some(pcm)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Linear resample a mono buffer to the device rate. The runner's MCI plays
/// at the file's own rate; the AAudio stream is shared by every voice, so
/// each voice is resampled here instead. Endpoints are clamped, which keeps
/// the last sample audible for a one-sample-long sound.
pub fn resample(pcm: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == 0 || to == 0 || pcm.is_empty() || from == to {
        return pcm.to_vec();
    }
    let step = from as f64 / to as f64;
    let out_len = (pcm.len() as f64 / step).ceil().max(1.0) as usize;
    let last = pcm.len() - 1;
    (0..out_len)
        .map(|i| {
            let src = i as f64 * step;
            let i0 = (src.floor() as usize).min(last);
            let i1 = (i0 + 1).min(last);
            let frac = (src - src.floor()) as f32;
            pcm[i0] + (pcm[i1] - pcm[i0]) * frac
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav_mono16(rate: u32, samples: &[i16]) -> Vec<u8> {
        let data_len = (samples.len() * 2) as u32;
        let mut out = Vec::with_capacity(44 + data_len as usize);
        out.extend_from_slice(b"RIFF");
        out.extend_from_slice(&(36 + data_len).to_le_bytes());
        out.extend_from_slice(b"WAVEfmt ");
        out.extend_from_slice(&16u32.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&rate.to_le_bytes());
        out.extend_from_slice(&(rate * 2).to_le_bytes());
        out.extend_from_slice(&2u16.to_le_bytes());
        out.extend_from_slice(&16u16.to_le_bytes());
        out.extend_from_slice(b"data");
        out.extend_from_slice(&data_len.to_le_bytes());
        for s in samples {
            out.extend_from_slice(&s.to_le_bytes());
        }
        out
    }

    /// Kills D19's failure mode: every `sound_play` decoded and resampled the
    /// effect again, so a repeated shot paid the decoder each time. The second
    /// play must share the first play's buffer, byte for byte.
    #[test]
    fn a_cached_effect_is_decoded_once() {
        let bytes = wav_mono16(22_050, &vec![1_200i16; 22_050]);
        let mut cache = DecodeCache::new();
        let first = cache.decode("Hit", &bytes).expect("the WAV decodes");
        let second = cache.decode("Hit", &bytes).expect("the cache answers");
        assert!(Arc::ptr_eq(&first, &second), "the hit shares the buffer");
        assert_eq!(cache.len(), 1);
        assert_eq!(first.len(), 44_100, "resampled to the device rate");

        // And the cached samples are exactly the uncached path's.
        let direct = decode(&bytes).expect("decode");
        let expected = resample(&direct.pcm, direct.sample_rate, STREAM_RATE);
        assert_eq!(first.as_ref(), expected.as_slice());
    }
}
