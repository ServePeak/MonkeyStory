//! Sprite records: frames, their 32-bit bitmaps, and the collision masks.
//!
//! Read order from the decompiled loaders: `FUN_004a6000` (sprite),
//! `FUN_00488708` (bitmap), `FUN_0048a38c` (mask). File order:
//!
//! ```text
//! version 800, origin_x, origin_y, subimage_count
//! subimage_count × bitmap: version 800, width, height, blob(len+bytes) if area > 0
//! transparent_flag (one byte)
//! if subimage_count > 0: (1 if transparent_flag == 0 else subimage_count) × mask
//! mask: version 800, width, height, left, right, bottom, top, width*height bytes
//! ```
//!
//! The bitmap holds `width * height * 4` bytes; the mask one byte per pixel.
//! Neither format's colour order is settled here, so both stay raw.

use crate::container::Error;
use crate::stream::{latin1, need, u32_at, Decoded};
use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

/// The sprite record version this reader implements.
pub const SPRITE_VERSION: u32 = 800;

/// How a bitmap's bytes are held in RAM. Every variant expands back to
/// exactly the bytes the data stores (the `pixels()` method), so the
/// extraction stays lossless; the variants differ only in how many bytes
/// they pin while resident.
///
/// - `Raw`: the stored bytes themselves, shared (`Arc`) rather than copied:
///   the runtime's texture map holds the same allocation a sprite's frames
///   do, and duplicating them made the whole sprite set exist twice
///   (121.6 MB in MonkeyStory's data).
/// - `Compact`: a strictly-lossless recoding of an RGBA frame — all-zero
///   border pixels cropped (interior transparent pixels with non-zero RGB
///   survive: additive blending can read them, so they are data), and the
///   cropped rect either kept as RGBA or palette-indexed at 8 bits/pixel
///   when it has at most 256 exact RGBA colours. Sprite frames in the
///   shipped data go from 89.6 MB raw to ~43.6 MB compact (modelled by
///   `crates/mkboot/examples/strict_probe.rs`; `resident_probe` prints the
///   live distinct sums). The recoding is deterministic, so loader dedup
///   shares one `CompactPixels` between byte-identical frames — the
///   `Arc` inside is the shared identity.
/// - `Lazy`: a zlib blob that has not been inflated yet (the extracted
///   gamedata tree). Only the compressed bytes are resident until the
///   pixels are first touched, when the blob inflates straight into its
///   `Compact` form (or `Raw` if that is smaller). Frames no room ever
///   draws never inflate at all.
///
/// Font atlases are coverage bytes (1 byte/pixel), not RGBA, so they stay
/// `Raw` and their `pixels` slice is the coverage, exactly as before.
#[derive(Debug, Clone)]
pub enum PixelStorage {
    Raw(Arc<[u8]>),
    /// Deterministic recoding of one distinct payload; shared (`Arc`)
    /// between byte-identical frames by the loader caches, so duplicates
    /// pin one copy, not one per frame.
    Compact(SharedCompact),
    Lazy(Box<LazyPixels>),
}

/// A cropped, optionally palette-indexed RGBA frame. `origin` is where the
/// kept rect sits inside the full `width` x `height` frame (the crop
/// offset); pixels outside it are all-zero by construction.
#[derive(Debug)]
pub struct CompactPixels {
    pub origin: (u32, u32),
    pub width: u32,
    pub height: u32,
    /// `None` = RGBA rows (`width * height * 4` bytes); `Some` = an 8-bit
    /// index per pixel into `palette` (RGBA, four bytes per entry).
    /// Shared between byte-identical frames by the loader caches.
    pub indices: Arc<[u8]>,
    pub palette: Option<Arc<[u8]>>,
}

/// A shared compact recoding. Loader dedup keys identical raw payloads
/// once, so every duplicate frame points at the same `CompactPixels`.
pub type SharedCompact = Arc<CompactPixels>;

impl Clone for CompactPixels {
    fn clone(&self) -> Self {
        // Indices/palette are `Arc`s already, so this stays a shallow copy
        // of the allocation handles; loader caches share via `Arc` instead.
        CompactPixels {
            origin: self.origin,
            width: self.width,
            height: self.height,
            indices: Arc::clone(&self.indices),
            palette: self.palette.clone(),
        }
    }
}

