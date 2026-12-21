//! Three independent local save slots and three independent Google Drive
//! `appDataFolder` cloud save slots (0.4.0).
//!
//! Modelled on HunterStory's slot bank and cloud-slot contract:
//! - Local slots live at `slot1.msav`, `slot2.msav`, `slot3.msav` in the
//!   persistent data directory (on wasm, the in-memory store mirrored to
//!   IndexedDB), with the active index stored in `monkeystory-active-slot.txt`.
//! - Legacy single-file saves migrate automatically into `slot1.msav` once
//!   (leaving the original file intact) when all three slots are empty.
//! - Cloud slots live in Drive's hidden `appDataFolder` as
//!   `monkeystory_cloud_slot_1.msav` .. `monkeystory_cloud_slot_3.msav`.
//!   If Cloud Slot 1 does not exist yet but a legacy `monkeystory.sav` is
//!   present, Cloud Slot 1 reads from it while leaving `write_ids[0] = None`
//!   so uploading creates the new slot file without mutating the legacy backup.

use crate::save::{file_mtime_ms, looks_like_save, read_bytes_at, write_bytes_at, SaveSummary};
use std::path::{Path, PathBuf};

/// Number of local save slots.
pub const SLOT_COUNT: usize = 3;
/// Canonical filenames for local slots `0..SLOT_COUNT`.
pub const LOCAL_SLOT_FILES: [&str; SLOT_COUNT] = ["slot1.msav", "slot2.msav", "slot3.msav"];
/// Persisted active local slot index (`"0"`, `"1"`, or `"2"`).
pub const ACTIVE_SLOT_FILE: &str = "monkeystory-active-slot.txt";

/// Number of independent Google Drive cloud save slots.
pub const CLOUD_SLOT_COUNT: usize = 3;
/// Canonical Drive `appDataFolder` filenames for cloud slots `0..CLOUD_SLOT_COUNT`.
pub const CLOUD_SLOT_NAMES: [&str; CLOUD_SLOT_COUNT] = [
    "monkeystory_cloud_slot_1.msav",
    "monkeystory_cloud_slot_2.msav",
    "monkeystory_cloud_slot_3.msav",
];
/// Legacy single-file Drive save name (read-only fallback on Cloud Slot 1).
pub const LEGACY_CLOUD_FILE: &str = "monkeystory.sav";

pub fn local_slot_filename(slot: u8) -> &'static str {
    LOCAL_SLOT_FILES
        .get(slot as usize)
        .copied()
        .unwrap_or(LOCAL_SLOT_FILES[0])
}

pub fn local_slot_path(dir: &Path, slot: u8) -> PathBuf {
    dir.join(local_slot_filename(slot))
}

pub fn cloud_slot_name(slot: u8) -> &'static str {
    CLOUD_SLOT_NAMES
        .get(slot as usize)
        .copied()
        .unwrap_or(CLOUD_SLOT_NAMES[0])
}

/// Active local slot index (`0..SLOT_COUNT`), defaulting to `0`.
pub fn active_slot(dir: &Path) -> u8 {
    let Ok(Some(bytes)) = read_bytes_at(&dir.join(ACTIVE_SLOT_FILE)) else {
        return 0;
    };
    let text = String::from_utf8_lossy(&bytes);
    match text.trim().parse::<u8>() {
        Ok(i) if (i as usize) < SLOT_COUNT => i,
        _ => 0,
    }
}

/// Persist the active local slot index (`0..SLOT_COUNT`).
pub fn set_active_slot(dir: &Path, slot: u8) {
    let clamped = if (slot as usize) < SLOT_COUNT {
        slot
    } else {
        0
    };
    let _ = write_bytes_at(&dir.join(ACTIVE_SLOT_FILE), clamped.to_string().as_bytes());
}

/// Read raw bytes from a local slot, returning `None` if absent or not a valid save.
pub fn read_local_slot(dir: &Path, slot: u8) -> Option<Vec<u8>> {
    if (slot as usize) >= SLOT_COUNT {
        return None;
    }
    let path = local_slot_path(dir, slot);
    let bytes = read_bytes_at(&path).ok()??;
    looks_like_save(&bytes).then_some(bytes)
}

