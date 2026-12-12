//! The extracted gamedata tree (`docs/gamedata-tree.md`): everything the
//! build relies on, pulled out of the executable into a clean nested
//! folder, losslessly compressed.
//!
//! ```text
//! gamedata/
//!   index.bin            manifest: header, constants, room order, section
//!                        slot counts, and per-slot presence + name for
//!                        every section (slot gaps preserved)
//!   records.bin          instructions only: one packed record per slot
//!                        (scripts, fonts, objects, rooms)
//!   blobs/<hh>/<hash64>.z raw pixel/audio payloads, content-addressed
//!                        (zlib), shared between byte-identical users
//! ```
//!
//! Lossless: unpacking reconstructs exactly the `Game` the exe decodes —
//! same slots, same bytes, same sharing (`Arc` handles for duplicates).
//! Masks are stored 1-bit-per-pixel instead of the runner stream's
//! 4-bytes-per-pixel (the loader keeps only `dword != 0`, so the bit is
//! all the information there is). Sprite frame/background/sound bytes
//! are stored once per distinct byte string.

use crate::{assemble, share_pixels};
use gmdata::background::Background;
use gmdata::font::Font;
use gmdata::inflate;
use gmdata::object::{Action, Event, Object};
use gmdata::room::{BackgroundLayer, Instance, Room, Tile, View};
use gmdata::script::Script;
use gmdata::sound::Sound;
use gmdata::sprite::{Bitmap, LazyPixels, Mask, MaskPixels, PixelStorage, Sprite};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const MAGIC: &[u8; 8] = b"MSGDTA01";
const ZLIB_LEVEL: u8 = 9;

// ---------- little-endian writers ----------

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_i32(out: &mut Vec<u8>, v: i32) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_u64(out: &mut Vec<u8>, v: u64) {
    out.extend_from_slice(&v.to_le_bytes());
}
fn put_f64(out: &mut Vec<u8>, v: f64) {
    out.extend_from_slice(&v.to_bits().to_le_bytes());
}
fn put_bool(out: &mut Vec<u8>, v: bool) {
    out.push(v as u8);
}
fn put_str(out: &mut Vec<u8>, s: &str) {
    put_u32(out, s.len() as u32);
    out.extend_from_slice(s.as_bytes());
}
fn put_count(out: &mut Vec<u8>, n: usize) {
    put_u32(out, n as u32);
}

// ---------- little-endian readers ----------

