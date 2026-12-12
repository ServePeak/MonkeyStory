//! Strictly-lossless pixel storage measurement over the real loaded Game.
//!
//! "Strict" = the stored form must expand back to the exact exe bytes:
//! - palette: indices over exact RGBA values, including RGB under alpha=0;
//! - crop: only border pixels that are all-zero ([0,0,0,0]) may be dropped,
//!   because RGB under a transparent pixel can still be read by additive
//!   blending. The old probe cropped on alpha==0, which is NOT byte-lossless.
//!
//! Run: cargo run -p mkboot --example strict_probe -- gamedata
use std::collections::HashSet;

fn bbox(w: usize, h: usize, px: &[u8], strict: bool) -> Option<(usize, usize, usize, usize)> {
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0usize, 0usize);
    let mut any = false;
    for y in 0..h {
        for x in 0..w {
            let c = &px[(y * w + x) * 4..(y * w + x) * 4 + 4];
            let keep = if strict {
                c.iter().any(|&b| b != 0)
            } else {
                c[3] != 0
            };
            if keep {
                any = true;
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    if any {
        Some((x0, y0, x1, y1))
    } else {
        None
    }
}

fn colours_in(px: &[u8], w: usize, rect: (usize, usize, usize, usize)) -> HashSet<u32> {
    let (x0, y0, x1, y1) = rect;
    let mut s = HashSet::new();
    for y in y0..=y1 {
        for x in x0..=x1 {
            let c = &px[(y * w + x) * 4..(y * w + x) * 4 + 4];
            s.insert(u32::from_le_bytes([c[0], c[1], c[2], c[3]]));
        }
    }
    s
}

fn measure(label: &str, frames: &[(u32, u32, std::sync::Arc<[u8]>)]) {
    let (
        mut raw,
        mut pal_only,
        mut strict_crop,
        mut old_crop,
        mut strict_both,
        mut pal_frames,
        mut crop_frames,
    ) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    for (w, h, px) in frames {
        let (w, h) = (*w as usize, *h as usize);
        raw += px.len() as u64;
        if w == 0 || h == 0 || px.len() < w * h * 4 {
            pal_only += px.len() as u64;
            strict_crop += px.len() as u64;
            old_crop += px.len() as u64;
            strict_both += px.len() as u64;
            continue;
        }
        let full = (0, 0, w - 1, h - 1);
        let n_full = colours_in(px, w, full).len();
        pal_only += if n_full <= 256 {
            pal_frames += 1;
            (w * h) as u64 + n_full as u64 * 4
        } else {
            px.len() as u64
        };

        let sb = bbox(w, h, px, true);
        let sa = sb
            .map(|(x0, y0, x1, y1)| ((x1 - x0 + 1) * (y1 - y0 + 1)) as u64)
            .unwrap_or(0);
        strict_crop += sa * 4;
        if sb.is_some() && sa < (w * h) as u64 {
            crop_frames += 1;
        }

        let ob = bbox(w, h, px, false);
        old_crop += ob
            .map(|(x0, y0, x1, y1)| ((x1 - x0 + 1) * (y1 - y0 + 1)) as u64 * 4)
            .unwrap_or(0);

        match sb {
            None => {}
            Some(r) => {
                let n = colours_in(px, w, r).len();
                strict_both += if n <= 256 { sa + n as u64 * 4 } else { sa * 4 };
            }
        }
    }
    let mb = |b: u64| b as f64 / 1e6;
    println!("{label}: distinct={} raw={:.1}MB", frames.len(), mb(raw));
    println!(
        "  palette-only(8b)   = {:.1}MB  ({pal_frames} frames)",
        mb(pal_only)
    );
    println!(
        "  strict-crop RGBA   = {:.1}MB  ({crop_frames} frames shrunk)",
        mb(strict_crop)
    );
    println!(
        "  old alpha-crop     = {:.1}MB  (NOT byte-lossless, for delta only)",
        mb(old_crop)
    );
    println!(
        "  strict crop+pal8   = {:.1}MB  saves {:.1}MB ({:.0}%)",
        mb(strict_both),
        mb(raw - strict_both),
        100.0 * (raw - strict_both) as f64 / raw.max(1) as f64
    );
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "gamedata".into());
    let game = mkboot::load_path(std::path::Path::new(&dir))?;

    let mut seen: HashSet<usize> = HashSet::new();
    let mut sprites: Vec<(u32, u32, std::sync::Arc<[u8]>)> = Vec::new();
    for s in game.sprites.iter().flatten() {
        for f in &s.frames {
            if seen.insert(f.storage.identity()) {
                sprites.push((f.width, f.height, f.pixels()));
            }
        }
    }
    measure("sprites", &sprites);

    let mut seen_bg: HashSet<usize> = HashSet::new();
    let mut bgs: Vec<(u32, u32, std::sync::Arc<[u8]>)> = Vec::new();
    for b in game.backgrounds.iter().flatten() {
        if seen_bg.insert(b.bitmap.storage.identity()) {
            bgs.push((b.bitmap.width, b.bitmap.height, b.bitmap.pixels()));
        }
    }
    measure("backgrounds", &bgs);
    Ok(())
}
