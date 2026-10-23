//! Music extraction: write the sample out, hand the path to the backend, and
//! honour the runner's 127-byte name limit.

use crate::backend::Backend;
use crate::table::{Entry, Kind, Table};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The backend accepted the file.
    Playing { path: String },
    /// The backend refused it, as MCI does for the eleven non-music resources.
    Refused { path: String },
    /// The name is too long for the runner's player.
    NameTooLong,
    /// No such sound.
    Missing,
}

/// Write a sample out once and remember where. The runner extracts music on
/// play and keeps the file open through MCI; a port can cache the path.
#[derive(Debug, Default)]
pub struct MusicPlayer {
    paths: std::collections::BTreeMap<String, String>,
}

impl MusicPlayer {
    pub fn play(
        &mut self,
        table: &Table,
        backend: &mut dyn Backend,
        name: &str,
        looping: bool,
        dir: &std::path::Path,
    ) -> Outcome {
        if Table::name_too_long(name) {
            return Outcome::NameTooLong;
        }
        let Some(entry) = table.get(name) else {
            return Outcome::Missing;
        };
        if entry.kind != Kind::Music {
            // An effect asked to play as music still goes through the file path
            // in the runner; keeping that shape here is deliberate.
        }
        let path = match self.paths.get(name) {
            Some(p) => p.clone(),
            None => {
                let file = dir.join(format!("{}{}", entry.name, entry.extension));
                if std::fs::write(&file, &entry.bytes).is_err() {
                    return Outcome::Refused { path: file.display().to_string() };
                }
                let p = file.display().to_string();
                self.paths.insert(name.to_string(), p.clone());
                p
            }
        };
        if backend.play_music(name, &path, looping) {
            Outcome::Playing { path }
        } else {
            Outcome::Refused { path }
        }
    }

    pub fn extract<'a>(&'a self, entry: &'a Entry) -> &'a [u8] {
        &entry.bytes
    }
}