struct Cur<'a> {
    b: &'a [u8],
    at: usize,
}
impl<'a> Cur<'a> {
    fn new(b: &'a [u8]) -> Self {
        Cur { b, at: 0 }
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], Box<dyn std::error::Error>> {
        let end = self.at.checked_add(n).ok_or("overflow")?;
        if end > self.b.len() {
            return Err(format!("record truncated at {}", self.at).into());
        }
        let s = &self.b[self.at..end];
        self.at = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, Box<dyn std::error::Error>> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, Box<dyn std::error::Error>> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn i32(&mut self) -> Result<i32, Box<dyn std::error::Error>> {
        Ok(self.u32()? as i32)
    }
    fn u64(&mut self) -> Result<u64, Box<dyn std::error::Error>> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn f64(&mut self) -> Result<f64, Box<dyn std::error::Error>> {
        Ok(f64::from_bits(self.u64()?))
    }
    fn boolean(&mut self) -> Result<bool, Box<dyn std::error::Error>> {
        Ok(self.u8()? != 0)
    }
    fn count(&mut self) -> Result<usize, Box<dyn std::error::Error>> {
        Ok(self.u32()? as usize)
    }
    fn string(&mut self) -> Result<String, Box<dyn std::error::Error>> {
        let n = self.count()?;
        let bytes = self.take(n)?;
        Ok(bytes.iter().map(|&b| b as char).collect())
    }
    fn done(&self) -> Result<(), Box<dyn std::error::Error>> {
        if self.at != self.b.len() {
            return Err(format!("{} trailing bytes in record", self.b.len() - self.at).into());
        }
        Ok(())
    }
}

// ---------- blobs ----------

fn blob_rel(hash: u64) -> PathBuf {
    PathBuf::from(format!("blobs/{:02x}/{:016x}.z", (hash >> 56) & 0xFF, hash))
}

struct BlobStore {
    entries: HashMap<(u32, u32, usize, u64), Arc<[u8]>>,
}

impl BlobStore {
    fn new() -> Self {
        BlobStore {
            entries: HashMap::new(),
        }
    }
    /// Register `bytes` under its content key; returns the key.
    fn intern(&mut self, w: u32, h: u32, bytes: &Arc<[u8]>) -> (u32, u32, usize, u64) {
        let key = (w, h, bytes.len(), crate::content_hash(bytes));
        self.entries.entry(key).or_insert_with(|| Arc::clone(bytes));
        key
    }
    fn write_all(&self, dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
        let mut seen: std::collections::HashSet<u64> = Default::default();
        for ((_, _, _, hash), bytes) in &self.entries {
            if !seen.insert(*hash) {
                continue;
            }
            let rel = blob_rel(*hash);
            let path = dir.join(&rel);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(
                &path,
                miniz_oxide::deflate::compress_to_vec_zlib(bytes, ZLIB_LEVEL),
            )?;
        }
        Ok(())
    }
    /// Load+inflate a blob through a reader (`load_tree_from` path).
    /// Both the fs delegate and web readers go through here, so failure
    /// messages name the key identically.
    fn load_via(
        read: &dyn Fn(&str) -> Option<Arc<[u8]>>,
        hash: u64,
    ) -> Result<Arc<[u8]>, Box<dyn std::error::Error>> {
        let rel = blob_rel(hash);
        let key = rel.to_string_lossy().replace('\\', "/");
        let stored = read(&key).ok_or_else(|| format!("blob {key}: missing"))?;
        let raw = inflate::decompress(&stored).map_err(|e| format!("blob {key}: {e}"))?;
        Ok(raw.into())
    }
    fn len(&self) -> usize {
        self.entries.len()
    }
}
// ---------- record packing (instructions only) ----------

fn pack_script(out: &mut Vec<u8>, s: &Script) {
    put_str(out, &s.source);
}
fn pack_font(out: &mut Vec<u8>, f: &Font, blobs: &mut BlobStore) {
    put_str(out, &f.face);
    put_u32(out, f.size);
    put_u32(out, f.bold);
    put_u32(out, f.italic);
    put_u32(out, f.first_char);
    put_u32(out, f.last_char);
    put_count(out, f.tables.len());
    for t in &f.tables {
        put_count(out, t.len());
        for v in t {
            put_u32(out, *v);
        }
    }
    put_u32(out, f.atlas.width);
    put_u32(out, f.atlas.height);
    let key = blobs.intern(f.atlas.width, f.atlas.height, &f.atlas.pixels());
    put_u64(out, key.3);
    put_u32(out, key.2 as u32);
}
fn pack_action(out: &mut Vec<u8>, a: &Action) {
    put_u32(out, a.f04);
    put_u32(out, a.f08);
    put_u32(out, a.f0c);
    put_bool(out, a.bool16);
    put_bool(out, a.bool20);
    put_bool(out, a.bool24);
    put_bool(out, a.invert);
    put_u32(out, a.field28);
    put_str(out, &a.name);
    put_str(out, &a.code);
    put_u32(out, a.field36);
    put_count(out, a.int_params.len());
    for v in &a.int_params {
        put_u32(out, *v);
    }
    put_u32(out, a.field72);
    put_bool(out, a.relative);
    put_bool(out, a.negate);
    put_count(out, a.str_params.len());
    for s in &a.str_params {
        put_str(out, s);
    }
}
fn pack_object(out: &mut Vec<u8>, o: &Object) {
    put_u32(out, o.f04);
    put_bool(out, o.f08);
    put_bool(out, o.f09);
    put_i32(out, o.f0c);
    put_bool(out, o.f10);
    put_u32(out, o.f14);
    put_u32(out, o.f18);
    put_count(out, o.events.len());
    for e in &o.events {
        put_u32(out, e.group);
        put_i32(out, e.kind);
        put_count(out, e.actions.len());
        for a in &e.actions {
            pack_action(out, a);
        }
    }
}
fn pack_room(out: &mut Vec<u8>, r: &Room) {
    put_str(out, &r.caption);
    put_u32(out, r.width);
    put_u32(out, r.height);
    put_u32(out, r.speed);
    put_bool(out, r.flag14);
    put_u32(out, r.colour);
    put_bool(out, r.flag1c);
    put_str(out, &r.creation_code);
    put_count(out, r.backgrounds.len());
    for b in &r.backgrounds {
        put_bool(out, b.enabled);
        put_bool(out, b.foreground);
        put_u32(out, b.background);
        put_i32(out, b.x);
        put_i32(out, b.y);
        put_bool(out, b.tile_h);
        put_bool(out, b.tile_v);
        put_i32(out, b.hspeed);
        put_i32(out, b.vspeed);
        put_bool(out, b.stretch);
    }
    put_bool(out, r.views_enabled);
    put_count(out, r.views.len());
    for v in &r.views {
        put_bool(out, v.visible);
        put_i32(out, v.xview);
        put_i32(out, v.yview);
        put_i32(out, v.wview);
        put_i32(out, v.hview);
        put_i32(out, v.xport);
        put_i32(out, v.yport);
        put_i32(out, v.wport);
        put_i32(out, v.hport);
        put_i32(out, v.hborder);
        put_i32(out, v.vborder);
        put_i32(out, v.hspeed);
        put_i32(out, v.vspeed);
        put_i32(out, v.object);
    }
    put_count(out, r.instances.len());
    for i in &r.instances {
        for f in i.fields {
            put_i32(out, f);
        }
        put_str(out, &i.name);
    }
    put_count(out, r.tiles.len());
    for t in &r.tiles {
        for v in t.0 {
            put_u32(out, v);
        }
    }
}

// ---------- manifest ----------

struct SlotMeta {
    present: bool,
    name: String,
}

fn write_manifest(dir: &Path, game: &crate::Game) -> Result<(), Box<dyn std::error::Error>> {
    let mut out = Vec::new();
    out.extend_from_slice(MAGIC);
    put_u32(&mut out, game.game_id);
    put_count(&mut out, game.room_order.len());
    for r in &game.room_order {
        put_u32(&mut out, *r);
    }
    put_count(&mut out, game.constants.len());
    for (k, v) in &game.constants {
        put_str(&mut out, k);
        put_str(&mut out, v);
    }
    let sections: [(usize, usize); 7] = [
        (crate::SOUNDS, game.sounds.len()),
        (crate::SPRITES, game.sprites.len()),
        (crate::BACKGROUNDS, game.backgrounds.len()),
        (crate::SCRIPTS, game.scripts.len()),
        (crate::FONTS, game.fonts.len()),
        (crate::OBJECTS, game.objects.len()),
        (crate::ROOMS, game.rooms.len()),
    ];
    for (id, len) in sections {
        put_u32(&mut out, id as u32);
        put_count(&mut out, len);
        for slot in 0..len {
            let (present, name) = section_name(game, id, slot);
            put_bool(&mut out, present);
            if present {
                put_str(&mut out, &name);
            }
        }
    }
    std::fs::write(dir.join("index.bin"), out)?;
    Ok(())
}

fn section_name(game: &crate::Game, id: usize, slot: usize) -> (bool, String) {
    match id {
        crate::SOUNDS => game
            .sounds
            .get(slot)
            .and_then(|o| o.as_ref().map(|s| s.name.clone()))
            .map(|n| (true, n))
            .unwrap_or((false, String::new())),
        crate::SPRITES => game
            .sprites
            .get(slot)
            .and_then(|o| o.as_ref().map(|s| s.name.clone()))
            .map(|n| (true, n))
            .unwrap_or((false, String::new())),
        crate::BACKGROUNDS => game
            .backgrounds
            .get(slot)
            .and_then(|o| o.as_ref().map(|s| s.name.clone()))
            .map(|n| (true, n))
            .unwrap_or((false, String::new())),
        crate::SCRIPTS => game
            .scripts
            .get(slot)
            .and_then(|o| o.as_ref().map(|s| s.name.clone()))
            .map(|n| (true, n))
            .unwrap_or((false, String::new())),
        crate::FONTS => game
            .fonts
            .get(slot)
            .and_then(|o| o.as_ref().map(|s| s.name.clone()))
            .map(|n| (true, n))
            .unwrap_or((false, String::new())),
        crate::OBJECTS => game
            .objects
            .get(slot)
            .and_then(|o| o.as_ref().map(|s| s.name.clone()))
            .map(|n| (true, n))
            .unwrap_or((false, String::new())),
        crate::ROOMS => game
            .rooms
            .get(slot)
            .and_then(|o| o.as_ref().map(|s| s.name.clone()))
            .map(|n| (true, n))
            .unwrap_or((false, String::new())),
        _ => (false, String::new()),
    }
}

fn read_manifest_bytes(
    bytes: &[u8],
) -> Result<
    (
        u32,
        Vec<u32>,
        Vec<(String, String)>,
        Vec<(usize, Vec<SlotMeta>)>,
    ),
    Box<dyn std::error::Error>,
> {
    let mut c = Cur::new(bytes);
    if c.take(8)? != MAGIC.as_slice() {
        return Err("index.bin: bad magic".into());
    }
    let game_id = c.u32()?;
    let order_n = c.count()?;
    let mut room_order = Vec::with_capacity(order_n);
    for _ in 0..order_n {
        room_order.push(c.u32()?);
    }
    let const_n = c.count()?;
    let mut constants = Vec::with_capacity(const_n);
    for _ in 0..const_n {
        let k = c.string()?;
        let v = c.string()?;
        constants.push((k, v));
    }
    let mut sections = Vec::new();
    loop {
        if c.at >= bytes.len() {
            break;
        }
        let id = c.u32()? as usize;
        let n = c.count()?;
        let mut slots = Vec::with_capacity(n);
        for _ in 0..n {
            let present = c.boolean()?;
            let name = if present { c.string()? } else { String::new() };
            slots.push(SlotMeta { present, name });
        }
        sections.push((id, slots));
        if sections.len() >= 7 {
            break;
        }
    }
    c.done()?;
    Ok((game_id, room_order, constants, sections))
}

// ---------- records.bin: packed records in section/slot order ----------

fn write_records(
    dir: &Path,
    game: &crate::Game,
    blobs: &mut BlobStore,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut out: Vec<u8> = Vec::new();
    // sounds: header fields + blob ref (audio bytes live once in blobs/)
    for s in game.sounds.iter().flatten() {
        put_i32(&mut out, s.field4);
        put_str(&mut out, &s.extension);
        put_str(&mut out, &s.original_file);
        put_bool(&mut out, s.embedded);
        match &s.audio {
            Some(a) => {
                put_bool(&mut out, true);
                let key = blobs.intern(0, 0, a);
                put_u64(&mut out, key.3);
                put_u32(&mut out, key.2 as u32);
            }
            None => put_bool(&mut out, false),
        }
        put_u32(&mut out, s.field18);
        put_f64(&mut out, s.volume);
        put_f64(&mut out, s.pan);
        put_u32(&mut out, s.field14);
    }
    // sprites: origin, transparent, frames (dims + blob), masks (dims +
    // bbox + packed bits inline, zlibbed with the record)
    for s in game.sprites.iter().flatten() {
        put_i32(&mut out, s.origin.0);
        put_i32(&mut out, s.origin.1);
        put_bool(&mut out, s.transparent);
        put_count(&mut out, s.frames.len());
        for f in &s.frames {
            put_u32(&mut out, f.width);
            put_u32(&mut out, f.height);
            let px = f.pixels();
            let key = blobs.intern(f.width, f.height, &px);
            put_u64(&mut out, key.3);
            put_u32(&mut out, key.2 as u32);
        }
        put_count(&mut out, s.masks.len());
        for m in &s.masks {
            put_u32(&mut out, m.width);
            put_u32(&mut out, m.height);
            put_i32(&mut out, m.left);
            put_i32(&mut out, m.right);
            put_i32(&mut out, m.bottom);
            put_i32(&mut out, m.top);
            let packed = m.pixels.packed_bytes();
            put_u32(&mut out, packed.len() as u32);
            put_u32(&mut out, m.pixels.len() as u32);
            out.extend_from_slice(&packed);
        }
    }
    // backgrounds
    for b in game.backgrounds.iter().flatten() {
        put_u32(&mut out, b.bitmap.width);
        put_u32(&mut out, b.bitmap.height);
        let px = b.bitmap.pixels();
        let key = blobs.intern(b.bitmap.width, b.bitmap.height, &px);
        put_u64(&mut out, key.3);
        put_u32(&mut out, key.2 as u32);
    }
    // scripts / fonts / objects / rooms: instructions only
    for s in game.scripts.iter().flatten() {
        pack_script(&mut out, s);
    }
    for f in game.fonts.iter().flatten() {
        pack_font(&mut out, f, blobs);
    }
    for o in game.objects.iter().flatten() {
        pack_object(&mut out, o);
    }
    for r in game.rooms.iter().flatten() {
        pack_room(&mut out, r);
    }
    let stored = miniz_oxide::deflate::compress_to_vec_zlib(&out, ZLIB_LEVEL);
    std::fs::write(dir.join("records.bin"), stored)?;
    Ok(())
}

// ---------- public API ----------

/// Write the extracted tree for `game` into `dir` (created if needed).
/// Returns the number of distinct pixel/audio blobs stored.
pub fn write_tree(dir: &Path, game: &crate::Game) -> Result<usize, Box<dyn std::error::Error>> {
    std::fs::create_dir_all(dir.join("blobs"))?;
    let mut blobs = BlobStore::new();
    write_records(dir, game, &mut blobs)?;
    blobs.write_all(dir)?;
    write_manifest(dir, game)?;
    Ok(blobs.len())
}

/// Load the `Game` a tree in `dir` encodes. Pixel/audio payloads are
/// shared by content hash, so duplicates arrive as one `Arc` (the same
/// sharing the exe path's dedup produces).
pub fn load_tree(dir: &Path) -> Result<crate::Game, Box<dyn std::error::Error>> {
    let dir_owned = dir.to_path_buf();
    let read = move |path: &str| -> Option<Arc<[u8]>> {
        std::fs::read(dir_owned.join(path)).ok().map(Arc::from)
    };
    load_tree_from(&read)
}

/// Load the `Game` a tree encodes, reading every file through `read`
/// (web-port seam: a fetched `gamedata.pack` archive in memory). Paths
/// are tree-relative with `/` separators (`index.bin`, `records.bin`,
/// `blobs/<hh>/<hash>.z`). Missing keys produce the same style of error
/// as the fs path. `load_tree(dir)` delegates here with an fs reader.
pub fn load_tree_from(
    read: &dyn Fn(&str) -> Option<Arc<[u8]>>,
) -> Result<crate::Game, Box<dyn std::error::Error>> {
    let index = read("index.bin").ok_or("index.bin: missing")?;
    let (game_id, room_order, constants, sections) = read_manifest_bytes(&index)?;
    let slot_count = |id: usize| -> usize {
        sections
            .iter()
            .find(|(s, _)| *s == id)
            .map(|(_, v)| v.len())
            .unwrap_or(0)
    };
    let present = |id: usize, slot: usize| -> bool {
        sections
            .iter()
            .find(|(s, _)| *s == id)
            .and_then(|(_, v)| v.get(slot))
            .map(|m| m.present)
            .unwrap_or(false)
    };
    let name_of = |id: usize, slot: usize| -> String {
        sections
            .iter()
            .find(|(s, _)| *s == id)
            .and_then(|(_, v)| v.get(slot))
            .map(|m| m.name.clone())
            .unwrap_or_default()
    };
    let nb = |id: usize| -> usize { (0..slot_count(id)).filter(|&s| present(id, s)).count() };

    let stored = read("records.bin").ok_or("records.bin: missing")?;
    let raw = inflate::decompress(&stored).map_err(|e| format!("records.bin: {e}"))?;
    let mut c = Cur::new(&raw);

    let mut blob_cache: crate::BlobCache = HashMap::new();
    let mut load_blob =
        |w: u32, h: u32, c: &mut Cur<'_>| -> Result<Arc<[u8]>, Box<dyn std::error::Error>> {
            let hash = c.u64()?;
            let len = c.u32()? as usize;
            let raw = BlobStore::load_via(read, hash)?;
            if raw.len() != len {
                return Err(
                    format!("blob {hash:016x}: {} bytes, manifest says {len}", raw.len()).into(),
                );
            }
            Ok(share_pixels(&mut blob_cache, w, h, raw))
        };
    // Lazy pixel blobs: read the compressed file now (that is the point —
    // the inflated RGBA is not resident), keep only the zlib bytes, and
    // inflate+compact on first touch. The record's `len` is the inflated
    // length, checked at resolve. Duplicate frames share one blob Arc via
    // the same content cache, so they inflate once.
    let mut lazy_cache: crate::BlobCache = HashMap::new();
    let mut load_blob_lazy =
        |w: u32, h: u32, c: &mut Cur<'_>| -> Result<PixelStorage, Box<dyn std::error::Error>> {
            let hash = c.u64()?;
            let len = c.u32()? as usize;
            let rel = blob_rel(hash);
            let key = rel.to_string_lossy().replace('\\', "/");
            let stored = read(&key).ok_or_else(|| format!("blob {key}: missing"))?;
            let stored: Arc<[u8]> = stored;
            let shared = share_pixels(&mut lazy_cache, w, h, stored);
            Ok(PixelStorage::Lazy(Box::new(LazyPixels {
                blob: shared,
                raw_len: len,
                resolved: Arc::new(std::sync::OnceLock::new()),
            })))
        };

    // sounds
    let mut sounds: Vec<Option<Sound>> = Vec::with_capacity(slot_count(crate::SOUNDS));
    for _ in 0..nb(crate::SOUNDS) {
        let field4 = c.i32()?;
        let extension = c.string()?;
        let original_file = c.string()?;
        let embedded = c.boolean()?;
        let audio = if c.boolean()? {
            Some(load_blob(0, 0, &mut c)?)
        } else {
            None
        };
        let field18 = c.u32()?;
        let volume = c.f64()?;
        let pan = c.f64()?;
        let field14 = c.u32()?;
        sounds.push(Some(Sound {
            name: String::new(),
            field4,
            extension,
            original_file,
            embedded,
            audio,
            field18,
            volume,
            pan,
            field14,
        }));
    }
    // sprites
    let mut sprites: Vec<Option<Sprite>> = Vec::with_capacity(slot_count(crate::SPRITES));
    for _ in 0..nb(crate::SPRITES) {
        let ox = c.i32()?;
        let oy = c.i32()?;
        let transparent = c.boolean()?;
        let nf = c.count()?;
        let mut frames = Vec::with_capacity(nf);
        for _ in 0..nf {
            let w = c.u32()?;
            let h = c.u32()?;
            let storage = load_blob_lazy(w, h, &mut c)?;
            frames.push(Bitmap {
                width: w,
                height: h,
                storage,
            });
        }
        let nm = c.count()?;
        let mut masks = Vec::with_capacity(nm);
        for _ in 0..nm {
            let width = c.u32()?;
            let height = c.u32()?;
            let left = c.i32()?;
            let right = c.i32()?;
            let bottom = c.i32()?;
            let top = c.i32()?;
            let plen = c.u32()? as usize;
            let bits = c.u32()? as usize;
            let packed = c.take(plen)?.to_vec();
            masks.push(Mask {
                width,
                height,
                left,
                right,
                bottom,
                top,
                pixels: MaskPixels::from_packed(&packed, bits),
            });
        }
        sprites.push(Some(Sprite {
            name: String::new(),
            origin: (ox, oy),
            frames,
            transparent,
            masks,
        }));
    }
    // backgrounds
    let mut backgrounds: Vec<Option<Background>> =
        Vec::with_capacity(slot_count(crate::BACKGROUNDS));
    for _ in 0..nb(crate::BACKGROUNDS) {
        let w = c.u32()?;
        let h = c.u32()?;
        let storage = load_blob_lazy(w, h, &mut c)?;
        backgrounds.push(Some(Background {
            name: String::new(),
            bitmap: Bitmap {
                width: w,
                height: h,
                storage,
            },
        }));
    }
    // scripts
    let mut scripts: Vec<Option<Script>> = Vec::with_capacity(slot_count(crate::SCRIPTS));
    for _ in 0..nb(crate::SCRIPTS) {
        scripts.push(Some(Script {
            name: String::new(),
            source: c.string()?,
        }));
    }
    // fonts
    let mut fonts: Vec<Option<Font>> = Vec::with_capacity(slot_count(crate::FONTS));
    for _ in 0..nb(crate::FONTS) {
        let face = c.string()?;
        let size = c.u32()?;
        let bold = c.u32()?;
        let italic = c.u32()?;
        let first_char = c.u32()?;
        let last_char = c.u32()?;
        let nt = c.count()?;
        let mut tables = Vec::with_capacity(nt);
        for _ in 0..nt {
            let n = c.count()?;
            let mut t = Vec::with_capacity(n);
            for _ in 0..n {
                t.push(c.u32()?);
            }
            tables.push(t);
        }
        let aw = c.u32()?;
        let ah = c.u32()?;
        let pixels = load_blob(aw, ah, &mut c)?;
        fonts.push(Some(Font {
            name: String::new(),
            face,
            size,
            bold,
            italic,
            first_char,
            last_char,
            tables,
            atlas: Bitmap::raw(aw, ah, pixels),
        }));
    }
    // objects
    let mut objects: Vec<Option<Object>> = Vec::with_capacity(slot_count(crate::OBJECTS));
    for _ in 0..nb(crate::OBJECTS) {
        objects.push(Some(read_object(&mut c)?));
    }
    // rooms
    let mut rooms_sparse: Vec<Option<Room>> = Vec::with_capacity(slot_count(crate::ROOMS));
    for _ in 0..nb(crate::ROOMS) {
        rooms_sparse.push(Some(read_room(&mut c)?));
    }
    c.done()?;

    // Names in, slots placed. (Records were packed present-only, in
    // slot order, so a cursor walks present slots.)
    fn place<T>(
        n_slots: usize,
        present: impl Fn(usize) -> bool,
        mut items: impl Iterator<Item = T>,
    ) -> Vec<Option<T>> {
        (0..n_slots)
            .map(|s| if present(s) { items.next() } else { None })
            .collect()
    }
    let sounds: Vec<Option<Sound>> = place(
        slot_count(crate::SOUNDS),
        |s| present(crate::SOUNDS, s),
        sounds.into_iter().flatten(),
    )
    .into_iter()
    .enumerate()
    .map(|(i, o)| {
        o.map(|mut s| {
            s.name = name_of(crate::SOUNDS, i);
            s
        })
    })
    .collect();

    let sprites: Vec<Option<Sprite>> = place(
        slot_count(crate::SPRITES),
        |s| present(crate::SPRITES, s),
        sprites.into_iter().flatten(),
    )
    .into_iter()
    .enumerate()
    .map(|(i, o)| {
        o.map(|mut s| {
            s.name = name_of(crate::SPRITES, i);
            s
        })
    })
    .collect();

    let backgrounds: Vec<Option<Background>> = place(
        slot_count(crate::BACKGROUNDS),
        |s| present(crate::BACKGROUNDS, s),
        backgrounds.into_iter().flatten(),
    )
    .into_iter()
    .enumerate()
    .map(|(i, o)| {
        o.map(|mut b| {
            b.name = name_of(crate::BACKGROUNDS, i);
            b
        })
    })
    .collect();

    let scripts: Vec<Option<Script>> = place(
        slot_count(crate::SCRIPTS),
        |s| present(crate::SCRIPTS, s),
        scripts.into_iter().flatten(),
    )
    .into_iter()
    .enumerate()
    .map(|(i, o)| {
        o.map(|mut s| {
            s.name = name_of(crate::SCRIPTS, i);
            s
        })
    })
    .collect();

    let fonts: Vec<Option<Font>> = place(
        slot_count(crate::FONTS),
        |s| present(crate::FONTS, s),
        fonts.into_iter().flatten(),
    )
    .into_iter()
    .enumerate()
    .map(|(i, o)| {
        o.map(|mut f| {
            f.name = name_of(crate::FONTS, i);
            f
        })
    })
    .collect();

    let objects: Vec<Option<Object>> = place(
        slot_count(crate::OBJECTS),
        |s| present(crate::OBJECTS, s),
        objects.into_iter().flatten(),
    )
    .into_iter()
    .enumerate()
    .map(|(i, o)| {
        o.map(|mut ob| {
            ob.name = name_of(crate::OBJECTS, i);
            ob
        })
    })
    .collect();

    let rooms: Vec<Option<Arc<Room>>> = place(
        slot_count(crate::ROOMS),
        |s| present(crate::ROOMS, s),
        rooms_sparse.into_iter().flatten(),
    )
    .into_iter()
    .enumerate()
    .map(|(i, o)| {
        o.map(|r| {
            let mut r = r;
            r.name = name_of(crate::ROOMS, i);
            Arc::new(r)
        })
    })
    .collect();

    Ok(assemble(
        sounds,
        sprites,
        backgrounds,
        scripts,
        fonts,
        objects,
        rooms,
        room_order,
        game_id,
        constants,
        false,
    ))
}