/// A not-yet-inflated zlib blob plus everything needed to turn it into a
/// `CompactPixels` on first touch. Shared through an `Arc` so duplicate
/// frames inflate once.
#[derive(Debug, Clone)]
pub struct LazyPixels {
    /// The zlib-compressed stored bytes.
    pub blob: Arc<[u8]>,
    /// The inflated byte length, checked on resolve.
    pub raw_len: usize,
    pub resolved: Arc<OnceLock<PixelStorage>>,
}

impl PixelStorage {
    /// Resident bytes of this storage (for audits and tests): the raw
    /// allocation, the compact form's, or the still-compressed blob's.
    pub fn resident_len(&self) -> usize {
        match self {
            PixelStorage::Raw(p) => p.len(),
            PixelStorage::Compact(c) => c.indices.len() + c.palette.as_ref().map_or(0, |p| p.len()),
            PixelStorage::Lazy(l) => match l.resolved.get() {
                Some(s) => s.resident_len(),
                None => l.blob.len(),
            },
        }
    }

    /// A stable identity for sharing/dedup audits: the shared allocation's
    /// address (lazy blobs that were interned by content share one).
    pub fn identity(&self) -> usize {
        match self {
            PixelStorage::Raw(p) => Arc::as_ptr(p) as *const u8 as usize,
            // The shared allocation itself: duplicates recoded by the
            // loader caches hold the same `Arc`, so this is the true
            // distinct-payload identity for the compact form.
            PixelStorage::Compact(c) => Arc::as_ptr(c) as *const CompactPixels as usize,
            PixelStorage::Lazy(l) => Arc::as_ptr(&l.blob) as *const u8 as usize,
        }
    }
}

/// Recode an RGBA frame (exactly `width * height * 4` bytes) into its
/// smallest strictly-lossless form: crop all-zero borders, then palette
/// when the cropped rect has at most 256 exact colours. Returns `Raw`
/// unchanged when the frame is not a well-formed RGBA buffer or when
/// recoding would not shrink it.
pub fn compact_rgba(width: u32, height: u32, pixels: Arc<[u8]>) -> PixelStorage {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 || pixels.len() != w.saturating_mul(h).saturating_mul(4) {
        return PixelStorage::Raw(pixels);
    }
    // The bbox of pixels that are not all-zero. Dropping a merely
    // transparent pixel (alpha 0, RGB != 0) would change the bytes an
    // additive blend reads, so the crop rule is stricter than alpha.
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0usize, 0usize);
    let mut any = false;
    for y in 0..h {
        let row = &pixels[y * w * 4..(y + 1) * w * 4];
        for (x, c) in row.chunks_exact(4).enumerate() {
            if c != [0, 0, 0, 0] {
                any = true;
                if x < x0 {
                    x0 = x;
                }
                if x > x1 {
                    x1 = x;
                }
                if y < y0 {
                    y0 = y;
                }
                if y > y1 {
                    y1 = y;
                }
            }
        }
    }
    if !any {
        // An all-zero frame is one palette entry deep.
        return PixelStorage::Compact(Arc::new(CompactPixels {
            origin: (0, 0),
            width: 1,
            height: 1,
            indices: Arc::from(&[0u8][..]),
            palette: Some(Arc::from(&[0, 0, 0, 0][..])),
        }));
    }
    let cw = x1 - x0 + 1;
    let ch = y1 - y0 + 1;
    let cropped_len = cw.saturating_mul(ch).saturating_mul(4);
    // Copy the cropped rect once; palette-index it in the same pass when it
    // proves small enough, else keep the RGBA copy.
    let mut palette: Vec<[u8; 4]> = Vec::new();
    let mut index_of: HashMap<u32, u8> = HashMap::new();
    let mut indices: Vec<u8> = Vec::with_capacity(cw * ch);
    let mut rgba: Vec<u8> = Vec::with_capacity(cropped_len);
    let mut palette_ok = true;
    for y in y0..=y1 {
        for x in x0..=x1 {
            let c = &pixels[(y * w + x) * 4..(y * w + x) * 4 + 4];
            rgba.extend_from_slice(c);
            if palette_ok {
                let key = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
                match index_of.get(&key) {
                    Some(&i) => indices.push(i),
                    None if palette.len() < 256 => {
                        let i = palette.len() as u8;
                        palette.push([c[0], c[1], c[2], c[3]]);
                        index_of.insert(key, i);
                        indices.push(i);
                    }
                    None => {
                        palette_ok = false;
                    }
                }
            }
        }
    }
    let origin = (x0 as u32, y0 as u32);
    let (cw32, ch32) = (cw as u32, ch as u32);
    if palette_ok {
        let pal_len = palette.len() * 4;
        if cw * ch + pal_len + 64 < pixels.len() {
            let mut pal = Vec::with_capacity(pal_len);
            for e in &palette {
                pal.extend_from_slice(e);
            }
            return PixelStorage::Compact(Arc::new(CompactPixels {
                origin,
                width: cw32,
                height: ch32,
                indices: indices.into(),
                palette: Some(pal.into()),
            }));
        }
    }
    if cropped_len + 64 < pixels.len() {
        return PixelStorage::Compact(Arc::new(CompactPixels {
            origin,
            width: cw32,
            height: ch32,
            indices: rgba.into(),
            palette: None,
        }));
    }
    PixelStorage::Raw(pixels)
}

