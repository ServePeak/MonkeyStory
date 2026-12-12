//! Pass-23 probe (Rank 13 follow-up): what would a Palette16 storage
//! variant save on what pass 18 actually left resident? Four buckets over
//! distinct bitmap payloads (identity = storage Arc identity, so loader
//! dedup is honoured): still-Raw RGBA, Compact with palette=None (RGBA
//! rows), Compact with palette=Some (already 8-bit optimal), and Lazy
//! unresolved blob bytes. Palette16 eligibility (257..=16384 colours,
//! 2N+4K+64 < current resident) is computed ONLY on buckets 1 and 2 —
//! the whole-corpus ceiling from pass 22 (32.4 MB) double-counted what
//! pass 18 already compacted. Go/no-go threshold: >10 MB net.
//! VM numbers are ratios under load, never Mac ms.

use gmdata::sprite::PixelStorage;
use std::collections::{HashMap, HashSet};

fn colours(px: &[u8], cap: usize) -> usize {
    let mut set: HashSet<u32> = HashSet::new();
    for c in px.chunks_exact(4) {
        set.insert(u32::from_le_bytes([c[0], c[1], c[2], c[3]]));
        if set.len() > cap {
            break;
        }
    }
    set.len()
}

fn main() {
    let game = mkboot::load_path(std::path::Path::new("gamedata")).unwrap();

    // Distinct payloads by storage identity (dedup already shared them).
    let mut buckets: HashMap<usize, (u32, u32, PixelStorage)> = HashMap::new();
    let mut add = |w: u32, h: u32, s: &PixelStorage| {
        if w == 0 || h == 0 {
            return;
        }
        let id = s.identity();
        buckets.entry(id).or_insert_with(|| (w, h, s.clone()));
    };
    for s in game.sprites.iter().flatten() {
        for f in &s.frames {
            add(f.width, f.height, &f.storage);
        }
    }
    for b in game.backgrounds.iter().flatten() {
        add(b.bitmap.width, b.bitmap.height, &b.bitmap.storage);
    }
    println!("distinct payloads (by Arc identity): {}", buckets.len());

    let (mut b1_n, mut b1_res, mut b1_save) = (0usize, 0usize, 0usize);
    let (mut b2_n, mut b2_res, mut b2_save) = (0usize, 0usize, 0usize);
    let (mut b3_n, mut b3_res) = (0usize, 0usize);
    let (mut b4_n, mut b4_res) = (0usize, 0usize);

    for (w, h, storage) in buckets.values() {
        let n = (*w as usize) * (*h as usize);
        match storage {
            PixelStorage::Raw(p) => {
                // Font atlases are 1 byte/pixel coverage, not RGBA: skip.
                if p.len() != n * 4 {
                    continue;
                }
                b1_n += 1;
                b1_res += p.len();
                let k = colours(p, 16384);
                if (257..=16384).contains(&k) {
                    let cost = 2 * n + 4 * k + 64;
                    if cost < p.len() {
                        b1_save += p.len() - cost;
                    }
                }
            }
            PixelStorage::Compact(c) => match &c.palette {
                None => {
                    b2_n += 1;
                    let res = c.indices.len();
                    b2_res += res;
                    // Palette16 over the RGBA rows iff colours fit and win.
                    let k = colours(&c.indices, 16384);
                    let pn = (c.width as usize) * (c.height as usize);
                    if (257..=16384).contains(&k) {
                        let cost = 2 * pn + 4 * k + 64;
                        if cost < res {
                            b2_save += res - cost;
                        }
                    }
                }
                Some(p) => {
                    b3_n += 1;
                    b3_res += c.indices.len() + p.len();
                }
            },
            PixelStorage::Lazy(_) => {
                b4_n += 1;
                b4_res += storage.resident_len();
            }
        }
    }

    println!("bucket1 still-Raw RGBA:        {b1_n} payloads, resident {b1_res} B ({:.2} MB), Palette16 net saving {b1_save} B ({:.2} MB)", b1_res as f64 / 1e6, b1_save as f64 / 1e6);
    println!("bucket2 Compact RGBA rows:     {b2_n} payloads, resident {b2_res} B ({:.2} MB), Palette16 net saving {b2_save} B ({:.2} MB)", b2_res as f64 / 1e6, b2_save as f64 / 1e6);
    println!("bucket3 Compact palette 8-bit: {b3_n} payloads, resident {b3_res} B ({:.2} MB), already optimal", b3_res as f64 / 1e6);
    println!("bucket4 Lazy unresolved:       {b4_n} payloads, resident {b4_res} B ({:.2} MB), compressed blobs", b4_res as f64 / 1e6);
    let total = b1_save + b2_save;
    println!(
        "Palette16 net saving on remainder: {total} B ({:.2} MB) -> {}",
        total as f64 / 1e6,
        if total > 10_000_000 {
            "GO (>10 MB)"
        } else {
            "NO-GO (<=10 MB)"
        }
    );
}
