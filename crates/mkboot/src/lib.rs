//! Boot: read the executable once and index every section the way the runner
//! does.
//!
//! The game data's sections are **sparse**: a section is a count of *slots*, and
//! an empty slot is a four-byte record with no name. Sprites have 984 slots and
//! 907 real records, objects 957 and 878, backgrounds 173 and 154, rooms 86 and
//! 78. Every index in the game's own data - an object's sprite, a room's tile
//! graphic, a `sound_play` argument - names a **slot**, so the tables here keep
//! their slot positions and leave `None` where the section has a gap. Reading
//! them densely shifts every index after the first gap.

use gmdata::background::{read as read_background, Background};
use gmdata::container::{find_header, find_preamble, unshuffle};
use gmdata::object::{read as read_object, Object};
use gmdata::room::{read as read_room, Room};
use gmdata::script::{read as read_script, Script};
use gmdata::sound::{read as read_sound, Sound};
use gmdata::sprite::{read as read_sprite, Sprite};
use gmdata::stream::{parse as parse_stream, Stream};
use gmgfx::texture::{texture_from_sprite, Texture};
use gmrt::world::{MaskData, ObjectDef, SpriteInfo, World};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, OnceLock};

/// Which section each resource type lives in, in the loader's order.
pub const SOUNDS: usize = 0;
/// Section slots in the runner's resource order (see each use site).
pub const SPRITES: usize = 1;
pub const BACKGROUNDS: usize = 2;
pub const SCRIPTS: usize = 4;
pub const FONTS: usize = 5;
pub const OBJECTS: usize = 7;
pub const ROOMS: usize = 8;

pub mod pack;
pub mod tree;

/// Every section the port needs, indexed by slot.
pub struct Game {
    pub sounds: Vec<Option<Sound>>,
    pub sprites: Vec<Option<Sprite>>,
    pub backgrounds: Vec<Option<Background>>,
    pub scripts: Vec<Option<Script>>,
    pub fonts: Vec<Option<gmdata::font::Font>>,
    pub objects: Vec<Option<Object>>,
    /// Each room record is shared (E3): a scene or a room change holds an
    /// `Arc` of it instead of copying its layers, views, tiles and instances.
    pub rooms: Vec<Option<Arc<Room>>>,
    /// The game's registration id from the data file's header: the dword
    /// the runner's loader (FUN_00544fa0) stores at boot and the MSAV
    /// writer (FUN_004e5b10, field 2) carries into saves.
    pub game_id: u32,
    /// The room order (magic 700): the sequence `room_first`/`room_goto_next`
    /// walk. The first entry is the game's starting room.
    pub room_order: Vec<u32>,
    /// Resource name to slot, which is what the runner's compiler resolves a
    /// bare identifier like `HenesysBGM` or `objMonkey` to.
    pub resources: HashMap<String, f64>,
    /// The game's own constants section (`map_view`, `horizontal_indent`,
    /// `vertical_indent`, `map_size`, ...). The runner resolves these as
    /// constants, not as variables, so a port that drops the section reads 0
    /// for all of them — which puts the minimap at the wrong place and divides
    /// its scale by zero.
    pub constants: Vec<(String, String)>,
    /// The one object-pair collision reference table for this game. Worlds
    /// share it; the object records do not change at runtime.
    pub collision_table: OnceLock<Arc<gmrt::collision_table::CollisionTable>>,
    /// The sound table, built once for the game and shared by every room.
    /// Each world used to clone every `Sound` and copy its audio again.
    pub sound_table: OnceLock<Arc<gmsnd::table::Table>>,
    /// Compiled scripts: every room parsed the whole script table again.
    pub scripts_cache: OnceLock<std::rc::Rc<HashMap<String, std::rc::Rc<Vec<gmvm::ast::Stmt>>>>>,
    /// Directional sprite pairs, derived once instead of per room.
    pub facing_pairs: OnceLock<Arc<BTreeMap<i32, (i32, i32)>>>,
    /// Font atlases as shared handles, so a scene clones pointers.
    pub fonts_cache: OnceLock<BTreeMap<i32, Arc<gmdata::font::Font>>>,
    /// Every object's event tree, built once and shared by the worlds of each
    /// room (C4). Cloning an `ObjectDef` then bumps one refcount instead of
    /// copying every action and its GML strings.
    pub object_events: OnceLock<Vec<Arc<Vec<gmdata::object::Event>>>>,
    /// The name tables every world used to rebuild (C8): resource names,
    /// sprite and sound slot→name maps, and the resolved constants. They are
    /// identical in every room and immutable after boot, so each world shares
    /// one `Arc` instead of cloning a few thousand strings.
    pub resource_map: OnceLock<Arc<HashMap<String, f64>>>,
    pub sprite_name_map: OnceLock<Arc<BTreeMap<i32, String>>>,
    pub sound_name_map: OnceLock<Arc<BTreeMap<i32, String>>>,
    pub constants_map: OnceLock<Arc<HashMap<String, f64>>>,
}

/// The decoded sections, filled as the payload walk reaches each record (E4).
/// `(width, height, frame, content hash)` key of the pixel-share cache.
type PixelKey = (u32, u32, usize, u64);
/// Dedup cache: key -> the distinct bitmaps already stored for it.
type PixelCache = HashMap<PixelKey, Vec<Arc<[u8]>>>;
/// The tree walk's content-dedup cache (same key as `Parts::pix`).
pub(crate) type BlobCache = HashMap<PixelKey, Vec<Arc<[u8]>>>;

