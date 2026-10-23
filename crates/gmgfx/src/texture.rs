//! Sprites as drawable textures: the sub-image the runtime asks for, bytes
//! unmodified.

use gmdata::sprite::Sprite;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Texture {
    pub width: u32,
    pub height: u32,
    /// BGRA, four bytes per pixel, as the data stores it.
    pub pixels: Vec<u8>,
}

/// One sub-image of a sprite. A 0×0 sub-image is legal in this data and yields
/// an empty texture.
pub fn texture_from_sprite(sprite: &Sprite, index: usize) -> Option<Texture> {
    let frame = sprite.frames.get(index)?;
    Some(Texture {
        width: frame.width,
        height: frame.height,
        pixels: frame.pixels.clone(),
    })
}

impl Texture {
    pub fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        if x >= self.width || y >= self.height {
            return [0, 0, 0, 0];
        }
        let i = ((y * self.width + x) * 4) as usize;
        if i + 4 > self.pixels.len() {
            return [0, 0, 0, 0];
        }
        [
            self.pixels[i],
            self.pixels[i + 1],
            self.pixels[i + 2],
            self.pixels[i + 3],
        ]
    }
}