/// Expand a storage back to the exact stored bytes: `width * height * 4`
/// for RGBA frames, the coverage slice for font atlases. A `Lazy` blob
/// inflates (and recodes to `Compact`) on this first touch.
pub fn expand_pixels(width: u32, height: u32, storage: &PixelStorage) -> Arc<[u8]> {
    match storage {
        PixelStorage::Raw(p) => Arc::clone(p),
        PixelStorage::Compact(c) => expand_compact(width, height, c),
        PixelStorage::Lazy(l) => {
            let resolved = l.resolved.get_or_init(|| resolve_lazy(width, height, l));
            match resolved {
                PixelStorage::Raw(p) => Arc::clone(p),
                PixelStorage::Compact(c) => expand_compact(width, height, c),
                // resolve_lazy never yields Lazy, but stay total if it changes.
                PixelStorage::Lazy(_) => Arc::from(&[][..]),
            }
        }
    }
}

fn expand_compact(width: u32, height: u32, c: &CompactPixels) -> Arc<[u8]> {
    let (w, h) = (width as usize, height as usize);
    let mut out = vec![0u8; w.saturating_mul(h).saturating_mul(4)];
    let (ox, oy) = (c.origin.0 as usize, c.origin.1 as usize);
    let (cw, ch) = (c.width as usize, c.height as usize);
    match &c.palette {
        None => {
            for row in 0..ch {
                let src = row * cw * 4;
                let dst = ((oy + row) * w + ox) * 4;
                let n = (cw * 4).min(c.indices.len().saturating_sub(src));
                if dst + n <= out.len() && src + n <= c.indices.len() {
                    out[dst..dst + n].copy_from_slice(&c.indices[src..src + n]);
                }
            }
        }
        Some(pal) => {
            for row in 0..ch {
                for col in 0..cw {
                    let i = row * cw + col;
                    let Some(&idx) = c.indices.get(i) else {
                        continue;
                    };
                    let p = idx as usize * 4;
                    if p + 4 > pal.len() {
                        continue;
                    }
                    let dst = ((oy + row) * w + (ox + col)) * 4;
                    if dst + 4 <= out.len() {
                        out[dst..dst + 4].copy_from_slice(&pal[p..p + 4]);
                    }
                }
            }
        }
    }
    out.into()
}

/// Inflate + recode one lazy blob. The non-reentrant core: it never
/// touches the blob's own `OnceLock`, so it is safe to call from inside
/// another `get_or_init` on that lock. (Calling `resolve_storage` there
/// deadlocks — it `get_or_init`s the same lock.)
pub fn expand_lazy(width: u32, height: u32, l: &LazyPixels) -> PixelStorage {
    let raw = crate::inflate::decompress(&l.blob).unwrap_or_default();
    if raw.len() != l.raw_len {
        // A corrupt blob expands to nothing rather than panicking the draw
        // loop; the tree loader validates lengths at first touch in tests.
        return PixelStorage::Raw(Arc::from(&[][..]));
    }
    compact_rgba(width, height, raw.into())
}

