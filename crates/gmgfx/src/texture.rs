//! Sprites as drawable textures: the sub-image the runtime asks for, bytes
//! unmodified.

use gmdata::sprite::{Bitmap, PixelStorage, Sprite};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texture {
    pub width: u32,
    pub height: u32,
    /// How the frame's BGRA bytes are held (see `gmdata::sprite::PixelStorage`).
    /// Shared with the parsed sprite frame it came from, so building the
    /// texture map is a refcount bump instead of a full copy of every
    /// sub-image — and when the frame was recoded cropped/palette-indexed
    /// at load (or arrives as a lazy tree blob), the map holds that compact
    /// form rather than the full rectangle.
    pub storage: PixelStorage,
}

impl Texture {
    /// A raw BGRA texture over `pixels` (the test/bench shape).
    pub fn raw(width: u32, height: u32, pixels: std::sync::Arc<[u8]>) -> Self {
        Texture {
            width,
            height,
            storage: PixelStorage::Raw(pixels),
        }
    }

    /// The texture over a bitmap's storage (shared, never copied).
    pub fn from_bitmap(bitmap: &Bitmap) -> Self {
        Texture {
            width: bitmap.width,
            height: bitmap.height,
            storage: bitmap.storage.clone(),
        }
    }

    /// The exact BGRA bytes: `width * height * 4`. A lazy blob inflates (and
    /// recodes) on first touch; a compact frame expands into a full rect.
    pub fn pixels(&self) -> std::sync::Arc<[u8]> {
        gmdata::sprite::expand_pixels(self.width, self.height, &self.storage)
    }

    /// The storage with any lazy blob resolved, for the row-wise blitters.
    pub fn resolved_storage(&self) -> &PixelStorage {
        match &self.storage {
            PixelStorage::Lazy(l) => {
                // Resolve directly, NOT via `gmdata::sprite::resolve_storage`: that
                // helper also `get_or_init`s this same lock, so calling it from
                // inside this closure would deadlock (OnceLock re-entry). The
                // `expand_lazy` helper is the non-reentrant inflate+compact.
                let _ = l
                    .resolved
                    .get_or_init(|| gmdata::sprite::expand_lazy(self.width, self.height, l));
                l.resolved.get().unwrap_or(&self.storage)
            }
            other => other,
        }
    }

    /// Resident bytes of this texture's storage.
    pub fn resident_len(&self) -> usize {
        self.storage.resident_len()
    }
}

/// One sub-image of a sprite. A 0×0 sub-image is legal in this data and yields
/// an empty texture.
pub fn texture_from_sprite(sprite: &Sprite, index: usize) -> Option<Texture> {
    let frame = sprite.frames.get(index)?;
    Some(Texture::from_bitmap(frame))
}

/// Sprite frames by slot, indexed instead of tree-walked.
///
/// Sprite slots are dense small integers and the renderer looks one up per
/// draw op (hundreds per frame), so a `Vec` index is a bounds check and a
/// pointer where a `BTreeMap` walk compares a dozen keys. B5.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpriteTable {
    slots: Vec<Option<Vec<Texture>>>,
}

impl SpriteTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, slot: &i32) -> Option<&Vec<Texture>> {
        usize::try_from(*slot)
            .ok()
            .and_then(|slot| self.slots.get(slot))
            .and_then(|frames| frames.as_ref())
    }

    pub fn insert(&mut self, slot: i32, frames: Vec<Texture>) {
        let Ok(slot) = usize::try_from(slot) else {
            return;
        };
        if self.slots.len() <= slot {
            self.slots.resize_with(slot + 1, || None);
        }
        self.slots[slot] = Some(frames);
    }

    pub fn len(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_some()).count()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.iter().all(|slot| slot.is_none())
    }
}

impl From<std::collections::BTreeMap<i32, Vec<Texture>>> for SpriteTable {
    fn from(map: std::collections::BTreeMap<i32, Vec<Texture>>) -> Self {
        let mut table = SpriteTable::new();
        for (slot, frames) in map {
            table.insert(slot, frames);
        }
        table
    }
}