#[derive(Default)]
struct Parts {
    sounds: Vec<Option<Sound>>,
    sprites: Vec<Option<Sprite>>,
    backgrounds: Vec<Option<Background>>,
    scripts: Vec<Option<gmdata::script::Script>>,
    fonts: Vec<Option<gmdata::font::Font>>,
    objects: Vec<Option<gmdata::object::Object>>,
    rooms: Vec<Option<Arc<Room>>>,
    /// Pixel cache for incremental dedup during the walk (see `share_pixels`).
    pix: PixelCache,
    /// Shared compact recodings by shared-raw identity (see `compact_bitmap`).
    compacted: HashMap<usize, gmdata::sprite::SharedCompact>,
}

impl Parts {
    fn push(&mut self, section: usize, record: &gmdata::stream::RecordView<'_>) {
        match section {
            SOUNDS => {
                let mut s = slot_from(record, read_sound);
                if let Some(s) = s.as_mut() {
                    if let Some(a) = s.audio.take() {
                        s.audio = Some(share_pixels(&mut self.pix, 0, 0, a));
                    }
                }
                self.sounds.push(s);
            }
            SPRITES => {
                let mut s = slot_from(record, read_sprite);
                if let Some(s) = s.as_mut() {
                    for f in s.frames.iter_mut() {
                        compact_bitmap(f, &mut self.pix, &mut self.compacted);
                    }
                }
                self.sprites.push(s);
            }
            BACKGROUNDS => {
                let mut b = slot_from(record, read_background);
                if let Some(b) = b.as_mut() {
                    compact_bitmap(&mut b.bitmap, &mut self.pix, &mut self.compacted);
                }
                self.backgrounds.push(b);
            }
            SCRIPTS => self.scripts.push(slot_from(record, read_script)),
            FONTS => self.fonts.push(slot_from(record, gmdata::font::read)),
            OBJECTS => self.objects.push(slot_from(record, read_object)),
            ROOMS => self.rooms.push(slot_from(record, read_room).map(Arc::new)),
            _ => {}
        }
    }
}

/// One record's slot: `None` for an empty index slot, and for a record that
/// fails to decode (reported, never silently dropped — G1).
fn slot_from<T>(
    record: &gmdata::stream::RecordView<'_>,
    read: impl Fn(&gmdata::stream::Decoded) -> Result<T, gmdata::container::Error>,
) -> Option<T> {
    match record.decode() {
        Ok(decoded) => {
            if decoded.name.is_none() {
                None
            } else {
                match read(&decoded) {
                    Ok(value) => Some(value),
                    Err(e) => {
                        eprintln!("mkboot: record {:?} failed to decode: {e}", decoded.name);
                        None
                    }
                }
            }
        }
        Err(e) => {
            eprintln!("mkboot: record failed to decode: {e}");
            None
        }
    }
}

