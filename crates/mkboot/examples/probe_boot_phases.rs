//! Pass-23 probe (Rank 9 follow-up): split both boot paths into phases
//! so a preload plan targets the measured chunk, not a guess.
//! Tree (`mkboot::load_path("./gamedata")`): records.bin inflate, lazy
//! manifest blob reads (compressed bytes only), eager sound blob
//! inflate, assemble. Exe leg only when MONKEYSTORY_EXE is set
//! (`mkboot::load_game`: whole-file read + unshuffle + decode+assemble).
//! Min-of-3 trials; VM warm-cache numbers are ratios under load, never
//! Mac ms — cold-cache Mac behaviour (F_RDADVISE) is a separate question.

use std::time::Instant;

fn timed<T>(label: &str, mut f: impl FnMut() -> T) -> T {
    let mut best = std::time::Duration::MAX;
    let mut out: Option<T> = None;
    for _ in 0..3 {
        let t0 = Instant::now();
        let r = f();
        let d = t0.elapsed();
        if d < best {
            best = d;
            out = Some(r);
        }
    }
    println!(
        "{label}: {:.1} ms (min of 3, VM warm cache)",
        best.as_secs_f64() * 1e3
    );
    out.unwrap()
}

fn main() {
    let dir = std::path::Path::new("gamedata");

    // Whole-path timings first (they include everything below).
    let game = timed("tree load_path (whole)", || mkboot::load_path(dir).unwrap());
    println!(
        "  sprites={} backgrounds={} sounds={} objects={} rooms={}",
        game.sprites.iter().filter(|s| s.is_some()).count(),
        game.backgrounds.iter().filter(|s| s.is_some()).count(),
        game.sounds.iter().filter(|s| s.is_some()).count(),
        game.objects.iter().filter(|s| s.is_some()).count(),
        game.rooms.iter().filter(|s| s.is_some()).count(),
    );

    // records.bin: read + inflate (the instructions stream).
    let _ = timed("tree records.bin read+inflate", || {
        let stored = std::fs::read(dir.join("records.bin")).unwrap();
        miniz_oxide::inflate::decompress_to_vec_zlib(&stored).unwrap()
    });

    // Blob corpus: read compressed bytes only, vs read+inflate all.
    let mut blobs: Vec<std::path::PathBuf> = Vec::new();
    fn walk(d: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for e in std::fs::read_dir(d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().map(|x| x == "z").unwrap_or(false) {
                out.push(p);
            }
        }
    }
    walk(&dir.join("blobs"), &mut blobs);
    let total_comp: u64 = blobs
        .iter()
        .map(|p| std::fs::metadata(p).unwrap().len())
        .sum();
    println!("blobs: {} files, {} B compressed", blobs.len(), total_comp);
    let _ = timed("tree all blobs read (compressed only)", || {
        let mut total = 0usize;
        for p in &blobs {
            total += std::fs::read(p).unwrap().len();
        }
        total
    });
    let _ = timed("tree all blobs read+inflate", || {
        let mut total = 0usize;
        for p in &blobs {
            let stored = std::fs::read(p).unwrap();
            total += miniz_oxide::inflate::decompress_to_vec_zlib(&stored)
                .unwrap()
                .len();
        }
        total
    });

    // Sound eager inflate share: the sound payloads are the one eager
    // inflate leg in tree load; re-inflate their distinct blobs.
    let sound_bytes = timed("tree sound payloads re-inflate (distinct)", || {
        let mut seen = std::collections::HashSet::new();
        let mut total = 0usize;
        for s in game.sounds.iter().flatten() {
            if let Some(a) = &s.audio {
                let id = std::sync::Arc::as_ptr(a) as *const u8 as usize;
                if seen.insert(id) {
                    total += miniz_oxide::inflate::decompress_to_vec_zlib(a)
                        .unwrap_or_default()
                        .len();
                }
            }
        }
        total
    });
    println!("  distinct inserted sound raw bytes: {sound_bytes}");

    // Parallelism ceiling for the read+inflate leg (rayon is a mkboot
    // dep already): same work, par bridges over file paths.
    {
        use rayon::prelude::*;
        let _ = timed("tree all blobs read+inflate (rayon)", || {
            blobs
                .par_iter()
                .map(|p| {
                    let stored = std::fs::read(p).unwrap();
                    miniz_oxide::inflate::decompress_to_vec_zlib(&stored)
                        .unwrap()
                        .len()
                })
                .sum::<usize>()
        });
    }

    match std::env::var("MONKEYSTORY_EXE") {
        Ok(p) => {
            let _ = timed("exe load_game (whole)", || mkboot::load_game(std::path::Path::new(&p)).unwrap());
        }
        Err(_) => println!("exe leg: MONKEYSTORY_EXE unset on this box — exe boot split unavailable (labelled, not guessed)"),
    }
}
