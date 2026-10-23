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
    pub bytes: Vec<u8>,
}

/// The runner's limit on a music name: 127 bytes or more fails with
/// "Music file name too long for player."
pub const MAX_MUSIC_NAME: usize = 127;

#[derive(Debug, Clone, Default)]
pub struct Table {
    entries: BTreeMap<String, Entry>,
}

impl Table {
    pub fn from_sounds(sounds: &[Sound]) -> Self {
        let mut entries = BTreeMap::new();
        for s in sounds {
            // The runner treats the ".mp3" records as music; the WAVs are effects.
            let kind = if s.extension.eq_ignore_ascii_case(".mp3") { Kind::Music } else { Kind::Effect };
            entries.insert(
                s.name.clone(),
                Entry {
                    name: s.name.clone(),
                    extension: s.extension.clone(),
                    kind,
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
