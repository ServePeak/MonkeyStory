//! A frame buffer with the primitives the runner draws with.
//!
//! Pixels are 32-bit as the data stores them, in a `Vec<u8>` of BGRA order: the
//! byte order is what the sprite bitmaps carry, and Task 5's fingerprint is what
//! would change if this is wrong.

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Canvas {
    pub width: u32,
    pub height: u32,
    /// BGRA, four bytes per pixel, row-major.
    pub pixels: Vec<u8>,
}

/// Fill a BGRA byte slice with a GM BGR colour (see `Canvas::fill_gm_colour`).
/// Free-standing so the renderer's row-band background pass can fill one band
/// slice per worker thread without the rest of the canvas in scope.
pub fn fill_pixels(pixels: &mut [u8], bgr: u32) {
    let r = (bgr & 0xFF) as u8;
    let g = ((bgr >> 8) & 0xFF) as u8;
    let b = ((bgr >> 16) & 0xFF) as u8;
    // Sixteen bytes at a time: a repeated four-pixel pattern stored with
    // one wide copy. The earlier four-byte chunk loop left the compiler
    // with a per-pixel copy it did not widen, and the fill alone cost
    // ~1.3 ms of a 640x480 title frame on the VM probe.
    let quad = [b, g, r, 0xFF];
    let mut wide = [0u8; 16];
    for i in 0..4 {
        wide[i * 4..i * 4 + 4].copy_from_slice(&quad);
    }
    let mut chunks = pixels.chunks_exact_mut(16);
    for px in &mut chunks {
        px.copy_from_slice(&wide);
    }
    for px in chunks.into_remainder().as_chunks_mut::<4>().0 {
        px.copy_from_slice(&quad);
    }
}

/// Serial BGRA -> 0RGB core (one `chunks_exact(4)` walk). Kept as the
/// reference the parallel paths must match byte for byte.
fn bgra_to_0rgb_serial(canvas: &[u8], out: &mut [u32]) {
    bgra_to_0rgb_serial_dispatch(canvas, out);
}

/// Scalar BGRA -> 0RGB walk (the reference above). Split from `bgra_to_0rgb_serial`
/// so the AVX2 path can fall back to it per-tail.
fn bgra_to_0rgb_scalar(canvas: &[u8], out: &mut [u32]) {
    for (slot, px) in out.iter_mut().zip(canvas.chunks_exact(4)) {
        let b = px[0] as u32;
        let g = px[1] as u32;
        let r = px[2] as u32;
        *slot = (r << 16) | (g << 8) | b;
    }
}

/// AVX2 BGRA -> 0RGB (device-opt pass 2026-12-12): 8 pixels per iter.
/// Per pixel: load BGRA quad, shuffle to RGBA bytes `(r,g,b,0)`, store as
/// the `u32` slot (little-endian => `(r<<16)|(g<<8)|b`). The 256-bit
/// shuffle control is per-128-bit-lane on this encoding, so each lane's
/// indices address its own half — the mask below is the per-lane absolute
/// form verified byte-equal to the scalar walk in `tests::bgra_to_0rgb_...`.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2")]
unsafe fn bgra_to_0rgb_avx2(canvas: &[u8], out: &mut [u32]) {
    use std::arch::x86_64::*;
    let n = out.len().min(canvas.len() / 4);
    let wide = n / 8;
    let mask = _mm256_setr_epi8(
        0, 1, 2, -128, 4, 5, 6, -128, 8, 9, 10, -128, 12, 13, 14, -128, 0, 1, 2, -128, 4, 5, 6,
        -128, 8, 9, 10, -128, 12, 13, 14, -128,
    );
    for i in 0..wide {
        let s = canvas.as_ptr().add(i * 32);
        let v = _mm256_loadu_si256(s as *const __m256i);
        let r = _mm256_shuffle_epi8(v, mask);
        _mm256_storeu_si256(out.as_mut_ptr().add(i * 8) as *mut __m256i, r);
    }
    let done = wide * 8;
    bgra_to_0rgb_scalar(&canvas[done * 4..], &mut out[done..]);
}

