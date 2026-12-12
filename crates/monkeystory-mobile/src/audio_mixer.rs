//! The sample mixer used by the Android AAudio data callback.
//!
//! Extracted from the callback so the exact code that runs on a device is
//! exercised by host tests against the game's decoded sounds. The callback
//! still owns the device handle and the lock; this module only decides which
//! samples land in the output buffer.

/// One playing instance of a sound, at its position in its own sample buffer.
///
/// The buffer is shared: overlapping hits of one effect, and a replay of an
/// effect the cache already decoded, all read the same samples (D19).
#[derive(Debug, Clone, PartialEq)]
pub struct Voice {
    pub pcm: std::sync::Arc<[f32]>,
    pub pos: usize,
    pub looping: bool,
}

impl Voice {
    pub fn new(pcm: Vec<f32>, looping: bool) -> Self {
        Voice::from_shared(pcm.into(), looping)
    }

    /// A voice over samples another voice or the decode cache also plays.
    pub fn from_shared(pcm: std::sync::Arc<[f32]>, looping: bool) -> Self {
        Voice {
            pcm,
            pos: 0,
            looping,
        }
    }

    /// A finished one-shot voice is retired on the next callback. Looping
    /// voices stay for as long as the game keeps them playing.
    pub fn finished(&self) -> bool {
        !self.looping && self.pos >= self.pcm.len()
    }
}

/// Mix every voice into `out`, which must start zeroed. Returns once the
/// buffer has been clipped to the device's [-1, 1] range.
pub fn mix<'a>(voice_lists: impl IntoIterator<Item = &'a mut Vec<Voice>>, out: &mut [f32]) {
    for list in voice_lists {
        list.retain(|voice| !voice.finished());
        for voice in list.iter_mut() {
            if voice.pcm.is_empty() {
                continue;
            }
            let len = voice.pcm.len();
            for sample in out.iter_mut() {
                *sample += voice.pcm[voice.pos % len];
                voice.pos += 1;
                // A one-shot stops contributing when its last sample has been
                // emitted; the rest of the buffer stays available to the
                // other voices, which are mixed independently below.
                if voice.pos >= len && !voice.looping {
                    break;
                }
            }
        }
    }
    for sample in out.iter_mut() {
        *sample = sample.clamp(-1.0, 1.0);
    }
}