/// FNV-1a over `bytes`, mixed with the length so short inputs differ.
pub(crate) fn content_hash(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h ^ (bytes.len() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
}

/// Share one pixel allocation between byte-identical payloads: the shipped
/// data carries 972 duplicate sprite-frame groups (32.1 MB of the 121.6 MB
/// sprite set) and duplicate sounds (2.9 MB), all byte-identical. Keyed by
/// (width, height, len, hash) with equality verified against candidates, so
/// a hash collision can never merge different bytes.
pub(crate) fn share_pixels(cache: &mut BlobCache, w: u32, h: u32, pixels: Arc<[u8]>) -> Arc<[u8]> {
    let key = (w, h, pixels.len(), content_hash(&pixels));
    let slot = cache.entry(key).or_default();
    if let Some(found) = slot.iter().find(|c| **c == pixels) {
        return Arc::clone(found);
    }
    slot.push(Arc::clone(&pixels));
    pixels
}

/// Dedup pass for the `load` (stream) path, which decodes whole sections
/// before assembling. Idempotent after the walk path's incremental sharing.
///
/// Two passes: first share the raw allocations between byte-identical
/// payloads (cheap, hash-only), then recode each **distinct** payload once
/// on the rayon pool. `compact_rgba` is a pure per-payload function, and
/// duplicates now resolve to the same shared `Arc`, so compaction is the
/// only expensive half of loading and it is embarrassingly parallel — the
/// OS places the workers wherever cores are free.
fn dedup_payloads(
    sounds: &mut [Option<Sound>],
    sprites: &mut [Option<Sprite>],
    backgrounds: &mut [Option<Background>],
) {
    let mut cache: BlobCache = HashMap::new();
    for s in sounds.iter_mut().flatten() {
        if let Some(a) = s.audio.take() {
            s.audio = Some(share_pixels(&mut cache, 0, 0, a));
        }
    }
    // The compaction cache in `compact_bitmap` is populated one bitmap at a
    // time, so this pass only shares the raw bytes and leaves each bitmap
    // holding its shared raw `Arc`. The expensive recode happens below,
    // once per distinct allocation, in parallel.
    let mut slots: Vec<&mut gmdata::sprite::Bitmap> = Vec::new();
    for s in sprites.iter_mut().flatten() {
        for f in s.frames.iter_mut() {
            slots.push(f);
        }
    }
    for b in backgrounds.iter_mut().flatten() {
        slots.push(&mut b.bitmap);
    }
    // Distinct payloads keyed by shared-raw allocation identity: after
    // `share_pixels`, byte-identical payloads share one `Arc`, so the
    // identity is the payload's identity.
    let mut work: Vec<(u32, u32, Arc<[u8]>)> = Vec::new();
    let mut seen: HashMap<usize, usize> = HashMap::new();
    for (i, bm) in slots.iter_mut().enumerate() {
        let (w, h) = (bm.width, bm.height);
        let shared = share_pixels(&mut cache, w, h, bm.pixels());
        let id = Arc::as_ptr(&shared) as *const u8 as usize;
        let slot_idx = *seen.entry(id).or_insert_with(|| {
            work.push((w, h, Arc::clone(&shared)));
            work.len() - 1
        });
        // Park the shared raw in the bitmap; the recode below replaces it.
        bm.storage = gmdata::sprite::PixelStorage::Raw(Arc::clone(&shared));
        let _ = slot_idx;
        let _ = i;
    }
    // Compact each distinct payload exactly once, in parallel.
    use rayon::prelude::*;
    let results: Vec<gmdata::sprite::PixelStorage> = work
        .par_iter()
        .map(|(w, h, px)| gmdata::sprite::compact_rgba(*w, *h, Arc::clone(px)))
        .collect();
    let by_id: HashMap<usize, usize> = seen;
    for bm in slots {
        let shared_id = match &bm.storage {
            gmdata::sprite::PixelStorage::Raw(p) => Arc::as_ptr(p) as *const u8 as usize,
            _ => continue,
        };
        if let Some(&wi) = by_id.get(&shared_id) {
            match &results[wi] {
                gmdata::sprite::PixelStorage::Compact(c) => {
                    bm.storage = gmdata::sprite::PixelStorage::Compact(Arc::clone(c));
                }
                gmdata::sprite::PixelStorage::Raw(p) => {
                    bm.storage = gmdata::sprite::PixelStorage::Raw(Arc::clone(p));
                }
                gmdata::sprite::PixelStorage::Lazy(_) => {}
            }
        }
    }
}

/// Recode one sprite/background bitmap, sharing the recoding itself
/// between byte-identical payloads: the raw cache finds (or stores) the
/// one shared raw allocation, and a second cache — keyed by that
/// allocation's identity, valid because `share_pixels` returns the
/// stored `Arc` for duplicates — hands every duplicate the same
/// `CompactPixels`. The recode is deterministic, so this is still exact.
/// Font atlases never pass through here (coverage data, not RGBA).
fn compact_bitmap(
    bitmap: &mut gmdata::sprite::Bitmap,
    cache: &mut BlobCache,
    compacted: &mut HashMap<usize, gmdata::sprite::SharedCompact>,
) {
    let (w, h) = (bitmap.width, bitmap.height);
    // `pixels()` expands any storage form (raw decode, or a lazy blob
    // resolved on this first touch) to the exact stored bytes.
    let shared = share_pixels(cache, w, h, bitmap.pixels());
    let id = Arc::as_ptr(&shared) as *const u8 as usize;
    if let Some(found) = compacted.get(&id) {
        bitmap.storage = gmdata::sprite::PixelStorage::Compact(std::sync::Arc::clone(found));
        return;
    }
    match gmdata::sprite::compact_rgba(w, h, Arc::clone(&shared)) {
        gmdata::sprite::PixelStorage::Compact(c) => {
            compacted.insert(id, Arc::clone(&c));
            bitmap.storage = gmdata::sprite::PixelStorage::Compact(c);
        }
        other => bitmap.storage = other,
    }
}

/// The game decoded straight from the unshuffled payload: every record is
/// decoded as the walk reaches it and dropped, so the container is never
/// materialised a second time beside the game (E4).
pub fn game_from_payload(payload: &[u8]) -> Result<Game, gmdata::container::Error> {
    let mut parts = Parts::default();
    let (header, _) = gmdata::stream::walk(payload, |section, record| {
        parts.push(section, &record);
        Ok(())
    })?;
    Ok(assemble(
        parts.sounds,
        parts.sprites,
        parts.backgrounds,
        parts.scripts,
        parts.fonts,
        parts.objects,
        parts.rooms,
        header.room_order,
        header.word,
        header.constants,
        false,
    ))
}

/// Read one section, keeping its slots: a record with no name is a gap.
fn read_section<T>(
    stream: &Stream,
    section: usize,
    read: impl Fn(&gmdata::stream::Decoded) -> Result<T, gmdata::container::Error>,
) -> Vec<Option<T>> {
    let mut out = Vec::with_capacity(stream.sections[section].records.len());
    for record in &stream.sections[section].records {
        match record.decode() {
            Ok(decoded) => {
                if decoded.name.is_none() {
                    out.push(None);
                } else {
                    // A named record that fails to decode is not an empty
                    // slot: losing it quietly breaks rooms/objects with no
                    // diagnostic, against the repo's ground rule (G1).
                    match read(&decoded) {
                        Ok(value) => out.push(Some(value)),
                        Err(e) => {
                            eprintln!(
                                "mkboot: section {section} record {:?} failed to decode: {e}",
                                decoded.name
                            );
                            out.push(None);
                        }
                    }
                }
            }
            Err(e) => {
                eprintln!("mkboot: section {section} record failed to decode: {e}");
                out.push(None);
            }
        }
    }
    out
}

fn names<T>(slots: &[Option<T>], name: impl Fn(&T) -> &str, into: &mut HashMap<String, f64>) {
    for (i, slot) in slots.iter().enumerate() {
        if let Some(v) = slot {
            into.insert(name(v).to_string(), i as f64);
        }
    }
}

/// Read the container at `path` into a decoded stream.
fn read_stream(path: &std::path::Path) -> Result<Stream, Box<dyn std::error::Error>> {
    let bytes = std::fs::read(path)?;
    let header = find_header(&bytes)?;
    let preamble = find_preamble(&bytes, header)?;
    let payload =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    Ok(parse_stream(&unshuffle(&preamble, payload)?)?)
}

/// Read every section from the executable at `path`.
pub fn load(path: &std::path::Path) -> Result<(Game, Stream), Box<dyn std::error::Error>> {
    let stream = read_stream(path)?;
    let game = game_from_stream(&stream);
    Ok((game, stream))
}

/// Load the game without ever building a `Stream` (E4). The shells never look
/// at the container again (C2), so this is their whole load path: the payload
/// is decoded record by record as it is walked, so the records are never copied
/// out beside the game.
pub fn load_game(path: &std::path::Path) -> Result<Game, Box<dyn std::error::Error>> {
    let bytes = std::fs::read(path)?;
    let header = find_header(&bytes)?;
    let preamble = find_preamble(&bytes, header)?;
    let payload =
        bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    // The file image is dead once its payload has been cut out.
    drop(bytes);
    let payload = unshuffle(&preamble, payload)?;
    Ok(game_from_payload(&payload)?)
}

/// Boot the game, preferring data in this precedence order:
///
/// 1. `explicit` — a path the user named (first CLI argument, env var):
///    a gamedata tree directory, a `.pack` file, or the original exe.
/// 2. The pack embedded at build time (`pack::load_embedded`) — every
///    release binary carries it, so a shipped build always boots with
///    no companion files. Local dev builds without `MONKEYSTORY_PACK`
///    skip this step.
/// 3. `searched` — candidate paths beside the executable (dev trees).
///
/// This is the shells' whole load path (`load_path` remains for probes).
pub fn boot_game(
    explicit: Option<&std::path::Path>,
    searched: &[std::path::PathBuf],
) -> Result<Game, Box<dyn std::error::Error>> {
    if let Some(path) = explicit {
        return load_any(path);
    }
    if pack::has_embedded() {
        return pack::load_embedded();
    }
    let mut last_err: Option<Box<dyn std::error::Error>> = None;
    for path in searched {
        match load_any(path) {
            Ok(game) => return Ok(game),
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err.unwrap_or_else(|| {
        "no game data: this build embeds none (set MONKEYSTORY_PACK at build time)          and no gamedata path was given"
            .into()
    }))
}

/// Load whichever form a path names: a `PKM1` pack file, an extracted
/// gamedata tree directory (`tree::load_tree`) when `index.bin` is
/// present, else the original executable (`load_game`).
pub fn load_any(path: &std::path::Path) -> Result<Game, Box<dyn std::error::Error>> {
    if path.is_file() {
        if let Ok(bytes) = std::fs::read(path) {
            if bytes.starts_with(crate::pack::MAGIC.as_slice()) {
                return crate::pack::load_pack_bytes(&bytes);
            }
        }
    }
    load_path(path)
}

/// Load whichever form a path names: an extracted gamedata tree directory
/// (`tree::load_tree`) when `index.bin` is present, else the original
/// executable (`load_game`). The shells search for the tree first and keep
/// the exe as fallback, so both layouts boot identically.
pub fn load_path(path: &std::path::Path) -> Result<Game, Box<dyn std::error::Error>> {
    if path.is_dir() {
        if tree::is_tree(path) {
            return Ok(tree::load_tree(path)?);
        }
        // Tolerate one level of mis-nesting (a packaging `cp -R` into a
        // pre-created directory lands the tree at `gamedata/gamedata/`,
        // where the outer folder alone is empty): walk down through
        // single-child directories looking for the real tree root.
        let mut dir = path.to_path_buf();
        for _ in 0..3 {
            let mut children = std::fs::read_dir(&dir)?
                .filter_map(|e| e.ok())
                .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
                .map(|e| e.path())
                .collect::<Vec<_>>();
            if children.len() != 1 {
                break;
            }
            let only = children.pop().unwrap();
            if tree::is_tree(&only) {
                eprintln!(
                    "gamedata tree found nested at {}; pass {} directly",
                    only.display(),
                    path.display()
                );
                return Ok(tree::load_tree(&only)?);
            }
            dir = only;
        }
        return Err(format!(
            "{} is a directory but not a gamedata tree (no index.bin); point at the tree folder or the exe",
            path.display()
        ).into());
    }
    load_game(path)
}

/// The decoded game, from a stream that stays alive afterwards (the tests and
/// probes inspect it).
pub fn game_from_stream(stream: &Stream) -> Game {
    let sounds = read_section(stream, SOUNDS, read_sound);
    let sprites = read_section(stream, SPRITES, read_sprite);
    let backgrounds = read_section(stream, BACKGROUNDS, read_background);
    let scripts = read_section(stream, SCRIPTS, read_script);
    let fonts = read_section(stream, FONTS, gmdata::font::read);
    let objects = read_section(stream, OBJECTS, read_object);
    let rooms: Vec<Option<Arc<Room>>> = read_section(stream, ROOMS, read_room)
        .into_iter()
        .map(|room| room.map(Arc::new))
        .collect();
    assemble(
        sounds,
        sprites,
        backgrounds,
        scripts,
        fonts,
        objects,
        rooms,
        stream.room_order.clone(),
        stream.word,
        stream.constants.clone(),
        true,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn assemble(
    sounds: Vec<Option<Sound>>,
    sprites: Vec<Option<Sprite>>,
    backgrounds: Vec<Option<Background>>,
    scripts: Vec<Option<gmdata::script::Script>>,
    fonts: Vec<Option<gmdata::font::Font>>,
    objects: Vec<Option<gmdata::object::Object>>,
    rooms: Vec<Option<Arc<Room>>>,
    room_order: Vec<u32>,
    word: u32,
    constants: Vec<(String, String)>,
    dedup: bool,
) -> Game {
    let (mut sounds, mut sprites, mut backgrounds) = (sounds, sprites, backgrounds);
    if dedup {
        dedup_payloads(&mut sounds, &mut sprites, &mut backgrounds);
    }
    let mut resources = HashMap::new();
    names(&sounds, |s| &s.name, &mut resources);
    names(&sprites, |s| &s.name, &mut resources);
    names(&backgrounds, |b| &b.name, &mut resources);
    names(&scripts, |s| &s.name, &mut resources);
    names(&fonts, |f| &f.name, &mut resources);
    names(&objects, |o| &o.name, &mut resources);
    names(&rooms, |r| &r.name, &mut resources);

    Game {
        sounds,
        sprites,
        backgrounds,
        scripts,
        fonts,
        objects,
        rooms,
        room_order,
        game_id: word,
        resources,
        constants,
        collision_table: OnceLock::new(),
        sound_table: OnceLock::new(),
        scripts_cache: OnceLock::new(),
        facing_pairs: OnceLock::new(),
        fonts_cache: OnceLock::new(),
        object_events: OnceLock::new(),
        resource_map: OnceLock::new(),
        sprite_name_map: OnceLock::new(),
        sound_name_map: OnceLock::new(),
        constants_map: OnceLock::new(),
    }
}

impl Game {
    /// The resource name table, built once for the game (C8).
    pub fn resources_shared(&self) -> Arc<HashMap<String, f64>> {
        Arc::clone(
            self.resource_map
                .get_or_init(|| Arc::new(self.resources.clone())),
        )
    }

    /// Sprite slot→name, built once for the game (C8).
    pub fn sprite_names_shared(&self) -> Arc<BTreeMap<i32, String>> {
        Arc::clone(self.sprite_name_map.get_or_init(|| {
            Arc::new(
                self.sprites
                    .iter()
                    .enumerate()
                    .filter_map(|(slot, s)| s.as_ref().map(|s| (slot as i32, s.name.clone())))
                    .collect(),
            )
        }))
    }

    /// Sound slot→name, built once for the game (C8).
    pub fn sound_names_shared(&self) -> Arc<BTreeMap<i32, String>> {
        Arc::clone(self.sound_name_map.get_or_init(|| {
            Arc::new(
                self.sounds
                    .iter()
                    .enumerate()
                    .filter_map(|(slot, s)| s.as_ref().map(|s| (slot as i32, s.name.clone())))
                    .collect(),
            )
        }))
    }

    /// The runner's constants plus the game's own section, resolved once and
    /// shared by every room's world (C8). Resolution order matches the old
    /// per-world loop: numeric literals first, then the built-in constants.
    pub fn constants_shared(&self) -> Arc<HashMap<String, f64>> {
        Arc::clone(self.constants_map.get_or_init(|| {
            let mut table = gmrt::constants::table();
            for (name, value) in &self.constants {
                let resolved = value
                    .parse::<f64>()
                    .ok()
                    .or_else(|| table.get(value).copied())
                    .unwrap_or(0.0);
                table.insert(name.clone(), resolved);
            }
            Arc::new(table)
        }))
    }

    /// Drop this Game's own references to the heavy payloads, once the
    /// texture table, the sound table and a first world have been built
    /// from it. The runtime works from those shared tables; `world_with`
    /// still reads sprite metadata (first frame's size, origin, masks,
    /// frame count) on every room change, so frames keep their dimensions
    /// and count and only the pixel handles go. Backgrounds are drawn from
    /// the background table and the room records, never from here.
    ///
    /// The bytes are shared (`Arc`), so this frees only what nothing else
    /// holds — but it stops `Game` pinning the whole decoded set for the
    /// session, and it must be called only after the tables exist:
    /// `textures()`/`backgrounds()` and the first `world_with` read the
    /// pixels. Returns nothing; the freed amount is whatever the last
    /// other reference was.
    pub fn shed_payloads(&mut self) {
        for s in self.sprites.iter_mut().flatten() {
            for f in s.frames.iter_mut() {
                f.shed();
            }
        }
        for b in self.backgrounds.iter_mut().flatten() {
            b.bitmap.shed();
        }
        for s in self.sounds.iter_mut().flatten() {
            s.audio = None;
        }
    }

    /// The object event trees, built once and shared by every room's world
    /// (C4). Empty slots get an empty tree so indexes still line up.
    pub fn object_events(&self) -> &[Arc<Vec<gmdata::object::Event>>] {
        self.object_events.get_or_init(|| {
            self.objects
                .iter()
                .map(|o| match o {
                    Some(o) => Arc::new(o.events.clone()),
                    None => Arc::new(Vec::new()),
                })
                .collect()
        })
    }
}

/// The slot a room's name names.
pub fn room_slot(game: &Game, name: &str) -> Option<usize> {
    game.rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == name).unwrap_or(false))
}

/// Build a world: objects by slot, sprites by slot, the room's instances, and
/// the game's scripts compiled. A script that does not parse fails the load:
/// the runner would have failed the same way when it compiled at startup.
pub fn world(game: &Game, room: &Room) -> Result<World, Box<dyn std::error::Error>> {
    world_with(game, room, Vec::new())
}

/// A world for `room`, with the persistent instances the previous room carried.
pub fn world_with(
    game: &Game,
    room: &Room,
    carried: Vec<gmrt::instance::Instance>,
) -> Result<World, Box<dyn std::error::Error>> {
    let mut w = World::default();
    // The game-wide `room` variable is the slot this room occupies. Every
    // caller that builds a world from a room (the desktop shell, mobile, and
    // the tests) needs it for room_restart / room_goto_next / room's own
    // reads; deriving it here keeps the hand-built worlds from reading 0.
    w.current_room = room_slot(game, &room.name).map(|slot| slot as i32);
    w.room_width = room.width;
    w.room_height = room.height;
    // The room's own tiles, depths included: the draw pass sorts them with
    // the instances (CTile+0x28 is the runner's per-tile depth).
    w.tiles = tiles(room);
    // The room order is a permutation of the room table, so the port cannot
    // infer "next room" from an index.
    w.room_order = game.room_order.iter().map(|r| *r as i32).collect();
    w.views = gmrt::view::Views::from_room(room);
    // An object's identity is its slot, so gaps keep their position: a gap gets
    // a definition no instance can use (no sprite, no events, no parent).
    let shared_events = game.object_events();
    for (slot, o) in game.objects.iter().enumerate() {
        let d = match o {
            Some(o) => {
                let mut d = ObjectDef::from_shared_events(
                    o.name.clone(),
                    o,
                    Arc::clone(&shared_events[slot]),
                );
                d.sprite = o.f04 as i32;
                d
            }
            None => ObjectDef::from_record(format!("obj{slot}"), &empty_object(), 0.0),
        };
        w.objects.push(d);
    }
    // One name index for `with("Name")`, `Object.field` and resource lookups.
    w.object_by_name = game
        .objects
        .iter()
        .enumerate()
        .filter_map(|(slot, o)| o.as_ref().map(|o| (o.name.clone(), slot)))
        .collect();
    // The object table is identical in every room. Build the pair reference
    // table once for the game and share it with each room's world, so the
    // collision phase is a bitset lookup rather than an event scan per live
    // pair (and so a later room cannot drift to a different rule).
    let table = game
        .collision_table
        .get_or_init(|| Arc::new(gmrt::collision_table::CollisionTable::from_defs(&w.objects)))
        .clone();
    w.collision_table = Some(table);
    for (slot, s) in game.sprites.iter().enumerate() {
        let Some(s) = s else { continue };
        let first = s.frames.first();
        w.sprites.insert(
            slot as i32,
            SpriteInfo {
                width: first.map(|f| f.width as f64).unwrap_or(0.0),
                height: first.map(|f| f.height as f64).unwrap_or(0.0),
                xorigin: s.origin.0 as f64,
                yorigin: s.origin.1 as f64,
                masks: s
                    .masks
                    .iter()
                    .map(|m| MaskData {
                        width: m.width as usize,
                        height: m.height as usize,
                        left: m.left as f64,
                        top: m.top as f64,
                        right: m.right as f64,
                        bottom: m.bottom as f64,
                        pixels: m.pixels.clone(),
                    })
                    .collect(),
                frames: s.frames.len().max(1),
            },
        );
    }
    // The id counter is game-wide: carried persistent instances already hold
    // ids above the fresh World's 100001 base. Bump it before the room's own
    // instances are created, or a persistent keeper and a new room instance can
    // receive the same id (the carried one wins every get_ref and the newborn
    // becomes unreachable).
    if let Some(next) = carried.iter().map(|i| i.id.saturating_add(1)).max() {
        w.next_id = w.next_id.max(next);
    }
    // A persistent instance replaces the destination room's own record of the
    // same object. The runner marks those room instances (+0x108) and skips
    // their Create when a carried instance of the object exists
    // (FUN_0053dcf8), so returning to a room that lists the player does not
    // leave the old player and the room's new player side by side.
    let carried_objects: std::collections::BTreeSet<usize> =
        carried.iter().map(|i| i.object).collect();
    for inst in &room.instances {
        let obj = inst.fields[2] as usize;
        if obj >= w.objects.len() {
            continue;
        }
        if carried_objects.contains(&obj) {
            continue;
        }
        // A gap slot is not an object: the record says so by having no events
        // and no name, and an instance in one is a data error, not a loss.
        if game.objects.get(obj).map(|o| o.is_none()).unwrap_or(true) {
            continue;
        }
        let id = w.create(obj);
        if let Ok(mut entry) = w.get(id) {
            // fields[0]/[1] are already the runner's signed x/y (room.rs).
            entry.x = inst.fields[0] as f64;
            entry.y = inst.fields[1] as f64;
            // The room position is where `action_move_start` returns to.
            entry.xstart = entry.x;
            entry.ystart = entry.y;
            // The runner's CInstance ctor (FUN_004ab45c) seeds
            // xprevious/yprevious with the spawn position too — a collision or
            // place_meeting during Create/Room Start reads the spawn position,
            // not (0,0).
            entry.xprevious = entry.x;
            entry.yprevious = entry.y;
        }
    }
    w.restore_persistent(carried);
    // Sounds are keyed by name because that is how the GML reaches them after
    // the name-to-slot step above.
    // The slot→name maps and resource table are identical in every world; a
    // room change now shares one `Arc` each instead of cloning every entry (C8).
    w.sprite_names = gmrt::world::Shared::shared(game.sprite_names_shared());
    w.sound_names = gmrt::world::Shared::shared(game.sound_names_shared());
    // Build the table once and share it: every room change used to clone the
    // audio records, copy their bytes into a new table, and keep both alive.
    let table = match game.sound_table.get() {
        Some(table) => Arc::clone(table),
        None => {
            let sounds: Vec<Sound> = game.sounds.iter().flatten().cloned().collect();
            let table = Arc::new(gmsnd::table::Table::from_sounds(&sounds));
            let _ = game.sound_table.set(Arc::clone(&table));
            table
        }
    };
    w.sounds = table;
    w.resources = gmrt::world::Shared::shared(game.resources_shared());
    w.game_id = game.game_id;
    // The game's own constants are values, not variables: resolve numeric
    // literals and the runner's colour/key constants (`back_color=c_dkgray`)
    // into the same table the GML variable lookup already consults.
    w.constants = gmrt::world::Shared::shared(game.constants_shared());
    // Parse the script table once for the game. The programs are identical in
    // every room, and a fresh parse per room entry was load-time work nobody
    // measured.
    if let Some(cached) = game.scripts_cache.get() {
        w.scripts = std::rc::Rc::clone(cached);
    } else {
        let mut map = HashMap::new();
        for script in game.scripts.iter().flatten() {
            let program = gmvm::parser::parse(&script.source)
                .map_err(|e| format!("script {:?}: {e}", script.name))?;
            map.insert(script.name.clone(), std::rc::Rc::new(program));
        }
        let compiled = std::rc::Rc::new(map);
        let _ = game.scripts_cache.set(std::rc::Rc::clone(&compiled));
        w.scripts = compiled;
    }
    // The facing pairs read only the sprite names/sizes and the object event
    // trees, both fixed for the game; derive them on the first room and share.
    match game.facing_pairs.get() {
        Some(pairs) => w.facing_pairs = Arc::clone(pairs),
        None => {
            w.index_facing_sprites();
            let _ = game.facing_pairs.set(Arc::clone(&w.facing_pairs));
        }
    }
    // The objects' alarm registrations are fixed for the room; the alarm
    // phase runs twelve lookups per frame from this table instead of walking
    // every object's parent chain twelve times.
    w.index_alarm_objects();
    Ok(w)
}

fn empty_object() -> Object {
    Object {
        name: String::new(),
        f04: 0,
        f08: false,
        f09: false,
        f0c: 0,
        f10: false,
        f14: 0,
        f18: 0,
        events: Vec::new(),
    }
}

/// A world for `room` that has been through the game's own boot: the runner
/// creates the FIRST room's instances (the room order's head, the title
/// screen), and that room's Game Start (Other, kind 2) events run — `Prep`
/// sets `lives = 1`, `health = 100`, `score = 0`. Those are game globals, so
/// they carry into every later room; the title's instances do not (none of
/// the title objects are persistent). A world built straight into a play room
/// without this step reads `lives = 0`, which opens the game's own anticheat
/// gates (`draw.bars`: `if lives < 1` spawns Antihackr every step — the
/// splash, the -9999999 score, and the game_save spam).
/// The globals the game's own Game Start leaves behind, taken from the room
/// order's head. A debug launch that starts directly in a later room must use
/// these, not run Game Start against the later room's instances: `Prep` lives in
/// the title room, so without it a direct launch reads `lives = 0` and opens
/// `draw.bars`' anticheat gate (two Antihackr splashes every step, a -9999999
/// score and a `game_save` per step).
pub fn game_globals(
    game: &Game,
) -> Result<
    (
        f64,
        f64,
        f64,
        std::collections::HashMap<String, gmvm::value::Value>,
    ),
    Box<dyn std::error::Error>,
> {
    let head = game.room_order.first().copied().unwrap_or(0) as usize;
    let title = game
        .rooms
        .get(head)
        .and_then(|r| r.as_ref())
        .ok_or("the room order's head names no room")?;
    let mut boot = world(game, title)?;
    game_start(&mut boot)?;
    Ok((boot.lives, boot.score, boot.health, boot.globals.clone()))
}

pub fn booted_world(game: &Game, room: &Room) -> Result<World, Box<dyn std::error::Error>> {
    let boot = boot_once(game)?;
    booted_world_with(game, room, &boot)
}

/// The head room's Game Start, computed once: the game-wide globals and the
/// three HUD counters it owns.
///
/// Every `booted_world` call used to re-create the title room and re-run its
/// Game Start. The sweep boots one world per room, so that was the same title
/// boot 78 times (E5).
pub struct BootState {
    globals: std::collections::HashMap<String, gmvm::value::Value>,
    lives: f64,
    score: f64,
    health: f64,
}

/// Run the head room's Game Start once, for reuse across rooms.
pub fn boot_once(game: &Game) -> Result<BootState, Box<dyn std::error::Error>> {
    let head = game.room_order.first().copied().unwrap_or(0) as usize;
    let title = game
        .rooms
        .get(head)
        .and_then(|r| r.as_ref())
        .ok_or("the room order's head names no room")?;
    let mut boot = world(game, title)?;
    game_start(&mut boot)?;
    Ok(BootState {
        globals: boot.globals.clone(),
        lives: boot.lives,
        score: boot.score,
        health: boot.health,
    })
}

/// A booted room using a Game Start that has already run.
pub fn booted_world_with(
    game: &Game,
    room: &Room,
    boot: &BootState,
) -> Result<World, Box<dyn std::error::Error>> {
    let mut w = world(game, room)?;
    // The head room's Game Start owns the game-wide globals (the title's
    // load/sound/control setup writes them), not just the three HUD counters.
    // Dropping them here made a booted non-title room run with half the title's
    // state.
    w.globals = boot.globals.clone();
    w.lives = boot.lives;
    w.score = boot.score;
    w.health = boot.health;
    Ok(w)
}

/// Start a room the way `FUN_0053dcf8` does: every instance's Create event
/// (group 0) in slot order, then the room's own creation code, then Room Start
/// (Other, kind 4).
///
/// The event ids are GM's own: group is the event family the matcher
/// (`FUN_004b0234`) indexes at node+0x1c, kind is the sub-event. Other's kinds
/// are, from the runner's own label table: 0 Outside Room, 1 Intersect Boundary,
/// 2 Game Start, 3 Game End, 4 Room Start, 5 Room End, 6 No More Lives,
/// 7 Animation End, 8 End Of Path, 9 No More Health, 10..25 User Defined.
pub fn start(world: &mut World, room: &Room) -> Result<(), gmvm::error::Error> {
    start_with(world, room, false)
}

/// Start a room, with `game_start` controlling the Game Start event. The
/// runner (`FUN_0053dcf8`) dispatches, in order: every instance's Create
/// event, then Game Start (7,2) — only when creating the game's FIRST room's
/// instances — then the room's creation code, then Room Start (7,4).
pub fn start_with(
    world: &mut World,
    room: &Room,
    game_start: bool,
) -> Result<(), gmvm::error::Error> {
    // The runner's room loader clears the keyboard and mouse tables first
    // (`FUN_0053dcf8` -> `FUN_00513eb8`), before any Create or Room Start
    // event runs.
    world.reset_input();
    // Persistent instances carried in from the previous room do not run
    // Create again: FUN_0053dcf8 only runs it for entries whose +0x108 flag is
    // clear, and it sets that flag on everything the carried list matched.
    let restored = world.take_restored();
    let ids: Vec<i32> = world.live().map(|i| i.id).collect();
    for id in ids {
        if restored.contains(&id) {
            continue;
        }
        // An earlier Create may have destroyed a later room instance.
        if world.get_ref(id).is_some() {
            world.dispatch_event(id, 0, 0)?;
        }
    }
    if game_start {
        let ids: Vec<i32> = world.live().map(|i| i.id).collect();
        for id in ids {
            if world.get_ref(id).is_some() {
                world.dispatch_event(id, 7, 2)?;
            }
        }
    }
    if !room.creation_code.is_empty() {
        world.run_code(&room.creation_code)?;
    }
    let ids: Vec<i32> = world.live().map(|i| i.id).collect();
    for id in ids {
        if world.get_ref(id).is_some() {
            world.dispatch_event(id, 7, 4)?;
        }
    }
    // No spawn settling: the runner keeps the room records' authored
    // coordinates even when a monster mask overlaps the platform.
    Ok(())
}

/// Game Start (Other, kind 2). Kept for callers that dispatch it separately.
pub fn game_start(world: &mut World) -> Result<(), gmvm::error::Error> {
    let ids: Vec<i32> = world.live().map(|i| i.id).collect();
    for id in ids {
        if world.get_ref(id).is_some() {
            world.dispatch_event(id, 7, 2)?;
        }
    }
    Ok(())
}

/// End the room the way `FUN_0053e270` does: Room End (Other, kind 5) to every
/// live instance, optionally Game End (7,3) when quitting — and nothing else.
/// The runner fires NO Destroy events at room end; it carries the persistent
/// instances out by direct copy.
pub fn end_room(world: &mut World, quitting: bool) -> Result<(), gmvm::error::Error> {
    let ids: Vec<i32> = world.live().map(|i| i.id).collect();
    for id in ids {
        if world.get_ref(id).is_some() {
            world.dispatch_event(id, 7, 5)?;
        }
    }
    if quitting {
        let ids: Vec<i32> = world.live().map(|i| i.id).collect();
        for id in ids {
            if world.get_ref(id).is_some() {
                world.dispatch_event(id, 7, 3)?;
            }
        }
    }
    Ok(())
}

/// Sprite textures by slot, every sub-image.
pub fn textures(game: &Game) -> BTreeMap<i32, Vec<Texture>> {
    let mut out = BTreeMap::new();
    for (slot, s) in game.sprites.iter().enumerate() {
        let Some(s) = s else { continue };
        let frames: Vec<Texture> = (0..s.frames.len())
            .filter_map(|k| texture_from_sprite(s, k))
            .collect();
        out.insert(slot as i32, frames);
    }
    out
}

/// Background textures by slot, for tiles and background layers.
pub fn backgrounds(game: &Game) -> BTreeMap<u32, Texture> {
    let mut out = BTreeMap::new();
    for (slot, b) in game.backgrounds.iter().enumerate() {
        let Some(b) = b else { continue };
        out.insert(slot as u32, Texture::from_bitmap(&b.bitmap));
    }
    out
}

/// Fonts by slot, for the text the Draw events place.
pub fn fonts(game: &Game) -> BTreeMap<i32, Arc<gmdata::font::Font>> {
    if let Some(cached) = game.fonts_cache.get() {
        return cached.clone();
    }
    let mut out = BTreeMap::new();
    for (slot, f) in game.fonts.iter().enumerate() {
        if let Some(f) = f {
            out.insert(slot as i32, Arc::new(f.clone()));
        }
    }
    let _ = game.fonts_cache.set(out.clone());
    out
}

/// Room tiles as the renderer wants them: x, y, background, sx, sy, w, h,
/// depth. The runner keeps a per-tile depth (CTile+0x28, a double the loader
/// fills with a signed int→double widening), and the port's draw must sort
/// by it like the runner's own draw list does.
pub fn tiles(room: &Room) -> Vec<gmrt::world::TileRow> {
    room.tiles
        .iter()
        .map(|t| {
            (
                t.0[0] as i32 as i64,
                t.0[1] as i32 as i64,
                t.0[2],
                t.0[3],
                t.0[4],
                t.0[5],
                t.0[6],
                t.0[7] as i32 as f64,
            )
        })
        .collect()
}
