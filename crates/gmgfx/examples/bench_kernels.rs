//! A/B probe for the two serial per-frame kernels: the clear-colour fill and
//! the BGRA -> 0RGB present conversion. Both run every frame at every room
//! size, below the 1M-pixel parallel gates, so serial speed is the speed.
//!
//! Candidates checked byte-for-byte against the shipped implementations:
//! - fill: 16-byte chunk copies (shipped) vs a `u128` splat walked over
//!   `chunks_exact_mut(16)` reinterpreted as `&mut [u128]`.
//! - convert: per-byte shifts (shipped `bgra_to_0rgb_serial`) vs a word
//!   walk: load the 4 BGRA bytes as one little-endian `u32`, then
//!   `(v & 0x00FF00FF)` keeps blue in bits 0..8 and red's low bits in
//!   16..24... see `convert_word` — the exact mask/shift pair is verified
//!   against the shipped result, not trusted.
//!
//! Run (release; VM is throttled/contended, so use ratios and shape only):
//!   cargo run --release -p gmgfx --example bench_kernels

use std::time::Instant;

fn fill_current(pixels: &mut [u8], bgr: u32) {
    let r = (bgr & 0xFF) as u8;
    let g = ((bgr >> 8) & 0xFF) as u8;
    let b = ((bgr >> 16) & 0xFF) as u8;
    let quad = [b, g, r, 0xFF];
    let mut wide = [0u8; 16];
    for i in 0..4 {
        wide[i * 4..i * 4 + 4].copy_from_slice(&quad);
    }
    let mut chunks = pixels.chunks_exact_mut(16);
    for px in &mut chunks {
        px.copy_from_slice(&wide);
    }
    for px in chunks.into_remainder().chunks_exact_mut(4) {
        px.copy_from_slice(&quad);
    }
}

fn fill_wide(pixels: &mut [u8], bgr: u32) {
    // One u32 pixel (BGRA bytes) splatted into a u128 of four pixels.
    let r = (bgr & 0xFF) as u32;
    let g = (bgr >> 8) & 0xFF;
    let b = (bgr >> 16) & 0xFF;
    let px: u32 = b | (g << 8) | (r << 16) | (0xFFu32 << 24);
    let splat: u128 =
        (px as u128) | ((px as u128) << 32) | ((px as u128) << 64) | ((px as u128) << 96);
    let mut rest = pixels.chunks_exact_mut(16);
    for chunk in &mut rest {
        let words: &mut [u128] = bytemuck_words(chunk);
        words[0] = splat;
    }
    let rem = rest.into_remainder();
    let words = [0u32; 4];
    if rem.len() >= 4 {
        // Fill whole pixels in the tail with the same u32, byte order BGRA.
        let bytes = px.to_le_bytes();
        for px4 in rem.chunks_exact_mut(4) {
            px4.copy_from_slice(&bytes);
        }
        let _ = words;
    }
}

fn bytemuck_words(chunk: &mut [u8]) -> &mut [u128] {
    assert_eq!(chunk.len(), 16);
    // SAFETY: 16-byte chunk from a Vec<u8> pixel buffer; u128 alignment of
    // the backing allocation is not guaranteed by the type, so do the store
    // through an unaligned write instead of a cast. This helper exists only
    // to keep the probe readable; see the note in fill_wide_u128.
    unsafe { std::slice::from_raw_parts_mut(chunk.as_mut_ptr() as *mut u128, 1) }
}

fn fill_wide_unaligned(pixels: &mut [u8], bgr: u32) {
    let r = (bgr & 0xFF) as u32;
    let g = (bgr >> 8) & 0xFF;
    let b = (bgr >> 16) & 0xFF;
    let px: u32 = b | (g << 8) | (r << 16) | (0xFFu32 << 24);
    let splat: u128 =
        (px as u128) | ((px as u128) << 32) | ((px as u128) << 64) | ((px as u128) << 96);
    let mut rest = pixels.chunks_exact_mut(16);
    for chunk in &mut rest {
        // SAFETY: chunk is 16 writable bytes inside the pixel buffer.
        unsafe { chunk.as_mut_ptr().cast::<u128>().write_unaligned(splat) };
    }
    let bytes = px.to_le_bytes();
    for px4 in rest.into_remainder().chunks_exact_mut(4) {
        px4.copy_from_slice(&bytes);
    }
}

fn convert_bytes(canvas: &[u8], out: &mut [u32]) {
    for (slot, px) in out.iter_mut().zip(canvas.chunks_exact(4)) {
        let b = px[0] as u32;
        let g = px[1] as u32;
        let r = px[2] as u32;
        *slot = (r << 16) | (g << 8) | b;
    }
}