/// Dispatch: AVX2 when the host has it (this Mac does; the check is cached
/// by `is_x86_feature_detected`), scalar elsewhere. The serial wrapper
/// above keeps its name for the parallel-band callers.
fn bgra_to_0rgb_serial_dispatch(canvas: &[u8], out: &mut [u32]) {
    #[cfg(target_arch = "x86_64")]
    {
        if is_x86_feature_detected!("avx2") {
            // SAFETY: feature checked above; slices were truncated to the
            // same pixel count by the caller.
            unsafe { bgra_to_0rgb_avx2(canvas, out) };
            return;
        }
    }
    bgra_to_0rgb_scalar(canvas, out);
}

/// Convert canvas BGRA bytes to the 0RGB `u32` slice a window presents,
/// truncating to whichever of `canvas`/`out` is shorter (the call sites zip
/// the same way). Only very large surfaces (at least a megapixel, ~3x the
/// 1300x550 cage room) split the walk into 64-row bands over the process
/// rayon pool — the bands are disjoint slices, so the result is
/// byte-identical to the serial walk. The threshold is deliberately high:
/// the first version of this pass split at 16K pixels and on the Mac every
/// title frame (640x480) paid a pool wake/join for a sub-millisecond walk,
/// which measured *slower* than serial (title present 3-5 ms -> 10-27 ms);
/// the VM probe that motivated it had back-to-back iterations keeping the
/// pool hot, unlike a 30 Hz frame that goes cold between presents.
/// `width` is the canvas row length in pixels.
pub fn bgra_to_0rgb(canvas: &[u8], out: &mut [u32], width: usize) {
    let n = out.len().min(canvas.len() / 4);
    if n == 0 {
        return;
    }
    let out = &mut out[..n];
    let canvas = &canvas[..n * 4];
    if n < 1 << 20 || width == 0 || width > n {
        bgra_to_0rgb_serial(canvas, out);
        return;
    }
    use rayon::prelude::*;
    let chunk_px = width.saturating_mul(64);
    out.par_chunks_mut(chunk_px)
        .zip(canvas.par_chunks(chunk_px * 4))
        .for_each(|(o, c)| bgra_to_0rgb_serial(c, o));
}

/// Exact flooring division by 255 for the range every channel product in
/// the blend paths can reach (`x <= 255*255 = 65025`): `(x + 1 + (x >> 8)) >> 8`
/// equals `x / 255` for all `x <= 65534` (exhaustively checked in the tests
/// below; only the unreachable sentinel 65535 differs). The compiler turns
/// this into shifts/adds instead of a division instruction; the result is
/// byte-identical to the `/ 255` it replaces. Callers must keep the two
/// staged floors of the tinted path separate — this only speeds each stage.
pub const fn div255(x: u32) -> u32 {
    (x + 1 + (x >> 8)) >> 8
}

impl Canvas {
    /// A zero-filled RGBA canvas of the given size.
    pub fn new(width: u32, height: u32) -> Self {
        Canvas {
            width,
            height,
            pixels: vec![0; width as usize * height as usize * 4],
        }
    }

    /// Fill the whole canvas with a colour given as GM's BGR integer
    /// (0x00BBGGRR; `c_red` is 0x0000FF, `c_blue` is 0xFF0000).
    pub fn fill_gm_colour(&mut self, bgr: u32) {
        fill_pixels(&mut self.pixels, bgr);
    }

