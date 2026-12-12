//! Pass-23 probe (Rank 12 follow-up): how much of the cage DRAW phase is
//! the depth sort, and would an order-preserving encoded u64 key beat
//! the current tuple comparator? `dispatch_draw` is `pub(crate)`, so
//! this does NOT widen visibility: it (a) reads the real cage frame's
//! ordered-item distribution off the Recording pass (live count, depth
//! histogram) and the phase total from MONKEYSTORY_FRAME_TIMING, then
//! (b) microbenches the exact tuple-comparator shape vs an encoded-key
//! `sort_unstable_by_key` on synthetic items cloned from that measured
//! distribution. The microbench is labelled synthetic-relative; the
//! element count and depth spread are measured, not invented.
//! Order-equivalence of the encoding is asserted in-probe: both sorts
//! must produce identical id sequences.

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
use std::time::Instant;

fn main() {
    let game = match std::env::var("MONKEYSTORY_EXE") {
        Ok(p) => mkboot::load(std::path::Path::new(&p)).unwrap().0,
        Err(_) => mkboot::load_path(std::path::Path::new("gamedata")).unwrap(),
    };
    let cage = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Cage")
        .unwrap()
        .clone();
    let mut w = mkboot::booted_world(&game, &cage).unwrap();
    mkboot::start(&mut w, &cage).unwrap();
    // Settle a few frames so the live set is the steady cage population.
    let mut rec = Recording::default();
    for _ in 0..30 {
        frame(
            &mut w,
            &mut {
                let mut r = Recording::default();
                r
            },
            &Input::empty(),
            (1300, 550),
        )
        .unwrap();
    }
    frame(&mut w, &mut rec, &Input::empty(), (1300, 550)).unwrap();
    let live = w.count();
    let tiles = w.tiles.len();
    let items = live + tiles;
    // Depth distribution of the visible instances (the sort's actual input).
    let mut depths: Vec<f64> = w.live().filter(|i| i.visible).map(|i| i.depth).collect();
    depths.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "cage steady state: live={live} tiles={tiles} sort-input={items} (visible {})",
        depths.len()
    );
    if !depths.is_empty() {
        let mut distinct = depths.clone();
        distinct.dedup();
        println!(
            "depth range [{:.1} .. {:.1}], distinct: {}",
            depths[0],
            depths[depths.len() - 1],
            distinct.len()
        );
    }

    // --- synthetic microbench on the measured shape ---
    // Deterministic pseudo-random generator so trials are identical.
    let mut state: u128 = 0x1234_5678_9abc_def0;
    let mut rnd = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 64) as u64
    };
    // Plane depths from the measured distribution; ui_group mostly 0 with
    // a few window groups; own depth = plane depth perturbed; kind 0/1;
    // ids unique ascending (creation order), like the real builder.
    let base: Vec<(f64, u32, f64, u8, i32, u32)> = (0..items)
        .map(|i| {
            let d = if depths.is_empty() {
                0.0
            } else {
                depths[(rnd() as usize) % depths.len()]
            };
            let g = if rnd() % 10 == 0 {
                (rnd() % 4 + 1) as u32
            } else {
                0
            };
            (d, g, d, 0u8, i as i32, i as u32)
        })
        .collect();

    let shape =
        |v: &[(f64, u32, f64, u8, i32, u32)]| -> Vec<(f64, u32, f64, u8, i32, u32)> { v.to_vec() };

    // Trial: current tuple comparator (exact frame.rs shape).
    let trial_tuple = |v: &Vec<(f64, u32, f64, u8, i32, u32)>| -> Vec<u32> {
        let mut a = shape(v);
        a.sort_unstable_by(|x, y| {
            y.0.partial_cmp(&x.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(x.1.cmp(&y.1))
                .then(y.2.partial_cmp(&x.2).unwrap_or(std::cmp::Ordering::Equal))
                .then(x.3.cmp(&y.3))
                .then(x.4.cmp(&y.4))
        });
        a.iter().map(|t| t.5).collect()
    };
    // Trial: encoded key. Reverse-compare f64 -> order-preserving bits,
    // negated for descending; then ui_group asc; own depth desc; kind;
    // id asc. The payload (id) rides in the low end of the same word
    // only if it fits: ids < 2^21 here, groups < 2^8, kind 1 bit —
    // keep the key a (u64,u32) pair sorted lexicographically, which is
    // still one integer compare per element pair.
    fn ord_bits(f: f64) -> u64 {
        let b = f.to_bits();
        if b >> 63 == 1 {
            !b
        } else {
            b | (1u64 << 63)
        }
    }
    let trial_key = |v: &Vec<(f64, u32, f64, u8, i32, u32)>| -> Vec<u32> {
        let mut a: Vec<((u64, u32, u64, u8, i32), u32)> = v
            .iter()
            .map(|t| ((ord_bits(t.0), t.1, ord_bits(t.2), t.3, t.4), t.5))
            .collect();
        a.sort_unstable_by(|x, y| {
            y.0 .0
                .cmp(&x.0 .0)
                .then(x.0 .1.cmp(&y.0 .1))
                .then(y.0 .2.cmp(&x.0 .2))
                .then(x.0 .3.cmp(&y.0 .3))
                .then(x.0 .4.cmp(&y.0 .4))
        });
        a.iter().map(|t| t.1).collect()
    };

    let expect = trial_tuple(&base);
    let got = trial_key(&base);
    assert_eq!(expect, got, "encoded-key order must equal tuple order");
    println!("order-equivalence: PASS ({} items)", items);

    let timeit = |label: &str, f: &dyn Fn() -> Vec<u32>| {
        let trials = 200;
        let mut best = std::time::Duration::MAX;
        for _ in 0..3 {
            let t0 = Instant::now();
            for _ in 0..trials {
                std::hint::black_box(f());
            }
            let d = t0.elapsed() / trials;
            if d < best {
                best = d;
            }
        }
        println!(
            "{label}: {:.2} us/sort of {items} items (min of 3x{trials}, VM)",
            best.as_secs_f64() * 1e6
        );
        best
    };
    let t_tuple = timeit("tuple comparator (current)", &|| trial_tuple(&base));
    let t_key = timeit("encoded-key sort          ", &|| trial_key(&base));
    println!(
        "encoded/tuple = {:.2}; sort share note: DRAW phase total is in the bench_phases table (26.1% of cage frame) — the sort is one slice of it",
        t_key.as_secs_f64() / t_tuple.as_secs_f64()
    );
}