/// Write raw save bytes into a local slot verbatim.
pub fn write_local_slot(dir: &Path, slot: u8, bytes: &[u8]) -> std::io::Result<()> {
    let clamped = if (slot as usize) < SLOT_COUNT {
        slot
    } else {
        0
    };
    write_bytes_at(&local_slot_path(dir, clamped), bytes)
}

/// Read display summaries for all three local slots (falling back to native file mtime).
pub fn read_local_summaries(dir: &Path) -> [Option<SaveSummary>; SLOT_COUNT] {
    std::array::from_fn(|i| {
        let path = local_slot_path(dir, i as u8);
        let bytes = read_bytes_at(&path).ok()??;
        let fallback_ms = file_mtime_ms(&path);
        SaveSummary::from_bytes(&bytes, fallback_ms)
    })
}

/// If all three local slots are empty, copy the newest legacy valid save in
/// `dir` into `slot1.msav` (leaving the original file untouched).
pub fn migrate_legacy_save_if_needed(dir: &Path) {
    let any_slot = (0..SLOT_COUNT).any(|i| read_local_slot(dir, i as u8).is_some());
    if any_slot {
        return;
    }
    #[cfg(target_arch = "wasm32")]
    {
        for (name, bytes) in crate::save::mem_snapshot() {
            let base = name.rsplit('/').next().unwrap_or(&name);
            if LOCAL_SLOT_FILES.contains(&base) || base == ACTIVE_SLOT_FILE {
                continue;
            }
            if looks_like_save(&bytes) {
                let _ = write_local_slot(dir, 0, &bytes);
                return;
            }
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let mut entries: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in rd.flatten() {
            let Ok(ft) = entry.file_type() else { continue };
            if !ft.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if LOCAL_SLOT_FILES.contains(&name.as_str()) || name == ACTIVE_SLOT_FILE {
                continue;
            }
            let Ok(mtime) = entry.metadata().and_then(|m| m.modified()) else {
                continue;
            };
            entries.push((mtime, entry.path()));
        }
        entries.sort_by_key(|e| std::cmp::Reverse(e.0));
        for (_, path) in entries {
            if let Ok(Some(bytes)) = read_bytes_at(&path) {
                if looks_like_save(&bytes) {
                    let _ = write_local_slot(dir, 0, &bytes);
                    return;
                }
            }
        }
    }
}

/// Resolved Google Drive file ids and timestamps for the 3 cloud slots.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DriveSlotFiles {
    pub read_ids: [Option<String>; CLOUD_SLOT_COUNT],
    pub write_ids: [Option<String>; CLOUD_SLOT_COUNT],
    pub modified_ms: [u64; CLOUD_SLOT_COUNT],
}

/// Resolve Drive `files.list` entries `(id, name, modified_ms)` into the 3
/// cloud slots, with read-only fallback on Cloud Slot 1 for `LEGACY_CLOUD_FILE`.
pub fn resolve_drive_slot_files(files: &[(String, String, u64)]) -> DriveSlotFiles {
    let mut out = DriveSlotFiles::default();
    let mut legacy: Option<(String, u64)> = None;
    for (id, name, modified_ms) in files {
        if id.is_empty() {
            continue;
        }
        if name == LEGACY_CLOUD_FILE {
            legacy = Some((id.clone(), *modified_ms));
            continue;
        }
        for (i, slot_name) in CLOUD_SLOT_NAMES.iter().enumerate() {
            if name == slot_name {
                out.read_ids[i] = Some(id.clone());
                out.write_ids[i] = Some(id.clone());
                out.modified_ms[i] = *modified_ms;
            }
        }
    }
    if out.read_ids[0].is_none() {
        if let Some((id, ms)) = legacy {
            out.read_ids[0] = Some(id);
            out.modified_ms[0] = ms;
        }
    }
    out
}

/// Fetched cloud slot payloads, display summaries, and write targets.
#[derive(Clone, Debug, Default)]
pub struct CloudSlotBank {
    pub bytes: [Option<Vec<u8>>; CLOUD_SLOT_COUNT],
    pub summaries: [Option<SaveSummary>; CLOUD_SLOT_COUNT],
    pub write_ids: [Option<String>; CLOUD_SLOT_COUNT],
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::{to_bytes, Save};