    /// Resize the surface in place, keeping the allocation. The caller fills
    /// the buffer before drawing, so stale pixels are not a concern.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width;
        self.height = height;
        self.pixels.resize(width as usize * height as usize * 4, 0);
    }

    /// Whether `(x, y)` addresses a pixel of this canvas.
    pub fn in_bounds(&self, x: i64, y: i64) -> bool {
        x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height
    }

    /// Write one pixel; out-of-bounds writes are dropped.
    pub fn set(&mut self, x: i64, y: i64, px: [u8; 4]) {
        if !self.in_bounds(x, y) {
            return;
        }
        let i = ((y as u32 * self.width + x as u32) * 4) as usize;
        self.pixels[i..i + 4].copy_from_slice(&px);
    }

    /// Composite one BGRA pixel over the canvas with the runner's source-over
    /// blend (the twin's `twin_px_blend`, integer math). Text glyphs and the
    /// renderer's primitives both use it, so a translucent draw looks the same
    /// whichever path produced it.
    pub fn blend_pixel(&mut self, x: i64, y: i64, src: [u8; 4]) {
        if !self.in_bounds(x, y) || src[3] == 0 {
            return;
        }
        if src[3] == 255 {
            // mix(s, d) with ia = 0 is exactly s, and out_a is 255, so the
            // general path is a pointless get/mix for a fully opaque pixel.
            self.set(x, y, src);
            return;
        }
        let under = self.get(x, y);
        let a = src[3] as u32;
        let ia = 255u32 - a;
        let mix = |s: u8, d: u8| div255(s as u32 * a + d as u32 * ia) as u8;
        let out_a = a + div255(under[3] as u32 * ia);
        self.set(
            x,
            y,
            [
                mix(src[0], under[0]),
                mix(src[1], under[1]),
                mix(src[2], under[2]),
                out_a as u8,
            ],
        );
    }

    /// Read one pixel; out-of-bounds reads are transparent black.
    pub fn get(&self, x: i64, y: i64) -> [u8; 4] {
        if !self.in_bounds(x, y) {
            return [0, 0, 0, 0];
        }
        let i = ((y as u32 * self.width + x as u32) * 4) as usize;
        [
            self.pixels[i],
            self.pixels[i + 1],
            self.pixels[i + 2],
            self.pixels[i + 3],
        ]
    }

    /// Write the canvas as a binary PPM, which needs no encoder to inspect.
    pub fn save_ppm(&self, path: &str) -> std::io::Result<()> {
        use std::io::Write;
        let mut out = Vec::with_capacity(self.pixels.len() / 4 * 3 + 32);
        out.extend_from_slice(format!("P6\n{} {}\n255\n", self.width, self.height).as_bytes());
        for px in self.pixels.as_chunks::<4>().0 {
            // PPM is RGB; the canvas stores BGRA.
            out.push(px[2]);
            out.push(px[1]);
            out.push(px[0]);
        }
        std::fs::File::create(path)?.write_all(&out)
    }

    /// Write the frame as a PNG, optionally scaled by an integer factor with
    /// nearest-neighbour sampling. PPM is the pixel-exact form the tests use;
    /// this is the one images and icons want.
    pub fn save_png(&self, path: &str, scale: u32) -> std::io::Result<()> {
        let scale = scale.max(1);
        let (w, h) = (self.width * scale, self.height * scale);
        // Raw scanlines with filter byte 0, which is what PNG expects.
        let mut raw = Vec::with_capacity((h * (1 + w * 4)) as usize);
        for y in 0..h {
            raw.push(0);
            let sy = y / scale;
            for x in 0..w {
                let sx = x / scale;
                let at = ((sy * self.width + sx) * 4) as usize;
                // BGRA in, RGBA out.
                raw.push(self.pixels[at + 2]);
                raw.push(self.pixels[at + 1]);
                raw.push(self.pixels[at]);
                raw.push(self.pixels[at + 3]);
            }
        }
        let mut png = Vec::with_capacity(raw.len() / 3 + 128);
        png.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]);
        let mut ihdr = Vec::with_capacity(13);
        ihdr.extend_from_slice(&w.to_be_bytes());
        ihdr.extend_from_slice(&h.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);
        chunk(&mut png, b"IHDR", &ihdr);
        chunk(
            &mut png,
            b"IDAT",
            &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6),
        );
        chunk(&mut png, b"IEND", &[]);
        std::fs::write(path, png)
    }

    /// A cheap stable fingerprint of the buffer, for frame comparisons.
    ///
    /// FNV-1a over 64-bit words rather than bytes: the hash is only ever
    /// compared with another hash from this same function (never with a
    /// recorded value), and the byte-at-a-time loop ran at 561 MB/s — 2.19 ms
    /// for one 640x480 canvas, which is too slow to decide per frame whether
    /// anything changed (A3). The tail is still hashed byte-wise so a change in
    /// the last pixels is seen.
    pub fn fingerprint(&self) -> u64 {
        const PRIME: u64 = 0x0000_0100_0000_01b3;
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut words = self.pixels.chunks_exact(8);
        for w in &mut words {
            let word = u64::from_le_bytes([w[0], w[1], w[2], w[3], w[4], w[5], w[6], w[7]]);
            h ^= word;
            h = h.wrapping_mul(PRIME);
        }
        for b in words.remainder() {
            h ^= *b as u64;
            h = h.wrapping_mul(PRIME);
        }
        h
    }
}

/// One PNG chunk: length, type, data, CRC over type and data.
fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut crc = Crc32::new();
    crc.update(kind);
    crc.update(data);
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    out.extend_from_slice(&crc.finish().to_be_bytes());
}

/// The CRC-32 PNG uses, table-free (the frames are small).
struct Crc32 {
    value: u32,
}