fn read_object(c: &mut Cur<'_>) -> Result<Object, Box<dyn std::error::Error>> {
    let f04 = c.u32()?;
    let f08 = c.boolean()?;
    let f09 = c.boolean()?;
    let f0c = c.i32()?;
    let f10 = c.boolean()?;
    let f14 = c.u32()?;
    let f18 = c.u32()?;
    let ne = c.count()?;
    let mut events = Vec::with_capacity(ne);
    for _ in 0..ne {
        let group = c.u32()?;
        let kind = c.i32()?;
        let na = c.count()?;
        let mut actions = Vec::with_capacity(na);
        for _ in 0..na {
            actions.push(Action {
                f04: c.u32()?,
                f08: c.u32()?,
                f0c: c.u32()?,
                bool16: c.boolean()?,
                bool20: c.boolean()?,
                bool24: c.boolean()?,
                invert: c.boolean()?,
                field28: c.u32()?,
                name: c.string()?,
                code: c.string()?,
                field36: c.u32()?,
                int_params: {
                    let n = c.count()?;
                    let mut v = Vec::with_capacity(n);
                    for _ in 0..n {
                        v.push(c.u32()?);
                    }
                    v
                },
                field72: c.u32()?,
                relative: c.boolean()?,
                negate: c.boolean()?,
                str_params: {
                    let n = c.count()?;
                    let mut v = Vec::with_capacity(n);
                    for _ in 0..n {
                        v.push(c.string()?);
                    }
                    v
                },
            });
        }
        events.push(Event {
            group,
            kind,
            actions,
        });
    }
    Ok(Object {
        name: String::new(),
        f04,
        f08,
        f09,
        f0c,
        f10,
        f14,
        f18,
        events,
    })
}