fn resolve_lazy(width: u32, height: u32, l: &LazyPixels) -> PixelStorage {
    expand_lazy(width, height, l)
}

/// Resolve a `Lazy` storage to its `Compact`/`Raw` form (no-op clone for
/// the other variants). `Texture` resolves through this so the GPU-parity
/// and CPU paths share one inflate+compact implementation.
pub fn resolve_storage(width: u32, height: u32, storage: &PixelStorage) -> PixelStorage {
    match storage {
        PixelStorage::Lazy(l) => {
            let _ = l.resolved.get_or_init(|| resolve_lazy(width, height, l));
            l.resolved
                .get()
                .cloned()
                .unwrap_or_else(|| PixelStorage::Raw(Arc::from(&[][..])))
        }
        other => other.clone(),
    }
}

impl PartialEq for PixelStorage {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (PixelStorage::Raw(a), PixelStorage::Raw(b)) => a == b,
            (PixelStorage::Compact(a), PixelStorage::Compact(b)) => a == b,
            (PixelStorage::Lazy(a), PixelStorage::Lazy(b)) => {
                a.blob == b.blob && a.raw_len == b.raw_len
            }
            _ => false,
        }
    }
}
impl Eq for PixelStorage {}

impl PartialEq for LazyPixels {
    fn eq(&self, other: &Self) -> bool {
        self.blob == other.blob && self.raw_len == other.raw_len
    }
}
impl Eq for LazyPixels {}

impl PartialEq for CompactPixels {
    fn eq(&self, other: &Self) -> bool {
        self.origin == other.origin
            && self.width == other.width
            && self.height == other.height
            && self.indices == other.indices
            && self.palette == other.palette
    }
}
impl Eq for CompactPixels {}