/// Background textures by slot, indexed for the same reason as
/// [`SpriteTable`]: tiles and background layers look one up per draw op.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BackgroundTable {
    slots: Vec<Option<Texture>>,
}

impl BackgroundTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get(&self, slot: &u32) -> Option<&Texture> {
        self.slots.get(*slot as usize).and_then(|tex| tex.as_ref())
    }

    pub fn insert(&mut self, slot: u32, texture: Texture) {
        let slot = slot as usize;
        if self.slots.len() <= slot {
            self.slots.resize_with(slot + 1, || None);
        }
        self.slots[slot] = Some(texture);
    }

    pub fn len(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_some()).count()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.iter().all(|slot| slot.is_none())
    }
}

impl From<std::collections::BTreeMap<u32, Texture>> for BackgroundTable {
    fn from(map: std::collections::BTreeMap<u32, Texture>) -> Self {
        let mut table = BackgroundTable::new();
        for (slot, texture) in map {
            table.insert(slot, texture);
        }
        table
    }
}

impl Texture {
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        if x >= self.width || y >= self.height {
            return [0, 0, 0, 0];
        }
        match self.resolved_storage() {
            PixelStorage::Compact(c) => c.pixel(x, y).unwrap_or([0, 0, 0, 0]),
            PixelStorage::Raw(p) => {
                let i = ((y * self.width + x) * 4) as usize;
                match p.get(i..i + 4) {
                    Some(c) => [c[0], c[1], c[2], c[3]],
                    None => [0, 0, 0, 0],
                }
            }
            PixelStorage::Lazy(_) => [0, 0, 0, 0],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gmdata::sprite::Bitmap;

    /// Kills C1's failure mode: `texture_from_sprite` used to clone the frame's
    /// bytes, so the parsed game and the texture map each held the whole sprite
    /// set (121.6 MB twice on the shipped data). The map must reference the
    /// frame's allocation, not a copy of it.
    #[test]
    fn a_texture_shares_the_sprite_frames_pixels() {
        let pixels: std::sync::Arc<[u8]> = vec![7u8; 8 * 8 * 4].into();
        let sprite = Sprite {
            name: "toy".into(),
            origin: (0, 0),
            frames: vec![Bitmap::raw(8, 8, std::sync::Arc::clone(&pixels))],
            transparent: false,
            masks: Vec::new(),
        };
        let texture = texture_from_sprite(&sprite, 0).expect("a frame");
        assert_eq!(
            texture.pixels(),
            sprite.frames[0].pixels(),
            "the texture expands to the frame's bytes"
        );
        assert_eq!(
            texture.resident_len(),
            pixels.len(),
            "the texture shares the frame's storage"
        );
        assert_eq!(
            std::sync::Arc::strong_count(&pixels),
            3,
            "frame, local and texture"
        );
    }

    /// Regression: `Texture::resolved_storage` used to call
    /// `gmdata::sprite::resolve_storage` from inside its own `get_or_init`
    /// on the same `OnceLock`, deadlocking on the first lazy (tree-loaded)
    /// texture the blitters touched — the window never appeared. This test
    /// hangs forever on that code; with the direct `expand_lazy` call it
    /// resolves to the inflated bytes.
    #[test]
    fn a_lazy_texture_resolves_without_deadlocking() {
        use gmdata::sprite::LazyPixels;
        use std::sync::{Arc, OnceLock};
        let raw: Vec<u8> = (0..4 * 4 * 4).map(|i| (i * 37 % 256) as u8).collect();
        let blob: Arc<[u8]> = miniz_oxide::deflate::compress_to_vec_zlib(&raw, 9).into();
        let tex = Texture {
            width: 4,
            height: 4,
            storage: PixelStorage::Lazy(Box::new(LazyPixels {
                blob,
                raw_len: raw.len(),
                resolved: Arc::new(OnceLock::new()),
            })),
        };
        let resolved = tex.resolved_storage();
        assert!(
            !matches!(resolved, PixelStorage::Lazy(_)),
            "resolved, not lazy"
        );
        assert_eq!(
            tex.pixels().as_ref(),
            raw.as_slice(),
            "inflates to the stored bytes"
        );
    }
}