    fn test_save(lives: f64, room: i32) -> Vec<u8> {
        to_bytes(&Save {
            room,
            lives,
            ..Save::default()
        })
    }

    #[test]
    fn local_slots_read_write_and_active_roundtrip() {
        let dir = std::env::temp_dir().join(format!("ms-slots-rt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        assert_eq!(active_slot(&dir), 0);
        set_active_slot(&dir, 2);
        assert_eq!(active_slot(&dir), 2);
        set_active_slot(&dir, 99);
        assert_eq!(active_slot(&dir), 0);

        let s0 = test_save(12.0, 3);
        let s2 = test_save(55.0, 7);
        write_local_slot(&dir, 0, &s0).unwrap();
        write_local_slot(&dir, 2, &s2).unwrap();

        assert_eq!(read_local_slot(&dir, 0).as_deref(), Some(s0.as_slice()));
        assert_eq!(read_local_slot(&dir, 1), None);
        assert_eq!(read_local_slot(&dir, 2).as_deref(), Some(s2.as_slice()));

        let sums = read_local_summaries(&dir);
        assert_eq!(sums[0].as_ref().map(|s| s.level), Some(12));
        assert!(sums[1].is_none());
        assert_eq!(sums[2].as_ref().map(|s| s.level), Some(55));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn migrate_legacy_copies_into_slot1_only_when_empty() {
        let dir = std::env::temp_dir().join(format!("ms-slots-mig-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let legacy = test_save(30.0, 2);
        std::fs::write(dir.join("hero.msav"), &legacy).unwrap();
        migrate_legacy_save_if_needed(&dir);
        assert_eq!(read_local_slot(&dir, 0).as_deref(), Some(legacy.as_slice()));
        assert!(dir.join("hero.msav").is_file(), "original file kept intact");

        // Writing a newer legacy file must not overwrite an existing slot.
        let newer_legacy = test_save(99.0, 4);
        std::fs::write(dir.join("other.msav"), &newer_legacy).unwrap();
        migrate_legacy_save_if_needed(&dir);
        assert_eq!(read_local_slot(&dir, 0).as_deref(), Some(legacy.as_slice()));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn resolve_drive_slot_files_handles_legacy_fallback_and_override() {
        let legacy_only = vec![
            ("leg".into(), LEGACY_CLOUD_FILE.into(), 1000),
            ("s3".into(), CLOUD_SLOT_NAMES[2].into(), 3000),
        ];
        let r1 = resolve_drive_slot_files(&legacy_only);
        assert_eq!(r1.read_ids[0].as_deref(), Some("leg"));
        assert_eq!(r1.write_ids[0], None);
        assert_eq!(r1.modified_ms[0], 1000);
        assert_eq!(r1.read_ids[1], None);
        assert_eq!(r1.write_ids[1], None);
        assert_eq!(r1.read_ids[2].as_deref(), Some("s3"));
        assert_eq!(r1.write_ids[2].as_deref(), Some("s3"));
        assert_eq!(r1.modified_ms[2], 3000);

        let all = vec![
            ("leg".into(), LEGACY_CLOUD_FILE.into(), 1000),
            ("s1".into(), CLOUD_SLOT_NAMES[0].into(), 2000),
            ("s2".into(), CLOUD_SLOT_NAMES[1].into(), 2500),
            ("s3".into(), CLOUD_SLOT_NAMES[2].into(), 3000),
        ];
        let r2 = resolve_drive_slot_files(&all);
        assert_eq!(r2.read_ids[0].as_deref(), Some("s1"));
        assert_eq!(r2.write_ids[0].as_deref(), Some("s1"));
        assert_eq!(r2.modified_ms[0], 2000);
        assert_eq!(r2.read_ids[1].as_deref(), Some("s2"));
        assert_eq!(r2.write_ids[1].as_deref(), Some("s2"));
        assert_eq!(r2.read_ids[2].as_deref(), Some("s3"));
        assert_eq!(r2.write_ids[2].as_deref(), Some("s3"));
    }
}
