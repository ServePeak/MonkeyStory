//! How much would better lossless codecs save over zlib-9 blobs?
//! Loads the REAL Game (exe path, deduped), then for each distinct payload:
//!  - pictures: raw bytes vs zlib-9 (current) vs png-style filtering+zlib
//!    (per-row filters: None/Sub/Up/Average/Paeth, chosen by min sum of
//!    absolute signed bytes — the standard PNG heuristic) vs palette check
//!  - sounds: raw vs zlib-9 vs extension histogram (wav/mp3/ogg already
//!    compressed?)
//! Prints totals so the decision is measured, not guessed.
use std::collections::HashMap;

fn zlib(b: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(b, 9)
}

fn paeth(a: i32, b: i32, c: i32) -> u8 {
    let p = a + b - c;
    let pa = (p - a).abs();
    let pb = (p - b).abs();
    let pc = (p - c).abs();
    if pa <= pb && pa <= pc {
        a as u8
    } else if pb <= pc {
        b as u8
    } else {
        c as u8
    }
}
fn filtered_rgba(w: u32, h: u32, px: &[u8]) -> Vec<u8> {
    // PNG-style: 4bpp, row filter byte prefix, best of 5 by SAD heuristic.
    let w = w as usize;
    let stride = w * 4;
    let mut out = Vec::with_capacity(px.len() + h as usize);
    let score = |row: &[u8]| -> u64 { row.iter().map(|&v| (v as i8).unsigned_abs() as u64).sum() };
    for y in 0..h as usize {
        let row = &px[y * stride..(y + 1) * stride];
        let prev: &[u8] = if y == 0 {
            &[]
        } else {
            &px[(y - 1) * stride..y * stride]
        };
        let mut best: Option<(u64, u8, Vec<u8>)> = None;
        for f in 0u8..5 {
            let mut r = vec![0u8; stride];
            for x in 0..stride {
                let a = if x >= 4 { row[x - 4] } else { 0 };
                let b = if prev.is_empty() { 0 } else { prev[x] };
                let c = if x >= 4 && !prev.is_empty() {
                    prev[x - 4]
                } else {
                    0
                };
                r[x] = match f {
                    0 => row[x],
                    1 => row[x].wrapping_sub(a),
                    2 => row[x].wrapping_sub(b),
                    3 => row[x].wrapping_sub(((a as u16 + b as u16) / 2) as u8),
                    _ => row[x].wrapping_sub(paeth(a as i32, b as i32, c as i32)),
                };
            }
            let s = score(&r);
            if best.as_ref().map(|(bs, _, _)| s < *bs).unwrap_or(true) {
                best = Some((s, f, r));
            }
        }
        let (_, f, r) = best.unwrap();
        out.push(f);
        out.extend_from_slice(&r);
    }
    out
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let exe = std::env::var("MONKEYSTORY_EXE")?;
    let tree = std::env::args().nth(1);
    let game = match &tree {
        Some(p) => mkboot::load_path(std::path::Path::new(p))?,
        None => mkboot::load_game(std::path::Path::new(&exe))?,
    };
    // distinct payloads by pointer (dedup already applied)
    let mut seen: HashMap<*const u8, (u32, u32, &'static str)> = HashMap::new();
    let mut frames: Vec<(u32, u32, std::sync::Arc<[u8]>)> = vec![];
    for s in game.sprites.iter().flatten() {
        for f in &s.frames {
            let k = f.pixels().as_ptr() as *const u8;
            if seen.insert(k, (f.width, f.height, "frame")).is_some() {
                continue;
            }
            frames.push((f.width, f.height, f.pixels()));
        }
    }
    let mut bgs: Vec<(u32, u32, std::sync::Arc<[u8]>)> = vec![];
    for b in game.backgrounds.iter().flatten() {
        let k = b.bitmap.pixels().as_ptr() as *const u8;
        if seen
            .insert(k, (b.bitmap.width, b.bitmap.height, "bg"))
            .is_none()
        {
            bgs.push((b.bitmap.width, b.bitmap.height, b.bitmap.pixels()));
        }
    }
    let mut sounds: Vec<(String, std::sync::Arc<[u8]>)> = vec![];
    let mut sext: HashMap<String, (usize, usize, usize)> = HashMap::new(); // ext -> (n, raw, zlib)
    for s in game.sounds.iter().flatten() {
        if let Some(a) = &s.audio {
            let k = a.as_ptr() as *const u8;
            if seen.insert(k, (0, 0, "snd")).is_some() {
                continue;
            }
            let e = sext.entry(s.extension.clone()).or_default();
            e.0 += 1;
            e.1 += a.len();
            e.2 += zlib(a).len();
            sounds.push((s.extension.clone(), a.clone()));
        }
    }
    println!(
        "distinct frames {} bgs {} sounds {}",
        frames.len(),
        bgs.len(),
        sounds.len()
    );
    // --- pictures ---
    let (mut raw, mut zl, mut ft_lim) = (0u64, 0u64, 0u64);
    let (mut raw_small, mut zl_small, mut ft_small) = (0u64, 0u64, 0u64);
    let mut palette_frames = 0usize;
    let mut palette_bytes_raw = 0u64;
    let (mut pal_zl, mut pal_raw_idx, mut pal_cur_zl) = (0u64, 0u64, 0u64);
    for (w, h, px) in frames.iter().chain(bgs.iter()) {
        if px.is_empty() {
            continue;
        }
        raw += px.len() as u64;
        let z = zlib(px).len() as u64;
        zl += z;
        // filter+zlib only for images where stride sane
        let fz = if *w > 0 && *h > 0 && px.len() == (*w as usize) * (*h as usize) * 4 {
            zlib(&filtered_rgba(*w, *h, px)).len() as u64
        } else {
            z
        };
        ft_lim += fz;
        if px.len() < 65536 {
            raw_small += px.len() as u64;
            zl_small += z;
            ft_small += fz;
        }
        // palette test: distinct RGBA colours
        let mut cols = std::collections::HashSet::new();
        for c in px.chunks_exact(4) {
            cols.insert(u32::from_le_bytes(c.try_into().unwrap()));
            if cols.len() > 256 {
                break;
            }
        }
        if cols.len() <= 256 {
            palette_frames += 1;
            palette_bytes_raw += px.len() as u64;
            // build palette in first-seen order, encode 1 byte/px, zlib it (+palette bytes approx)
            let mut map: HashMap<u32, u8> = HashMap::new();
            let mut idx: Vec<u8> = Vec::with_capacity(px.len() / 4);
            for c in px.chunks_exact(4) {
                let v = u32::from_le_bytes(c.try_into().unwrap());
                let n = map.len() as u8;
                let e = map.entry(v).or_insert(n);
                idx.push(*e);
            }
            pal_raw_idx += idx.len() as u64 + map.len() as u64 * 4;
            pal_zl += zlib(&idx).len() as u64 + map.len() as u64 * 4;
            pal_cur_zl += z;
        }
    }
    println!(
        "PICTURES distinct raw={raw} zlib9={zl} pngfiltered+zlib={ft_lim}  (filter gain {:.1}%)",
        100.0 * (zl as f64 - ft_lim as f64) / zl as f64
    );
    println!("  small(<64K px): raw={raw_small} zlib9={zl_small} filtered={ft_small}");
    println!("  palette-able frames (<=256 colours): {palette_frames}, their raw bytes={palette_bytes_raw}");
    println!("  palette-index: idx+pal raw={pal_raw_idx} zlib(idx)+pal={pal_zl} current-zlib9-same-frames={pal_cur_zl} gain={}", pal_cur_zl as i64 - pal_zl as i64);
    // --- sounds ---
    let (sr, sz): (u64, u64) = sounds.iter().fold((0, 0), |(r, z), (_, a)| {
        (r + a.len() as u64, z + zlib(a).len() as u64)
    });
    println!("SOUNDS distinct raw={sr} zlib9={sz}");
    let mut exts: Vec<_> = sext.iter().collect();
    exts.sort_by_key(|(_, v)| std::cmp::Reverse(v.1));
    for (e, v) in exts {
        println!(
            "  ext={e:?} n={} raw={} zlib9={} ratio={:.3}",
            v.0,
            v.1,
            v.2,
            v.2 as f64 / v.1.max(1) as f64
        );
    }
    // --- what fraction of pixels are rows repeated (delta between rows)? informational
    Ok(())
}
