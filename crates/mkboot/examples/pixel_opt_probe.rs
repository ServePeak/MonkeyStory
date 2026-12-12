//! Pixel-art RAM probe over the real loaded `Game` (read-only).
//!
//! Measures, losslessly-implementable options only:
//! 1. palette/indexed storage in RAM (per-frame colour counts, packed bits),
//! 2. cropping fully-transparent borders (with the offset kept),
//! 3. how much of the sprite set each room *statically* references
//!    (room instances -> object -> its sprite slot), against the whole set.
//!
//! Run: cargo run -p mkboot --example pixel_opt_probe -- gamedata
use std::collections::{BTreeMap, HashMap, HashSet};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "gamedata".into());
    let game = mkboot::load_path(std::path::Path::new(&dir))?;

    // Distinct sprite frames by shared allocation (loader dedups them).
    let mut frames: Vec<&gmdata::sprite::Bitmap> = Vec::new();
    let mut seen: HashSet<usize> = HashSet::new();
    for s in game.sprites.iter().flatten() {
        for f in &s.frames {
            if seen.insert(f.storage.identity()) {
                frames.push(f);
            }
        }
    }
    let distinct_bytes: u64 = frames.iter().map(|f| f.pixels().len() as u64).sum();
    println!(
        "distinct frames={} rgba_bytes={distinct_bytes}",
        frames.len()
    );

    // 1. Palette sizes.
    let mut hist: BTreeMap<usize, (usize, u64)> = BTreeMap::new(); // colours -> (frames, px)
    let (mut idx8, mut packed, mut pal_bytes, mut pal_frames) = (0u64, 0u64, 0u64, 0u64);
    let mut nonpal_bytes = 0u64;
    let mut mid_alpha_px = 0u64;
    let mut total_px = 0u64;
    let mut binary_alpha_frames = 0u64;
    for f in &frames {
        let px = (f.width as u64) * (f.height as u64);
        total_px += px;
        let mut colours: HashSet<u32> = HashSet::new();
        let mut binary = true;
        for c in f.pixels().chunks_exact(4) {
            colours.insert(u32::from_le_bytes([c[0], c[1], c[2], c[3]]));
            if c[3] != 0 && c[3] != 255 {
                binary = false;
                mid_alpha_px += 1;
            }
        }
        if binary {
            binary_alpha_frames += 1;
        }
        let n = colours.len();
        let bucket = if n <= 2 {
            2
        } else if n <= 4 {
            4
        } else if n <= 16 {
            16
        } else if n <= 256 {
            256
        } else {
            257
        };
        let e = hist.entry(bucket).or_default();
        e.0 += 1;
        e.1 += px;
        if n <= 256 {
            pal_frames += 1;
            pal_bytes += n as u64 * 4;
            idx8 += px + n as u64 * 4;
            let bits: u64 = match n {
                0 | 1 => 1,
                2 => 1,
                3..=4 => 2,
                5..=16 => 4,
                _ => 8,
            };
            packed += px * bits / 8 + n as u64 * 4;
        } else {
            nonpal_bytes += f.pixels().len() as u64;
        }
    }
    println!("palette buckets (<=colours: frames, px): {hist:?}");
    println!(
        "palette-able frames={pal_frames} palette_bytes={pal_bytes} indexed8_total={idx8} \
         packed_bits_total={packed} non-palette RGBA={nonpal_bytes}"
    );
    println!(
        "indexed8+nonpal={} packed+nonpal={} (vs RGBA {distinct_bytes})",
        idx8 + nonpal_bytes,
        packed + nonpal_bytes
    );
    println!(
        "alpha: binary-alpha frames={binary_alpha_frames}/{} mid-alpha px={mid_alpha_px}/{total_px}",
        frames.len()
    );

    // 2. Crop fully-transparent borders (alpha == 0 rows/cols).
    let (mut crop_bytes, mut kept_px) = (0u64, 0u64);
    for f in &frames {
        let (w, h) = (f.width as usize, f.height as usize);
        if w == 0 || h == 0 {
            continue;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0usize, 0usize);
        let mut any = false;
        for y in 0..h {
            for x in 0..w {
                if f.pixels()[(y * w + x) * 4 + 3] != 0 {
                    any = true;
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x);
                    y1 = y1.max(y);
                }
            }
        }
        if any {
            let area = ((x1 - x0 + 1) * (y1 - y0 + 1)) as u64;
            kept_px += area;
            crop_bytes += area * 4;
        }
    }
    println!(
        "crop: kept_px={kept_px}/{total_px} ({:.1}%) cropped_RGBA={crop_bytes}",
        100.0 * kept_px as f64 / total_px.max(1) as f64
    );

    // 2b. Combined: indexed8 (or RGBA) of the cropped frame.
    let (mut comb_pal, mut comb_rgba) = (0u64, 0u64);
    for f in &frames {
        let (w, h) = (f.width as usize, f.height as usize);
        if w == 0 || h == 0 {
            continue;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0usize, 0usize);
        let mut any = false;
        let mut colours: HashSet<u32> = HashSet::new();
        for y in 0..h {
            for x in 0..w {
                let c = &f.pixels()[(y * w + x) * 4..(y * w + x) * 4 + 4];
                if c[3] != 0 {
                    any = true;
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x);
                    y1 = y1.max(y);
                    colours.insert(u32::from_le_bytes([c[0], c[1], c[2], c[3]]));
                }
            }
        }
        if !any {
            continue;
        }
        let area = ((x1 - x0 + 1) * (y1 - y0 + 1)) as u64;
        if colours.len() <= 256 {
            comb_pal += area + colours.len() as u64 * 4;
        } else {
            comb_rgba += area * 4;
        }
    }
    let comb = comb_pal + comb_rgba;
    println!("combined crop+indexed8: palette={comb_pal} rgba={comb_rgba} total={comb} (vs RGBA {distinct_bytes})");
    // 3. Static per-room usage: room instance objects -> their sprite slots.
    let sprite_bytes = |slot: usize| -> u64 {
        let mut seen: HashSet<usize> = HashSet::new();
        let mut bytes = 0u64;
        if let Some(Some(s)) = game.sprites.get(slot) {
            for f in &s.frames {
                if seen.insert(f.storage.identity()) {
                    bytes += f.pixels().len() as u64;
                }
            }
        }
        bytes
    };
    let obj_sprite = |obj: usize| -> Option<usize> {
        game.objects
            .get(obj)
            .and_then(|o| o.as_ref())
            .map(|o| o.f04 as usize)
    };
    let mut all_obj_sprites: HashSet<usize> = HashSet::new();
    for o in game.objects.iter().flatten() {
        all_obj_sprites.insert(o.f04 as usize);
    }
    let mut union_bytes = 0u64;
    let mut seen_all: HashSet<usize> = HashSet::new();
    for slot in &all_obj_sprites {
        if let Some(Some(s)) = game.sprites.get(*slot) {
            for f in &s.frames {
                if seen_all.insert(f.storage.identity()) {
                    union_bytes += f.pixels().len() as u64;
                }
            }
        }
    }
    println!(
        "sprites referenced by any object f04: {}/907 distinct bytes={union_bytes}",
        all_obj_sprites.len()
    );

    let mut per_room: Vec<(u64, String, usize, usize)> = Vec::new(); // bytes, name, sprites, instances
    for r in game.rooms.iter().flatten() {
        let mut slots: HashSet<usize> = HashSet::new();
        for inst in &r.instances {
            if let Some(sp) = obj_sprite(inst.fields[2] as usize) {
                slots.insert(sp);
            }
        }
        for v in &r.views {
            if v.object >= 0 {
                if let Some(sp) = obj_sprite(v.object as usize) {
                    slots.insert(sp);
                }
            }
        }
        let mut bytes = 0u64;
        let mut seen_r: HashSet<usize> = HashSet::new();
        for slot in &slots {
            if let Some(Some(s)) = game.sprites.get(*slot) {
                for f in &s.frames {
                    if seen_r.insert(f.storage.identity()) {
                        bytes += f.pixels().len() as u64;
                    }
                }
            }
        }
        per_room.push((bytes, r.name.clone(), slots.len(), r.instances.len()));
    }
    per_room.sort();
    let n = per_room.len();
    let at = |p: f64| per_room[((n as f64 * p) as usize).min(n - 1)].0;
    println!(
        "rooms={n} direct-sprite bytes: min={} p25={} median={} p75={} p95={} max={}",
        per_room[0].0,
        at(0.25),
        at(0.5),
        at(0.75),
        at(0.95),
        per_room[n - 1].0
    );
    if let Some((head, _)) = game
        .rooms
        .get(game.room_order.first().copied().unwrap_or(0) as usize)
        .and_then(|r| r.as_ref())
        .map(|r| (r.clone(), ()))
    {
        let _ = head;
    }
    let head_slot = game.room_order.first().copied().unwrap_or(0) as usize;
    if let Some(Some(r)) = game.rooms.get(head_slot) {
        let mut slots: HashSet<usize> = HashSet::new();
        for inst in &r.instances {
            if let Some(sp) = obj_sprite(inst.fields[2] as usize) {
                slots.insert(sp);
            }
        }
        let b: u64 = slots.iter().map(|s| sprite_bytes(*s)).sum();
        println!(
            "head room {:?}: {} instances, {} direct sprites, ~{b} frame bytes (per-slot sum, no cross-slot dedup)",
            r.name,
            r.instances.len(),
            slots.len()
        );
    }
    let mut bg_tot: HashMap<u32, u64> = HashMap::new();
    for (slot, b) in game.backgrounds.iter().enumerate() {
        if let Some(b) = b {
            bg_tot.insert(slot as u32, b.bitmap.pixels().len() as u64);
        }
    }
    let bg_bytes: u64 = bg_tot.values().sum();
    println!("backgrounds distinct(pixels by slot) bytes={bg_bytes}");
    Ok(())
}
