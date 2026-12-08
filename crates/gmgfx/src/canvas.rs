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

impl Canvas {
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
        let r = (bgr & 0xFF) as u8;
        let g = ((bgr >> 8) & 0xFF) as u8;
        let b = ((bgr >> 16) & 0xFF) as u8;
        for px in self.pixels.chunks_exact_mut(4) {
            px[0] = b;
            px[1] = g;
            px[2] = r;
            px[3] = 0xFF;
        }
    }

    pub fn in_bounds(&self, x: i64, y: i64) -> bool {
        x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height
    }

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
        let mix = |s: u8, d: u8| ((s as u32 * a + d as u32 * ia) / 255) as u8;
        let out_a = a + under[3] as u32 * ia / 255;
        self.set(x, y, [
            mix(src[0], under[0]),
            mix(src[1], under[1]),
            mix(src[2], under[2]),
            out_a as u8,
        ]);
    }

    pub fn get(&self, x: i64, y: i64) -> [u8; 4] {
        if !self.in_bounds(x, y) {
            return [0, 0, 0, 0];
        }
        let i = ((y as u32 * self.width + x as u32) * 4) as usize;
        [self.pixels[i], self.pixels[i + 1], self.pixels[i + 2], self.pixels[i + 3]]
    }

    /// Write the canvas as a binary PPM, which needs no encoder to inspect.
    pub fn save_ppm(&self, path: &str) -> std::io::Result<()> {
        use std::io::Write;
        let mut out = Vec::with_capacity(self.pixels.len() / 4 * 3 + 32);
        out.extend_from_slice(format!("P6\n{} {}\n255\n", self.width, self.height).as_bytes());
        for px in self.pixels.chunks_exact(4) {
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
        chunk(&mut png, b"IDAT", &miniz_oxide::deflate::compress_to_vec_zlib(&raw, 6));
        chunk(&mut png, b"IEND", &[]);
        std::fs::write(path, png)
    }

    /// A cheap stable fingerprint of the buffer, for frame comparisons.
    pub fn fingerprint(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in &self.pixels {
            h ^= *b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
        h
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
