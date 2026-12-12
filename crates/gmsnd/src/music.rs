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
        // The cache remembers where the sample was written, not that it is
        // still there: a cleaned cache directory used to leave every later
        // play of that track failing with no attempt to re-extract it.
        // Wasm has no filesystem: the backend resolves the track by name
        // from its own byte map (see monkeystory-web audio), so no file is
        // written and the "path" the backend sees is the track name.
        #[cfg(target_arch = "wasm32")]
        {
            let _ = dir;
            return if backend.play_music(name, name, looping) {
                Outcome::Playing {
                    path: name.to_string(),
                }
            } else {
                Outcome::Refused {
                    path: name.to_string(),
                }
            };
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            let cached = self
                .paths
                .get(name)
                .filter(|p| std::path::Path::new(p).is_file())
                .cloned();
            let path = match cached {
                Some(p) => p,
                None => {
                    if std::fs::create_dir_all(dir).is_err() {
                        return Outcome::Refused {
                            path: dir.display().to_string(),
                        };
                    }
                    let file = dir.join(format!("{}{}", entry.name, entry.extension));
                    if std::fs::write(&file, &entry.bytes).is_err() {
                        return Outcome::Refused {
                            path: file.display().to_string(),
                        };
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
    }

    pub fn extract<'a>(&'a self, entry: &'a Entry) -> &'a [u8] {
        entry.bytes.as_ref()
    }
}