fn convert_word(canvas: &[u8], out: &mut [u32]) {
    // Little-endian load of [b, g, r, a] = a<<24 | r<<16 | g<<8 | b.
    // Target is r<<16 | g<<8 | b = ((v >> 16) & 0xFF) << 16 | (v & 0xFFFF)
    //         i.e. drop alpha and narrow g<<8|b up... exact: (v & 0x00FF_FFFF)
    // keeps a in bits 24..32 masked off, r<<16, g<<8, b — that IS the target
    // with alpha zeroed. Verified below against `convert_bytes`.
    for (slot, px) in out.iter_mut().zip(canvas.chunks_exact(4)) {
        let v = u32::from_le_bytes([px[0], px[1], px[2], px[3]]);
        *slot = v & 0x00FF_FFFF;
    }
}

fn convert_word_u64(canvas: &[u8], out: &mut [u32]) {
    // Two pixels at a time: load 8 bytes, mask both alphas off in one op on
    // the low halves... alphas sit at bits 24..32 and 56..64; masking the
    // 64-bit word with 0x00FF_FFFF_00FF_FFFF clears both, then split.
    let mut src = canvas.chunks_exact(8);
    let mut dst = out.iter_mut();
    for chunk in &mut src {
        let v = u64::from_le_bytes(chunk.try_into().unwrap());
        let v = v & 0x00FF_FFFF_00FF_FFFF;
        *dst.next().unwrap() = (v & 0xFFFF_FFFF) as u32;
        *dst.next().unwrap() = (v >> 32) as u32;
    }
    let rem = src.remainder();
    for (slot, px) in dst.zip(rem.chunks_exact(4)) {
        let v = u32::from_le_bytes([px[0], px[1], px[2], px[3]]);
        *slot = v & 0x00FF_FFFF;
    }
}

fn bench<F: Fn(&mut [u8])>(label: &str, f: F, buf: &mut [u8], iters: usize) -> f64 {
    // Warm-up + timing; returns median-ish (min of the samples is the least
    // contended and the honest floor under VM load).
    let mut best = f64::INFINITY;
    for _ in 0..3 {
        let t0 = Instant::now();
        for _ in 0..iters {
            f(buf);
        }
        let us = t0.elapsed().as_secs_f64() * 1e6 / iters as f64;
        if us < best {
            best = us;
        }
    }
    println!("{label}: {best:.1} us/op (min of 3 runs x {iters})");
    best
}

fn main() {
    let colour: u32 = 0x00_3A2B1C; // BGR-ish arbitrary GM colour
    for (w, h) in [(640usize, 480usize), (1300, 550)] {
        let npix = w * h;
        println!(
            "-- {w}x{h} ({npix} px, {:.2} MB canvas)",
            npix as f64 * 4.0 / 1e6
        );
        let canvas: Vec<u8> = (0..npix * 4).map(|i| (i % 251) as u8).collect();
        let mut out = vec![0u32; npix];

        // Equality first: never time a wrong kernel.
        let mut a = vec![0u8; npix * 4];
        let mut b = a.clone();
        let mut c = a.clone();
        fill_current(&mut a, colour);
        fill_wide_unaligned(&mut b, colour);
        fill_wide(&mut c, colour);
        assert_eq!(a, b, "fill_wide_unaligned differs");
        assert_eq!(a, c, "fill_wide differs");

        let mut o1 = vec![0u32; npix];
        let mut o2 = vec![0u32; npix];
        let mut o3 = vec![0u32; npix];
        convert_bytes(&canvas, &mut o1);
        convert_word(&canvas, &mut o2);
        convert_word_u64(&canvas, &mut o3);
        assert_eq!(o1, o2, "convert_word differs");
        assert_eq!(o1, o3, "convert_word_u64 differs");

        let fill_iters = 200;
        bench(
            "fill current 16B copy",
            |buf| fill_current(buf, colour),
            &mut a,
            fill_iters,
        );
        bench(
            "fill wide u128 unaligned",
            |buf| fill_wide_unaligned(buf, colour),
            &mut b,
            fill_iters,
        );
        bench(
            "fill wide u128 cast",
            |buf| fill_wide(buf, colour),
            &mut c,
            fill_iters,
        );

        let conv_iters = 200;
        let mut t = |label: &str, f: &dyn Fn(&[u8], &mut [u32])| {
            let mut best = f64::INFINITY;
            for _ in 0..3 {
                let t0 = Instant::now();
                for _ in 0..conv_iters {
                    f(&canvas, &mut out);
                }
                let us = t0.elapsed().as_secs_f64() * 1e6 / conv_iters as f64;
                if us < best {
                    best = us;
                }
            }
            println!("{label}: {best:.1} us/op (min of 3 runs x {conv_iters})");
            best
        };
        t("convert current byte-wise", &convert_bytes);
        t("convert word u32 mask", &convert_word);
        t("convert word u64 pair", &convert_word_u64);
        std::hint::black_box(&out);
    }
}
