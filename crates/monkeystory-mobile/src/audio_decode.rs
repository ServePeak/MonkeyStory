//! Pure-Rust audio decoding shared by the Android AAudio backend.
//! Host tests exercise it against the game's own sound records.

use std::io::Cursor;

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
