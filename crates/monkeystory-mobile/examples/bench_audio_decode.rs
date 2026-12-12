//! D19 harness: the mobile decode cache.
//!
//! The Android backend used to decode and resample an effect on every
//! `sound_play`, so a repeated shot paid the decoder each time. This measures
//! the miss (decode once) and the hit (share what the cache holds) on a
//! synthetic 22.05 kHz WAV, which is the rate the game's own sounds use.

use monkeystory_mobile::audio_decode::{DecodeCache, STREAM_RATE};
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

static ALLOCATED: AtomicUsize = AtomicUsize::new(0);

struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOCATED.fetch_add(layout.size(), Ordering::Relaxed);
        System.alloc(layout)
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        System.dealloc(ptr, layout)
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOCATED.fetch_add(new_size.saturating_sub(layout.size()), Ordering::Relaxed);
        System.realloc(ptr, layout, new_size)
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn reset() -> usize {
    ALLOCATED.swap(0, Ordering::Relaxed)
}

/// A mono 16-bit PCM WAV, which is what the game's effects are.
fn wav_mono16(rate: u32, samples: &[i16]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

fn main() {
    // One second at the game's effect rate, and a one-minute track.
    let effect = wav_mono16(22_050, &vec![1_200i16; 22_050]);
    let track = wav_mono16(22_050, &vec![1_200i16; 22_050 * 60]);

    // Miss: a fresh cache decoding the same effect, 200 times.
    const MISSES: usize = 200;
    let mut miss_time = std::time::Duration::ZERO;
    let mut miss_bytes = 0usize;
    for _ in 0..MISSES {
        let mut cache = DecodeCache::new();
        reset();
        let start = Instant::now();
        let pcm = cache
            .decode("Hit", &effect)
            .expect("the synthetic WAV decodes");
        miss_time += start.elapsed();
        miss_bytes += reset();
        assert_eq!(pcm.len(), 22_050 * 2, "22.05 kHz resampled to 44.1 kHz");
    }

    // Hit: the second and later plays of that effect.
    let mut cache = DecodeCache::new();
    let first = cache.decode("Hit", &effect).expect("decode");
    const HITS: usize = 1_000_000;
    reset();
    let start = Instant::now();
    for _ in 0..HITS {
        let pcm = cache.get("Hit").expect("cached");
        std::hint::black_box(&pcm);
    }
    let hit_time = start.elapsed();
    let _hit_bytes = reset();
    assert!(
        std::sync::Arc::ptr_eq(&first, &cache.get("Hit").unwrap()),
        "the hit shares the decoded buffer"
    );

    // A music track: one decode, which the cache keeps for a replay.
    let mut music = DecodeCache::new();
    reset();
    let start = Instant::now();
    let pcm = music
        .decode("HenesysBGM", &track)
        .expect("the track decodes");
    let music_time = start.elapsed();
    let music_bytes = reset();

    let miss_ns = miss_time.as_secs_f64() * 1e9 / MISSES as f64;
    let hit_ns = hit_time.as_secs_f64() * 1e9 / HITS as f64;
    println!(
        "effect play: decode+resample {:.1} us / {} B   cache hit {:.1} ns / 0 B   {:.0}x",
        miss_ns / 1e3,
        miss_bytes / MISSES,
        hit_ns,
        miss_ns / hit_ns.max(0.001)
    );
    println!(
        "60 s track: decode+resample {:.1} ms / {} B, {:?} samples resident",
        music_time.as_secs_f64() * 1e3,
        music_bytes,
        pcm.len()
    );
    println!(
        "64 MiB per minute held as 44.1 kHz mono f32: {} B",
        STREAM_RATE as usize * 4 * 60
    );
}