fn read_room(c: &mut Cur<'_>) -> Result<Room, Box<dyn std::error::Error>> {
    let caption = c.string()?;
    let width = c.u32()?;
    let height = c.u32()?;
    let speed = c.u32()?;
    let flag14 = c.boolean()?;
    let colour = c.u32()?;
    let flag1c = c.boolean()?;
    let creation_code = c.string()?;
    let nb = c.count()?;
    let mut backgrounds = Vec::with_capacity(nb);
    for _ in 0..nb {
        backgrounds.push(BackgroundLayer {
            enabled: c.boolean()?,
            foreground: c.boolean()?,
            background: c.u32()?,
            x: c.i32()?,
            y: c.i32()?,
            tile_h: c.boolean()?,
            tile_v: c.boolean()?,
            hspeed: c.i32()?,
            vspeed: c.i32()?,
            stretch: c.boolean()?,
        });
    }
    let views_enabled = c.boolean()?;
    let nv = c.count()?;
    let mut views = Vec::with_capacity(nv);
    for _ in 0..nv {
        views.push(View {
            visible: c.boolean()?,
            xview: c.i32()?,
            yview: c.i32()?,
            wview: c.i32()?,
            hview: c.i32()?,
            xport: c.i32()?,
            yport: c.i32()?,
            wport: c.i32()?,
            hport: c.i32()?,
            hborder: c.i32()?,
            vborder: c.i32()?,
            hspeed: c.i32()?,
            vspeed: c.i32()?,
            object: c.i32()?,
        });
    }
    let ni = c.count()?;
    let mut instances = Vec::with_capacity(ni);
    for _ in 0..ni {
        instances.push(Instance {
            fields: [c.i32()?, c.i32()?, c.i32()?, c.i32()?],
            name: c.string()?,
        });
    }
    let nt = c.count()?;
    let mut tiles = Vec::with_capacity(nt);
    for _ in 0..nt {
        let mut a = [0u32; 9];
        for v in a.iter_mut() {
            *v = c.u32()?;
        }
        tiles.push(Tile(a));
    }
    Ok(Room {
        name: String::new(),
        caption,
        width,
        height,
        speed,
        flag14,
        colour,
        flag1c,
        creation_code,
        backgrounds,
        views_enabled,
        views,
        instances,
        tiles,
    })
}

/// True when `dir` holds an extracted tree (has `index.bin`).
pub fn is_tree(dir: &Path) -> bool {
    dir.join("index.bin").is_file()
}

/// Directory size in bytes (recursive).
pub fn tree_size(dir: &Path) -> u64 {
    fn walk(p: &Path) -> u64 {
        let mut total = 0u64;
        if let Ok(rd) = std::fs::read_dir(p) {
            for e in rd.flatten() {
                let path = e.path();
                if path.is_dir() {
                    total += walk(&path);
                } else if let Ok(m) = e.metadata() {
                    total += m.len();
                }
            }
        }
        total
    }
    walk(dir)
}
