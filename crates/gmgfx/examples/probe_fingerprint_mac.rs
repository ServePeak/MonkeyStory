//! Mac retest probe: production FNV-word `Canvas::fingerprint` vs xxh64 and
//! two sanity floors, on real room-sized buffers.
//!
//! Context: `docs/optimization-rejected.md` §7 pass 22 rejected the xxh3 half
//! of Rank 4 on the VM (xxh3 1,060.1 µs vs FNV-word 937.3 µs @640×550 — xxh3
//! slower). This probe is the allowed Mac retest of the *hash-choice* question,
//! with one honest substitution: a hand-written xxh3-64 is far too large to
//! drop into an example responsibly, so variant (b) is **xxh64** (the older
//! xxHash algorithm, written here from its public spec), **not xxh3**. xxh64
//! and xxh3 are different algorithms with different speeds (xxh3's advantage
//! comes from wider secret-based stripes xxh64 does not have). If xxh64 wins
//! big on the Mac, xxh3 still needs its own probe with a real implementation
//! (e.g. the cached `xxhash-rust` crate) before any production change.
//!
//! Variants:
//!   a. `fingerprint`     — production `Canvas::fingerprint()` called directly
//!                          (FNV-1a over LE u64 words + byte tail). `Canvas::pixels`
//!                          is `pub`, so this is the real call, filled the same
//!                          way `bench_present.rs` fills its canvas.
//!   b. `xxh64`           — hand-written XXH64, seed 0, from the spec
//!                          (primes P1..P5, 32-byte stripes, merge rounds,
//!                          avalanche). NOT xxh3 — see above.
//!   c. `xor_mul`         — floor: xor each LE word in, multiply by an odd
//!                          constant, final xor-fold.
//!      `word_sum`        — floor: plain wrapping sum of LE words. Commutative
//!                          (order-blind) by construction; included only as a
//!                          bandwidth/sanity floor, never a candidate.
//!
//! Each variant must pass a single-byte-flip sensitivity check at offset 0,
//! the middle byte, and the last byte (hash must change) or it prints FAIL.
//! Timing: min-of-5 batches of N iterations (argv[1], default 200) per
//! variant per buffer size (640×480×4 and 1300×550×4 bytes, LCG pseudo-random
//! fill — no external crates). Run serialized on an otherwise idle machine;
//! this probe's numbers are meaningless under contention.
//!
//! Run (coordinator, release — timings are the point):
//!   cargo run --release --example probe_fingerprint_mac -p gmgfx -- 200

use gmgfx::canvas::Canvas;
use std::time::Instant;

// ---------------------------------------------------------------- LCG fill

/// Deterministic pseudo-random fill (Knuth MMIX LCG). Same bytes for a given
/// length on every run and machine.
fn lcg_fill(len: usize) -> Vec<u8> {
    let mut state: u64 = 0x243F_6A88_85A3_08D3; // pi digits, arbitrary fixed seed
    let mut buf = vec![0u8; len];
    for b in &mut buf {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        *b = (state >> 56) as u8;
    }
    buf
}

// ------------------------------------------------------------- xxh64 (spec)

const XXH_P1: u64 = 0x9E37_79B1_85EB_CA87;
const XXH_P2: u64 = 0xC2B2_AE3D_27D4_EB4F;
const XXH_P3: u64 = 0x1656_67B1_9E37_79F9;
const XXH_P4: u64 = 0x85EB_CA77_C2B2_AE63;
const XXH_P5: u64 = 0x27D4_EB2F_1656_67C5;

