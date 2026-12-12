use std::collections::HashMap;
use std::hash::Hasher;

#[derive(Default)]
struct FastHasher(u64);
impl Hasher for FastHasher {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x0100_0000_01b3);
        }
    }
    fn write_u8(&mut self, n: u8) {
        self.write(&[n]);
    }
}
fn hash(bytes: &[u8]) -> u64 {
    let mut h = FastHasher(0xcbf29ce484222325);
    h.write(bytes);
    h.finish()
}

fn main() {
    let exe = std::env::var("MONKEYSTORY_EXE").unwrap();
    let game = mkboot::load_game(std::path::Path::new(&exe)).unwrap();
    // Sprites
    let mut total_sprite_px = 0u64;
    let mut frames = 0u64;
    let mut by_hash: HashMap<u64, Vec<(usize, usize)>> = HashMap::new();
    let mut mask_bits = 0u64;
    let mut dup_sprite_slots: Vec<(usize, String)> = Vec::new();
    let mut seen_slot_hash: HashMap<u64, usize> = HashMap::new();
    for (slot, s) in game.sprites.iter().enumerate() {
        let Some(s) = s else { continue };
        let mut slot_hash_data = Vec::new();
        for (fi, f) in s.frames.iter().enumerate() {
            frames += 1;
            total_sprite_px += f.pixels().len() as u64;
            let h = hash(&f.pixels());
            by_hash.entry(h).or_default().push((slot, fi));
            slot_hash_data.extend_from_slice(&f.pixels());
            slot_hash_data.push(f.width as u8);
            slot_hash_data.push(f.height as u8);
        }
        for m in &s.masks {
            mask_bits += m.pixels.len() as u64;
        }
        let sh = hash(&slot_hash_data);
        if let Some(&prev) = seen_slot_hash.get(&sh) {
            dup_sprite_slots.push((slot, format!("dup of {prev} {}", s.name)));
        } else {
            seen_slot_hash.insert(sh, slot);
        }
    }
    let mut dup_bytes = 0u64;
    let mut dup_groups = 0u64;
    let mut dup_frames = 0u64;
    for (h, locs) in &by_hash {
        if locs.len() > 1 {
            // verify actual equality for first vs others (hash collision unlikely)
            dup_groups += 1;
            dup_frames += (locs.len() - 1) as u64;
            let (s0, f0) = locs[0];
            let first = game.sprites[s0].as_ref().unwrap().frames[f0].pixels();
            let one = first.len() as u64;
            // only count if truly equal
            let eq = locs
                .iter()
                .all(|&(s, f)| game.sprites[s].as_ref().unwrap().frames[f].pixels() == first);
            if eq {
                dup_bytes += one * (locs.len() - 1) as u64;
            }
            let _ = h;
        }
    }
    println!("sprites: frames={frames} px_bytes={total_sprite_px} dup_groups={dup_groups} dup_extra_frames={dup_frames} dup_bytes_saveable={dup_bytes} mask_pixels={mask_bits} mask_packed_bytes={} dup_slots={:?}", mask_bits/8, &dup_sprite_slots[..dup_sprite_slots.len().min(10)]);
    // Backgrounds
    let mut bg_total = 0u64;
    let mut bg_hash: HashMap<u64, Vec<usize>> = HashMap::new();
    for (slot, b) in game.backgrounds.iter().enumerate() {
        let Some(b) = b else { continue };
        bg_total += b.bitmap.pixels().len() as u64;
        bg_hash
            .entry(hash(&b.bitmap.pixels()))
            .or_default()
            .push(slot);
    }
    let mut bg_dup = 0u64;
    for locs in bg_hash.values() {
        if locs.len() > 1 {
            let first = game.backgrounds[locs[0]].as_ref().unwrap().bitmap.pixels();
            if locs
                .iter()
                .all(|&s| game.backgrounds[s].as_ref().unwrap().bitmap.pixels() == first)
            {
                bg_dup += first.len() as u64 * (locs.len() - 1) as u64;
            }
        }
    }
    println!(
        "backgrounds: total={bg_total} dup_saveable={bg_dup} groups={}",
        bg_hash.values().filter(|v| v.len() > 1).count()
    );
    // Sounds
    let mut snd_total = 0u64;
    let mut snd_hash: HashMap<u64, Vec<usize>> = HashMap::new();
    for (slot, s) in game.sounds.iter().enumerate() {
        let Some(s) = s else { continue };
        if let Some(a) = &s.audio {
            snd_total += a.len() as u64;
            snd_hash.entry(hash(a)).or_default().push(slot);
        }
    }
    let mut snd_dup = 0u64;
    for locs in snd_hash.values() {
        if locs.len() > 1 {
            let first = game.sounds[locs[0]]
                .as_ref()
                .unwrap()
                .audio
                .as_ref()
                .unwrap();
            if locs
                .iter()
                .all(|&s| game.sounds[s].as_ref().unwrap().audio.as_ref().unwrap() == first)
            {
                snd_dup += first.len() as u64 * (locs.len() - 1) as u64;
            }
        }
    }
    println!(
        "sounds: total={snd_total} dup_saveable={snd_dup} groups={}",
        snd_hash.values().filter(|v| v.len() > 1).count()
    );
    // Zero/alpha stats for sprite frames
    let mut alpha0 = 0u64;
    let mut total_px = 0u64;
    let mut rgb_zero_alpha255 = 0u64;
    for s in game.sprites.iter().flatten() {
        for f in &s.frames {
            total_px += (f.pixels().len() / 4) as u64;
            for px in f.pixels().chunks_exact(4) {
                if px[3] == 0 {
                    alpha0 += 1;
                    if px[0] == 0 && px[1] == 0 && px[2] == 0 {
                        rgb_zero_alpha255 += 1;
                    }
                }
            }
        }
    }
    println!("sprite pixels total={total_px} alpha0={alpha0} ({:.1}%) of which RGB=0: {rgb_zero_alpha255}", 100.0*alpha0 as f64/total_px.max(1) as f64);
    // BGs alpha
    let mut bg_alpha0 = 0u64;
    let mut bg_px = 0u64;
    for b in game.backgrounds.iter().flatten() {
        bg_px += (b.bitmap.pixels().len() / 4) as u64;
        for px in b.bitmap.pixels().chunks_exact(4) {
            if px[3] == 0 {
                bg_alpha0 += 1;
            }
        }
    }
    println!("bg pixels total={bg_px} alpha0={bg_alpha0}");
    // tiny frames
    let mut tiny = 0u64;
    let mut tiny_bytes = 0u64;
    for s in game.sprites.iter().flatten() {
        for f in &s.frames {
            if f.pixels().len() < 64 {
                tiny += 1;
                tiny_bytes += f.pixels().len() as u64;
            }
        }
    }
    println!("tiny frames <64B: {tiny} bytes={tiny_bytes}");
    // object/script/font/room totals
    let obj_bytes: usize = game.objects.iter().flatten().map(|o| o.name.len()).sum();
    println!(
        "objects named={} name_bytes={obj_bytes} script_bytes={} fonts={}",
        game.objects.iter().flatten().count(),
        game.scripts
            .iter()
            .flatten()
            .map(|s| s.source.len())
            .sum::<usize>(),
        game.fonts.iter().flatten().count()
    );
    // Check transparent flag vs masks duplication: sprite where masks.len()==1 but frames>1
    let shared_masks = game
        .sprites
        .iter()
        .flatten()
        .filter(|s| !s.transparent && s.frames.len() > 1 && s.masks.len() == 1)
        .count();
    let per_frame = game
        .sprites
        .iter()
        .flatten()
        .filter(|s| s.transparent && s.masks.len() > 1)
        .count();
    println!("sprites shared-mask multi-frame={shared_masks} per-frame-mask={per_frame}");
    // empty sprites?
    let empty = game
        .sprites
        .iter()
        .flatten()
        .filter(|s| s.frames.is_empty())
        .count();
    println!("empty sprites (0 frames)={empty}");
    let zero_frames = game
        .sprites
        .iter()
        .flatten()
        .flat_map(|s| &s.frames)
        .filter(|f| f.width == 0 || f.height == 0)
        .count();
    println!("zero-area frames={zero_frames}");
}
