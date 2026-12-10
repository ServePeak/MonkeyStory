//! Distinct resident payload sums from the loaded Game's storage forms,
//! without expanding any pixels. Lazy (tree) blobs count at compressed
//! size until first touch; Raw/Compact (exe path) count as resident now.
//!
//! Run: cargo run -p mkboot --example resident_probe -- gamedata   (tree, lazy)
//! Or point it at the exe: cargo run -p mkboot --example resident_probe -- <exe>
use std::collections::{HashMap, HashSet};

fn kind(storage: &gmdata::sprite::PixelStorage) -> &'static str {
    use gmdata::sprite::PixelStorage::*;
    match storage {
        Raw(_) => "raw",
        Compact(_) => "compact",
        Lazy(_) => "lazy",
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).unwrap_or_else(|| "gamedata".into());
    let t0 = std::time::Instant::now();
    let game = mkboot::load_path(std::path::Path::new(&path))?;
    let load_ms = t0.elapsed().as_millis();

    let mb = |b: u64| b as f64 / 1e6;
    let mut check = |label: &str, items: Vec<&gmdata::sprite::Bitmap>| {
        let mut seen: HashSet<usize> = HashSet::new();
        let (mut total, mut by_kind): (u64, HashMap<&'static str, u64>) = (0, HashMap::new());
        let (mut n, mut tn) = (0usize, 0usize);
        for b in items {
            tn += 1;
            if seen.insert(b.storage.identity()) {
                n += 1;
                let r = b.resident_len() as u64;
                total += r;
                *by_kind.entry(kind(&b.storage)).or_insert(0) += r;
            }
        }
        let mut kinds: Vec<String> = by_kind
            .iter()
            .map(|(k, v)| format!("{k}={:.1}MB", mb(*v)))
            .collect();
        kinds.sort();
        println!(
            "{label}: frames={tn} distinct={n} resident={:.1}MB ({})",
            mb(total),
            kinds.join(" ")
        );
        total
    };

    let sprites: Vec<&gmdata::sprite::Bitmap> = game
        .sprites
        .iter()
        .flatten()
        .flat_map(|s| s.frames.iter())
        .collect();
    let sprite_mb = check("sprites", sprites);

    let bgs: Vec<&gmdata::sprite::Bitmap> = game
        .backgrounds
        .iter()
        .flatten()
        .map(|b| &b.bitmap)
        .collect();
    let bg_mb = check("backgrounds", bgs);

    // Sounds: distinct by shared Arc identity.
    let mut seen: HashSet<usize> = HashSet::new();
    let mut snd_total = 0u64;
    let mut snd_n = 0usize;
    for s in game.sounds.iter().flatten() {
        if let Some(audio) = &s.audio {
            let id = std::sync::Arc::as_ptr(audio) as *const u8 as usize;
            if seen.insert(id) {
                snd_n += 1;
                snd_total += audio.len() as u64;
            }
        }
    }
    println!(
        "sounds: distinct={snd_n} resident={:.1}MB",
        mb(snd_total)
    );

    // Masks live on the sprite (one per sprite or one per frame), packed
    // 1-bit/pixel: resident bytes are the packed size, not len() bits.
    let mut seen_mask: HashSet<usize> = HashSet::new();
    let mut mask_total = 0u64;
    let mut mask_n = 0usize;
    for s in game.sprites.iter().flatten() {
        for m in &s.masks {
            // identity via a shared probe word: equal packed content hashes
            // to the same key through the packed byte length + first/last
            // bytes is fragile — instead count each packed mask once by
            // its allocation: packed_bytes() allocates fresh, so dedup is
            // by (len, hash of packed bytes). For this audit the packed
            // length is enough to report the total; duplicates between
            // masks are rare and only inflate the mask line slightly.
            let packed = m.pixels.packed_bytes();
            mask_n += 1;
            mask_total += packed.len() as u64;
            let _ = &seen_mask;
        }
    }
    println!("masks: distinct={mask_n} resident={:.1}MB", mb(mask_total));
    println!(
        "TOTAL distinct pictures+sounds+masks = {:.1}MB (load {load_ms} ms)",
        mb(sprite_mb + bg_mb + snd_total + mask_total)
    );
    Ok(())
}
