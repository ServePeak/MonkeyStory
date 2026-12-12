//! The sound resources the data carries, and how the runner classifies them.
//!
//! Type 3 in the runner's slot array is music: the sample is written to a file and
//! handed to MCI. Everything else is an effect played from memory through
//! `sndPlaySound`.

use gmdata::sound::Sound;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Played by a file-oriented backend, as the runner drives MCI.
    Music,
    /// Played from bytes.
    Effect,
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub name: String,
    pub extension: String,
    pub kind: Kind,
    /// The encoded sample, shared rather than owned per play: rodio decodes
    /// straight out of a `Cursor<Arc<[u8]>>`, so starting an effect is a
    /// refcount bump instead of a copy of the whole sample. D12.
    pub bytes: std::sync::Arc<[u8]>,
}

/// The runner's limit on a music name: 127 bytes or more fails with
/// "Music file name too long for player."
const MAX_MUSIC_NAME: usize = 127;

#[derive(Debug, Clone, Default)]
pub struct Table {
    entries: BTreeMap<String, Entry>,
}

impl Table {
    pub fn from_sounds(sounds: &[Sound]) -> Self {
        let mut entries = BTreeMap::new();
        for s in sounds {
            // The runner treats the ".mp3" records as music; the WAVs are effects.
            let kind = if s.extension.eq_ignore_ascii_case(".mp3") {
                Kind::Music
            } else {
                Kind::Effect
            };
            entries.insert(
                s.name.clone(),
                Entry {
                    name: s.name.clone(),
                    extension: s.extension.clone(),
                    kind,
                    // Shared with the sound record (D12's Arc was copied here
                    // before): cloning the handle is a refcount bump, not
                    // another copy of every sample.
                    bytes: s.audio.clone().unwrap_or_default(),
                },
            );
        }
        Table { entries }
    }

    pub fn get(&self, name: &str) -> Option<&Entry> {
        self.entries.get(name)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Entry> {
        self.entries.values()
    }

    /// The runner's check: a music name of 127 bytes or more cannot be opened.
    pub fn name_too_long(name: &str) -> bool {
        name.len() >= MAX_MUSIC_NAME
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kills D12's failure mode: `Entry` owned its sample as a `Vec<u8>`, so
    /// every `sound_play` that cloned the entry copied the whole WAV (a
    /// machine-gun hit copied its sample per shot). A clone must share it.
    #[test]
    fn an_entry_shares_its_sample_when_cloned() {
        let entry = Entry {
            name: "Hit".into(),
            extension: ".wav".into(),
            kind: Kind::Effect,
            bytes: vec![0u8; 5_818].into(),
        };
        let clone = entry.clone();
        assert!(
            std::sync::Arc::ptr_eq(&entry.bytes, &clone.bytes),
            "the clone must reference the table's sample, not copy it"
        );
        assert_eq!(clone.bytes.len(), 5_818);
    }
}
