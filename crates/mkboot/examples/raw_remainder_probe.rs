//! Rank-13 probe (pass 22): what would Palette16 and exact 8x8 block
//! dedup save on the post-pass-18 raw remainder (frames/backgrounds whose
//! storage stayed Raw/Compact-RGBA)? Read-only corpus statistics over the
//! distinct payloads: unique-colour distribution and global exact
//! full-block redundancy. Go/no-go for a new PixelStorage variant was
//! ">10 MB net" per the research report.

use std::collections::{HashMap, HashSet};

fn main() {
    let path = std::env::var("MONKEYSTORY_EXE").expect("MONKEYSTORY_EXE");
    let (game, _) = mkboot::load(std::path::Path::new(&path)).unwrap();
    // Distinct bitmaps by expanded bytes.
    let mut seen: HashSet<Vec<u8>> = HashSet::new();
    let mut frames: Vec<(u32, u32, Vec<u8>)> = Vec::new();
    for s in game.sprites.iter().flatten() {
        for f in &s.frames {
            if f.width == 0 || f.height == 0 {
                continue;
            }
            let px = f.pixels().to_vec();
            if px.len() == (f.width * f.height * 4) as usize && seen.insert(px.clone()) {
                frames.push((f.width, f.height, px));
            }
        }
    }
    let mut bg_seen: HashSet<Vec<u8>> = HashSet::new();
    for b in game.backgrounds.iter().flatten() {
        let bm = &b.bitmap;
        if bm.width == 0 || bm.height == 0 {
            continue;
        }
        let px = bm.pixels().to_vec();
        if px.len() == (bm.width * bm.height * 4) as usize && bg_seen.insert(px.clone()) {
            if seen.insert(px.clone()) {
                frames.push((bm.width, bm.height, px));
            }
        }
    }
    println!("distinct bitmaps: {}", frames.len());
    // Palette16: savings where 257..=16384 colours and 2N+4K+64 < 4N.
    let (mut pal_save, mut pal_bytes, mut raw_bytes) = (0usize, 0usize, 0usize);
    for (w, h, px) in &frames {
        let n = (*w * *h) as usize;
        let raw_bytes_i = 4 * n;
        raw_bytes += raw_bytes_i;
        // Skip fixtures already compacted? corpus is expanded bytes; the
        // decision applies to whatever pass 18 left Raw. We count all so
        // the ceiling is visible; subtract separately below.
        let mut set: HashSet<u32> = HashSet::new();
        for c in px.chunks_exact(4) {
            set.insert(u32::from_le_bytes(rgba(c)));
            if set.len() > 16384 {
                break;
            }
        }
        let k = set.len();
        if (257..=16384).contains(&k) {
            let cost = 2 * n + 4 * k + 64;
            if cost < raw_bytes_i {
                pal_save += raw_bytes_i - cost;
                pal_bytes += raw_bytes_i;
            }
        }
    }
    println!("raw total {raw_bytes} B; Palette16-eligible raw {pal_bytes} B; Palette16 saving {pal_save} B ({:.1} MB)", pal_save as f64 / 1e6);
    // Global exact 8x8 full-block dedup: distinct block bytes + 2B index
    // per block vs raw block bytes. Partial edge blocks stay raw (0 saving).
    let mut distinct: HashMap<[u8; 256], u32> = HashMap::new();
    let (mut block_bytes, mut index_cost, mut distinct_bytes) = (0usize, 0usize, 0usize);
    for (w, h, px) in &frames {
        for by in 0..(*h as usize / 8) {
            for bx in 0..(*w as usize / 8) {
                let mut blk = [0u8; 256];
                for r in 0..8usize {
                    let at = ((by * 8 + r) * *w as usize + bx * 8) * 4;
                    blk[r * 32..r * 32 + 32].copy_from_slice(&px[at..at + 32]);
                }
                block_bytes += 256;
                index_cost += 2;
                let e = distinct.entry(blk).or_insert_with(|| {
                    distinct_bytes += 256;
                    0
                });
                *e += 1;
            }
        }
    }
    let save8 = block_bytes.saturating_sub(distinct_bytes + index_cost);
    println!("8x8 blocks: covered {block_bytes} B in {} distinct blocks ({} B) + index {index_cost} B -> saving {save8} B ({:.1} MB)", distinct.len(), distinct_bytes, save8 as f64 / 1e6);
    // 4x4 variant
    let mut distinct4: HashSet<[u8; 64]> = HashSet::new();
    let (mut bb4, mut ic4, mut db4) = (0usize, 0usize, 0usize);
    for (w, h, px) in &frames {
        for by in 0..(*h as usize / 4) {
            for bx in 0..(*w as usize / 4) {
                let mut blk = [0u8; 64];
                for r in 0..4usize {
                    let at = ((by * 4 + r) * *w as usize + bx * 4) * 4;
                    blk[r * 16..r * 16 + 16].copy_from_slice(&px[at..at + 16]);
                }
                bb4 += 64;
                ic4 += 2;
                if distinct4.insert(blk) {
                    db4 += 64;
                }
            }
        }
    }
    let save4 = bb4.saturating_sub(db4 + ic4);
    println!("4x4 blocks: covered {bb4} B in {} distinct ({} B) + index {ic4} B -> saving {save4} B ({:.1} MB)", distinct4.len(), db4, save4 as f64 / 1e6);
}
fn rgba(c: &[u8]) -> [u8; 4] {
    [c[0], c[1], c[2], c[3]]
}