/// The pixel accessor one frame: palette index or RGBA quad at `x, y`
/// inside the cropped rect, or `None` for an all-zero/crop-outside pixel.
/// Used by the blitters to avoid materialising the full frame per draw.
impl CompactPixels {
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        let lx = x.checked_sub(self.origin.0)?;
        let ly = y.checked_sub(self.origin.1)?;
        if lx >= self.width || ly >= self.height {
            return None;
        }
        let i = ly as usize * self.width as usize + lx as usize;
        match &self.palette {
            None => {
                let at = i * 4;
                let c = self.indices.get(at..at + 4)?;
                Some([c[0], c[1], c[2], c[3]])
            }
            Some(pal) => {
                let idx = *self.indices.get(i)? as usize * 4;
                let c = pal.get(idx..idx + 4)?;
                Some([c[0], c[1], c[2], c[3]])
            }
        }
    }

    /// The cropped RGBA row `row` (0-based from the crop top), palette
    /// expanded. Returns `None` past the last row.
    pub fn row_rgba(&self, row: usize) -> Option<Vec<u8>> {
        if row >= self.height as usize {
            return None;
        }
        let cw = self.width as usize;
        match &self.palette {
            None => {
                let at = row * cw * 4;
                Some(self.indices.get(at..at + cw * 4)?.to_vec())
            }
            Some(pal) => {
                let mut out = Vec::with_capacity(cw * 4);
                for col in 0..cw {
                    let idx = *self.indices.get(row * cw + col)? as usize * 4;
                    let c = pal.get(idx..idx + 4)?;
                    out.extend_from_slice(c);
                }
                Some(out)
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    /// How the stored bytes are held (see [`PixelStorage`]).
    pub storage: PixelStorage,
}

impl Bitmap {
    /// A raw bitmap over `pixels` (the decoders' shape, and the font
    /// atlas shape): `width * height * (4 for RGBA, 1 for coverage)` bytes
    /// as stored.
    pub fn raw(width: u32, height: u32, pixels: Arc<[u8]>) -> Self {
        Bitmap {
            width,
            height,
            storage: PixelStorage::Raw(pixels),
        }
    }

    /// The exact stored bytes: `width * height * 4` for RGBA frames, the
    /// coverage slice for font atlases. This is the old `pixels` field as a
    /// method; a lazy blob inflates (and recodes) on first touch.
    pub fn pixels(&self) -> Arc<[u8]> {
        expand_pixels(self.width, self.height, &self.storage)
    }

    /// The storage with any lazy blob resolved (`Compact`/`Raw` pass
    /// through). Used by the blitters, which iterate rows directly.
    pub fn resolved_storage(&self) -> &PixelStorage {
        match &self.storage {
            PixelStorage::Lazy(l) => {
                let _ = l
                    .resolved
                    .get_or_init(|| resolve_lazy(self.width, self.height, l));
                l.resolved.get().unwrap_or(&self.storage)
            }
            other => other,
        }
    }

    /// Resident bytes of this bitmap's storage.
    pub fn resident_len(&self) -> usize {
        self.storage.resident_len()
    }

    /// Drop the pixel payload, keeping dimensions (the `shed_payloads`
    /// shape): the decoded bytes stay with whoever else shares the
    /// allocation (the texture table).
    pub fn shed(&mut self) {
        self.storage = PixelStorage::Raw(Arc::from(&[][..]));
    }

    /// One pixel in full-frame coordinates, `[0,0,0,0]` outside the stored
    /// rect or the frame. For `Raw` RGBA storage this is the neighbour the
    /// old `pixels[..]` indexing read; for a font atlas the raw slice is
    /// not RGBA and callers read it through [`Self::pixels`] as before.
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        match self.resolved_storage() {
            PixelStorage::Compact(c) => c.pixel(x, y).unwrap_or([0, 0, 0, 0]),
            PixelStorage::Raw(p) => {
                if x >= self.width || y >= self.height {
                    return [0, 0, 0, 0];
                }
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

#[derive(Debug, Clone)]
pub struct Mask {
    pub width: u32,
    pub height: u32,
    /// The class fields +0x10, +0x18, +0x1c and +0x14: left, right, bottom,
    /// top. The collision note has the bounding box as left/top/right/bottom
    /// at those four offsets.
    /// The four edges are the runner's Integers (a mask bbox may extend
    /// past the sprite, so negative is legal); the 907 records carry none
    /// negative today, but the port reads them signed for parity
    /// (docs/decode-parity.md).
    pub left: i32,
    pub right: i32,
    pub bottom: i32,
    pub top: i32,
    /// One bit per pixel (C7). The loader reads each pixel as a four-byte
    /// dword through `FUN_004813b8` (which returns `0 < value`) and keeps only
    /// that boolean, so collision only ever asks "is this pixel solid".
    ///
    /// Shared: every world's `SpriteInfo` copies this handle rather than the
    /// mask bytes, so a room change no longer clones every sprite's masks
    /// (measured 1.25 MB and 2.8 ms for a 300-mask sprite).
    pub pixels: MaskPixels,
}

/// Packed collision mask: one bit per pixel, shared between the sprite record
/// and every world that draws it.
#[derive(Debug, Clone, Default)]
pub struct MaskPixels {
    words: std::sync::Arc<[u64]>,
    /// Number of pixels (bits) in the grid, so callers can still check the
    /// width × height invariant they used to read from `Vec::len`.
    bits: usize,
}

impl MaskPixels {
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let mut words = vec![0u64; (bytes.len() + 63) / 64];
        for (i, &b) in bytes.iter().enumerate() {
            if b != 0 {
                words[i >> 6] |= 1u64 << (i & 63);
            }
        }
        MaskPixels {
            words: words.into(),
            bits: bytes.len(),
        }
    }

    /// The unpacked pixel count (the old `pixels.len()`).
    pub fn len(&self) -> usize {
        self.bits
    }

    pub fn is_empty(&self) -> bool {
        self.bits == 0
    }

    /// Rebuild from the packed form [`Self::packed_bytes`] produces: byte
    /// `i >> 3`, bit `i & 7`, for pixel `i` (little-endian words). Used by
    /// the extracted gamedata tree, which stores masks at one bit per pixel
    /// instead of the runner stream's four bytes per pixel.
    pub fn from_packed(packed: &[u8], bits: usize) -> Self {
        let mut words = vec![0u64; (bits + 63) / 64];
        for (i, w) in words.iter_mut().enumerate() {
            let at = i * 8;
            if at >= packed.len() {
                break;
            }
            let mut buf = [0u8; 8];
            let take = (packed.len() - at).min(8);
            buf[..take].copy_from_slice(&packed[at..at + take]);
            *w = u64::from_le_bytes(buf);
        }
        MaskPixels {
            words: words.into(),
            bits,
        }
    }

    /// The packed form: one bit per pixel, little-endian word order.
    pub fn packed_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.words.len() * 8);
        for w in self.words.iter() {
            out.extend_from_slice(&w.to_le_bytes());
        }
        out.truncate((self.bits + 7) / 8);
        out
    }

    /// Whether the pixel at `index` is solid. Out of range reads false, like
    /// the bounds-checked indexing it replaces.
    pub fn has(&self, index: usize) -> bool {
        index < self.bits && (self.words[index >> 6] >> (index & 63)) & 1 != 0
    }

    /// Whether ranges of `len` bits starting at `a_base` in this mask and
    /// `b_base` in `other` share any solid pixel — the word-parallel form
    /// of the per-pixel `has(a) && has(b)` scan. Extracting 64-bit chunks
    /// at arbitrary bit offsets (the flat stream is row-major with no
    /// per-row padding) keeps bit k of each chunk aligned with bit k of
    /// the other, so the AND is meaningful at any relative shift. Bits
    /// past `bits` read as zero (the trailing word is zero-filled),
    /// matching `has`.
    pub fn overlaps_bits(
        &self,
        a_base: usize,
        other: &MaskPixels,
        b_base: usize,
        len: usize,
    ) -> bool {
        fn word_at(words: &[u64], pos: usize) -> u64 {
            let idx = pos >> 6;
            let off = pos & 63;
            let lo = words.get(idx).copied().unwrap_or(0);
            if off == 0 {
                lo
            } else {
                let hi = words.get(idx + 1).copied().unwrap_or(0);
                (lo >> off) | (hi << (64 - off))
            }
        }
        let mut done = 0usize;
        while done < len {
            let take = (len - done).min(64);
            let mask = if take == 64 {
                u64::MAX
            } else {
                (1u64 << take) - 1
            };
            let wa = word_at(&self.words, a_base + done);
            let wb = word_at(&other.words, b_base + done);
            if wa & wb & mask != 0 {
                return true;
            }
            done += take;
        }
        false
    }
}

impl From<Vec<u8>> for MaskPixels {
    fn from(bytes: Vec<u8>) -> Self {
        Self::from_bytes(&bytes)
    }
}

#[derive(Debug, Clone)]
pub struct Sprite {
    pub name: String,
    /// The runner's Integers: one of the 907 sprites (Monkeyattack's
    /// family) carries a negative origin.
    pub origin: (i32, i32),
    pub frames: Vec<Bitmap>,
    /// `false` means one mask for all frames; `true` means one per frame.
    pub transparent: bool,
    pub masks: Vec<Mask>,
}

pub(crate) fn read_bitmap(p: &[u8], at: &mut usize) -> Result<Bitmap, Error> {
    need(p, *at, 4)?;
    let version = u32_at(p, *at);
    *at += 4;
    if version != SPRITE_VERSION {
        return Err(Error::BadVersion("bitmap", version));
    }
    need(p, *at, 8)?;
    let width = u32_at(p, *at);
    let height = u32_at(p, *at + 4);
    *at += 8;
    let mut pixels = Vec::new();
    let area = width as u64 * height as u64;
    if area > 0 {
        need(p, *at, 4)?;
        let len = u32_at(p, *at) as usize;
        *at += 4;
        need(p, *at, len)?;
        pixels.extend_from_slice(&p[*at..*at + len]);
        *at += len;
    }
    Ok(Bitmap::raw(width, height, pixels.into()))
}

pub(crate) fn read_mask(p: &[u8], at: &mut usize) -> Result<Mask, Error> {
    need(p, *at, 4)?;
    let version = u32_at(p, *at);
    *at += 4;
    if version != SPRITE_VERSION {
        return Err(Error::BadVersion("mask", version));
    }
    need(p, *at, 24)?;
    let width = u32_at(p, *at);
    let height = u32_at(p, *at + 4);
    // The four bbox edges are the runner's Integers (docs/decode-parity.md).
    let left = u32_at(p, *at + 8) as i32;
    let right = u32_at(p, *at + 12) as i32;
    let bottom = u32_at(p, *at + 16) as i32;
    let top = u32_at(p, *at + 20) as i32;
    *at += 24;
    let n = width as u64 * height as u64;
    let bytes = n.saturating_mul(4);
    if bytes > usize::MAX as u64 {
        return Err(Error::Length(bytes as usize, p.len()));
    }
    need(p, *at, bytes as usize)?;
    let pixels: Vec<u8> = p[*at..*at + bytes as usize]
        .chunks_exact(4)
        .map(|c| (u32::from_le_bytes([c[0], c[1], c[2], c[3]]) != 0) as u8)
        .collect();
    *at += bytes as usize;
    Ok(Mask {
        width,
        height,
        left,
        right,
        bottom,
        top,
        pixels: MaskPixels::from_bytes(&pixels),
    })
}

/// Read a named record as a sprite, requiring the whole payload to be consumed.
pub fn read(decoded: &Decoded) -> Result<Sprite, Error> {
    let name = decoded.name.as_ref().ok_or(Error::MissingName("sprite"))?;
    let p = &decoded.payload;
    need(p, 0, 16)?;
    let version = u32_at(p, 0);
    if version != SPRITE_VERSION {
        return Err(Error::BadVersion("sprite", version));
    }
    // The origins are the runner's Integers (one of the 907 records is
    // negative); sign-extend rather than reinterpreting.
    let origin = (u32_at(p, 4) as i32, u32_at(p, 8) as i32);
    let count = u32_at(p, 12) as usize;
    let mut at = 16;
    if count > 1_000_000 {
        return Err(Error::Length(count, p.len()));
    }
    let mut frames = Vec::with_capacity(count.min(256));
    for _ in 0..count {
        frames.push(read_bitmap(p, &mut at)?);
    }
    // FUN_004813b8 reads four bytes and returns `0 < value`; the class keeps
    // the result in a one-byte field, but the stream is four bytes wide.
    need(p, at, 4)?;
    let transparent = u32_at(p, at) != 0;
    at += 4;
    let mut masks = Vec::new();
    if count > 0 {
        let masks_wanted = if transparent { count } else { 1 };
        for _ in 0..masks_wanted {
            masks.push(read_mask(p, &mut at)?);
        }
    }
    if at != p.len() {
        return Err(Error::Length(p.len(), at));
    }
    Ok(Sprite {
        name: latin1(name),
        origin,
        frames,
        transparent,
        masks,
    })
}

#[cfg(test)]
mod overlap_tests {
    use super::*;

    fn mask(w: usize, h: usize, seed: u64) -> MaskPixels {
        // byte-per-pixel alpha>0 source, as from_bytes expects
        let mut s = seed;
        let mut rnd = move || {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            s
        };
        let bytes: Vec<u8> = (0..w * h)
            .map(|_| if rnd() % 3 == 0 { 255 } else { 0 })
            .collect();
        MaskPixels::from_bytes(&bytes)
    }

    #[test]
    fn overlaps_bits_matches_the_scalar_scan() {
        // widths exercise every word-alignment phase; offsets are arbitrary
        // flat-stream positions, including mid-word and cross-row starts.
        for (wa, ha) in [
            (1usize, 1usize),
            (7, 5),
            (63, 3),
            (64, 2),
            (65, 4),
            (130, 7),
            (192, 3),
        ] {
            let a = mask(wa, ha, 0x1234_5678_9abc_def0 ^ (wa as u64));
            let b = mask(wa, ha, 0xfedc_ba98_7654_3210 ^ (ha as u64));
            for shift_a in [0usize, 1, 31, 63, 64, 65, 127] {
                for len in [0usize, 1, 31, 63, 64, 65, 130] {
                    if shift_a + len > wa * ha {
                        continue;
                    }
                    let expected = (0..len).any(|k| a.has(shift_a + k) && b.has(shift_a + k));
                    // b read at a different base with the same relative shift
                    let shift_b = shift_a / 2;
                    if shift_b + len > wa * ha {
                        continue;
                    }
                    let expected_b = (0..len).any(|k| a.has(shift_a + k) && b.has(shift_b + k));
                    assert_eq!(
                        a.overlaps_bits(shift_a, &b, shift_b, len),
                        expected_b,
                        "wa={wa} shift_a={shift_a} shift_b={shift_b} len={len}"
                    );
                    let _ = expected;
                }
            }
        }
    }
}