impl Crc32 {
    fn new() -> Self {
        Crc32 { value: 0xffff_ffff }
    }

    fn update(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.value ^= *byte as u32;
            for _ in 0..8 {
                let mask = if self.value & 1 != 0 { 0xedb8_8320 } else { 0 };
                self.value = (self.value >> 1) ^ mask;
            }
        }
    }

    fn finish(self) -> u32 {
        self.value ^ 0xffff_ffff
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn div255_is_exact_flooring_division_on_the_reachable_range() {
        for x in 0..=65025u32 {
            assert_eq!(div255(x), x / 255, "div255({x})");
        }
        // The blend path's largest intermediate: 255*254 + 255*1 style sums
        // stay <= 65025, but out_a's product peaks at 255*254.
        for x in 65026..=65534u32 {
            assert_eq!(div255(x), x / 255, "div255({x})");
        }
    }

    #[test]
    fn a_new_canvas_is_black_and_the_room_colour_can_fill_it() {
        let mut c = Canvas::new(4, 3);
        assert_eq!(c.pixels.len(), 4 * 3 * 4);
        c.fill_gm_colour(0x00C0_C0C0);
        assert_eq!(c.get(0, 0), [0xC0, 0xC0, 0xC0, 0xFF]);
        assert_eq!(c.get(3, 2), [0xC0, 0xC0, 0xC0, 0xFF]);
    }

    #[test]
    fn set_and_get_round_trip_and_out_of_bounds_is_a_no_op() {
        let mut c = Canvas::new(2, 2);
        c.set(1, 1, [1, 2, 3, 4]);
        assert_eq!(c.get(1, 1), [1, 2, 3, 4]);
        c.set(-1, 0, [9, 9, 9, 9]);
        c.set(2, 0, [9, 9, 9, 9]);
        assert_eq!(c.get(-1, 0), [0, 0, 0, 0]);
        assert_eq!(c.get(2, 0), [0, 0, 0, 0]);
    }

    #[test]
    fn the_fingerprint_is_stable_and_sensitive() {
        let mut a = Canvas::new(2, 2);
        a.fill_gm_colour(0xFFFFFF);
        let mut b = a.clone();
        assert_eq!(a.fingerprint(), b.fingerprint());
        b.set(0, 0, [0, 0, 0, 255]);
        assert_ne!(a.fingerprint(), b.fingerprint());
    }

    #[test]
    fn the_fingerprint_sees_the_last_bytes_of_the_buffer() {
        // 3x3 is 36 bytes: four 8-byte words plus a 4-byte tail, so this covers
        // the byte-wise remainder as well as the last word.
        let mut a = Canvas::new(3, 3);
        a.fill_gm_colour(0x102030);
        let before = a.fingerprint();
        let last = a.pixels.len() - 1;
        a.pixels[last] ^= 1;
        assert_ne!(before, a.fingerprint(), "the tail byte is hashed");

        let mut b = Canvas::new(1, 1);
        b.fill_gm_colour(0xFFFFFF);
        let before = b.fingerprint();
        b.pixels[0] ^= 1;
        assert_ne!(
            before,
            b.fingerprint(),
            "a canvas shorter than one word is hashed"
        );
    }

    #[test]
    fn bgra_to_0rgb_dispatch_matches_scalar_reference() {
        // Every length class: empty, sub-word, exact 8px block, tail
        // remainders, and the two room sizes. The AVX2 path and the scalar
        // reference must agree byte for byte (0RGB slot = (r<<16)|(g<<8)|b).
        for &n in &[0usize, 1, 3, 7, 8, 9, 15, 16, 17, 640 * 480, 1300 * 550] {
            let mut canvas = vec![0u8; n * 4];
            for (i, px) in canvas.iter_mut().enumerate() {
                *px = ((i * 31 + 7) & 0xff) as u8;
            }
            let mut want = vec![0u32; n];
            bgra_to_0rgb_scalar(&canvas, &mut want);
            let mut got = vec![0u32; n];
            bgra_to_0rgb_serial(&canvas, &mut got);
            assert_eq!(got, want, "n={n}");
            // Truncation: shorter out/canvas wins, same as the callers zip.
            let mut short = vec![0xdead_beefu32; n / 2];
            bgra_to_0rgb_serial(&canvas, &mut short);
            assert_eq!(&short[..], &want[..n / 2], "truncated n={n}");
        }
    }
}