fn read_u64_le(b: &[u8]) -> u64 {
    u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

fn read_u32_le(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

fn xxh_round(acc: u64, input: u64) -> u64 {
    acc.wrapping_add(input.wrapping_mul(XXH_P2))
        .rotate_left(31)
        .wrapping_mul(XXH_P1)
}

/// XXH64 (seeded) — public-spec algorithm. Different from XXH3.
fn xxh64(data: &[u8], seed: u64) -> u64 {
    let len = data.len() as u64;
    let mut h: u64;
    let mut pos = 0usize;
    if data.len() >= 32 {
        let mut v1 = seed.wrapping_add(XXH_P1).wrapping_add(XXH_P2);
        let mut v2 = seed.wrapping_add(XXH_P2);
        let mut v3 = seed;
        let mut v4 = seed.wrapping_sub(XXH_P1);
        let stripes = data.len() / 32;
        for i in 0..stripes {
            let s = &data[i * 32..i * 32 + 32];
            v1 = xxh_round(v1, read_u64_le(&s[0..8]));
            v2 = xxh_round(v2, read_u64_le(&s[8..16]));
            v3 = xxh_round(v3, read_u64_le(&s[16..24]));
            v4 = xxh_round(v4, read_u64_le(&s[24..32]));
        }
        pos = stripes * 32;
        h = v1
            .rotate_left(1)
            .wrapping_add(v2.rotate_left(7))
            .wrapping_add(v3.rotate_left(12))
            .wrapping_add(v4.rotate_left(18));
        for v in [v1, v2, v3, v4] {
            let merged = xxh_round(0, v);
            h ^= merged;
            h = h.wrapping_mul(XXH_P1).wrapping_add(XXH_P4);
        }
    } else {
        h = seed.wrapping_add(XXH_P5);
    }
    h = h.wrapping_add(len);
    while pos + 8 <= data.len() {
        let k = xxh_round(0, read_u64_le(&data[pos..pos + 8]));
        h ^= k;
        h = h.rotate_left(27).wrapping_mul(XXH_P1).wrapping_add(XXH_P4);
        pos += 8;
    }
    if pos + 4 <= data.len() {
        h ^= (read_u32_le(&data[pos..pos + 4]) as u64).wrapping_mul(XXH_P1);
        h = h.rotate_left(23).wrapping_mul(XXH_P2).wrapping_add(XXH_P3);
        pos += 4;
    }
    while pos < data.len() {
        h ^= (data[pos] as u64).wrapping_mul(XXH_P5);
        h = h.rotate_left(11).wrapping_mul(XXH_P1);
        pos += 1;
    }
    // Avalanche.
    h ^= h >> 33;
    h = h.wrapping_mul(XXH_P2);
    h ^= h >> 29;
    h = h.wrapping_mul(XXH_P3);
    h ^= h >> 32;
    h
}

// ---------------------------------------------------------------- variants

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Fingerprint,
    Xxh64,
    XorMul,
    WordSum,
}

struct Variant {
    name: &'static str,
    kind: Kind,
}

const VARIANTS: &[Variant] = &[
    Variant {
        name: "fingerprint (prod)",
        kind: Kind::Fingerprint,
    },
    Variant {
        name: "xxh64 (not xxh3)",
        kind: Kind::Xxh64,
    },
    Variant {
        name: "xor_mul (floor)",
        kind: Kind::XorMul,
    },
    Variant {
        name: "word_sum (floor)",
        kind: Kind::WordSum,
    },
];

/// Exact replica of `Canvas::fingerprint` over a raw slice. Used only as a
/// cross-check that the canvas fill matches the slice fill; the timed
/// `fingerprint` variant always calls the production method.
fn fingerprint_replica(data: &[u8]) -> u64 {
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    let mut words = data.chunks_exact(8);
    for w in &mut words {
        h ^= read_u64_le(w);
        h = h.wrapping_mul(PRIME);
    }
    for b in words.remainder() {
        h ^= *b as u64;
        h = h.wrapping_mul(PRIME);
    }
    h
}

fn xor_mul(data: &[u8]) -> u64 {
    const M: u64 = XXH_P1;
    let mut h: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut words = data.chunks_exact(8);
    for w in &mut words {
        h ^= read_u64_le(w);
        h = h.wrapping_mul(M);
    }
    for b in words.remainder() {
        h ^= *b as u64;
        h = h.wrapping_mul(M);
    }
    h ^ (h >> 29)
}

fn word_sum(data: &[u8]) -> u64 {
    let mut h: u64 = 0;
    let mut words = data.chunks_exact(8);
    for w in &mut words {
        h = h.wrapping_add(read_u64_le(w));
    }
    for b in words.remainder() {
        h = h.wrapping_add(*b as u64);
    }
    h
}

fn hash_slice(kind: Kind, data: &[u8]) -> u64 {
    match kind {
        // Replica only reaches here for sensitivity cross-checks on slices;
        // the canvas variant's own numbers come from Canvas::fingerprint().
        Kind::Fingerprint => fingerprint_replica(data),
        Kind::Xxh64 => xxh64(data, 0),
        Kind::XorMul => xor_mul(data),
        Kind::WordSum => word_sum(data),
    }
}

// ----------------------------------------------------------------- helpers

/// Min-of-5-batches timing (10 warmup iterations first). Returns µs/iter.
fn min_batch_us<F: FnMut() -> u64>(iters: usize, mut f: F) -> f64 {
    let mut sink = 0u64;
    for _ in 0..10 {
        sink ^= f();
    }
    sink = std::hint::black_box(sink);
    let mut best = f64::INFINITY;
    for _ in 0..5 {
        let start = Instant::now();
        for _ in 0..iters {
            sink ^= f();
        }
        let us = start.elapsed().as_secs_f64() * 1e6 / iters as f64;
        if us < best {
            best = us;
        }
    }
    std::hint::black_box(sink);
    best
}

/// Single-byte-flip sensitivity at offset 0 / middle / last byte.
/// Returns one bool per offset (true = hash changed, as required).
fn sensitivity(kind: Kind, canvas: &mut Canvas, data: &mut Vec<u8>) -> [bool; 3] {
    let len = data.len();
    let offsets = [0usize, len / 2, len - 1];
    let base = match kind {
        Kind::Fingerprint => canvas.fingerprint(),
        other => hash_slice(other, data),
    };
    let mut out = [false; 3];
    for (i, off) in offsets.iter().enumerate() {
        let changed = match kind {
            Kind::Fingerprint => {
                canvas.pixels[*off] ^= 0xFF;
                let h = canvas.fingerprint();
                canvas.pixels[*off] ^= 0xFF; // restore
                h != base
            }
            other => {
                data[*off] ^= 0xFF;
                let h = hash_slice(other, data);
                data[*off] ^= 0xFF; // restore
                h != base
            }
        };
        out[i] = changed;
    }
    // Restore check: a flip-flip must reproduce the base hash.
    let restored = match kind {
        Kind::Fingerprint => canvas.fingerprint(),
        other => hash_slice(other, data),
    };
    assert_eq!(restored, base, "sensitivity flip did not restore");
    out
}

fn main() {
    let iters: usize = match std::env::args().nth(1) {
        Some(a) => match a.parse() {
            Ok(n) if n > 0 => n,
            _ => {
                eprintln!("usage: probe_fingerprint_mac [iters-per-batch] (default 200)");
                std::process::exit(2);
            }
        },
        None => 200,
    };

    // xxh64 self-check against the published empty-input vector (seed 0).
    // If this FAILs, the hand-written xxh64 above is wrong and its timings
    // must not be quoted.
    let empty = xxh64(b"", 0);
    println!(
        "xxh64(\"\") = {:#018x} (expect 0xef46db3751d8e999) {}",
        empty,
        if empty == 0xEF46_DB37_51D8_E999 {
            "PASS"
        } else {
            "FAIL — xxh64 implementation is wrong, do not quote its row"
        }
    );
    println!("note: xxh64 above is NOT xxh3 (the VM-rejected candidate); see file header.");
    println!();

    let sizes: [(u32, u32); 2] = [(640, 480), (1300, 550)];
    println!(
        "{:<22} {:<12} {:>16} {:>10}  sensitivity 0/mid/last",
        "variant", "size", "µs/iter (min/5)", "MB/s"
    );

    for &(w, h) in &sizes {
        let nbytes = (w * h * 4) as usize;
        let mut data = lcg_fill(nbytes);
        let mut canvas = Canvas::new(w, h);
        canvas.pixels.copy_from_slice(&data);

        // Cross-check: replica over the slice == production call on canvas.
        assert_eq!(
            fingerprint_replica(&data),
            canvas.fingerprint(),
            "canvas/slice fill mismatch at {w}x{h}"
        );

        for v in VARIANTS {
            let sens = sensitivity(v.kind, &mut canvas, &mut data);
            let sens_str = if sens.iter().all(|&b| b) {
                "PASS"
            } else {
                "FAIL"
            };

            let us = match v.kind {
                Kind::Fingerprint => {
                    min_batch_us(iters, || std::hint::black_box(canvas.fingerprint()))
                }
                other => min_batch_us(iters, || std::hint::black_box(hash_slice(other, &data))),
            };
            let mb_s = nbytes as f64 / us; // bytes/µs == decimal MB/s
            println!(
                "{:<22} {:<12} {:>16.1} {:>10.0}  {} [{}/{}/{}] ({} B)",
                v.name,
                format!("{w}x{h}"),
                us,
                mb_s,
                sens_str,
                sens[0] as u8,
                sens[1] as u8,
                sens[2] as u8,
                nbytes
            );
            if sens_str == "FAIL" {
                eprintln!(
                    "FAIL: variant {} failed single-byte-flip sensitivity at {w}x{h}",
                    v.name
                );
            }
        }
    }
}
