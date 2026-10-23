//! The runtime's Renderer over a canvas: depth order, visibility, sub-images.

use crate::canvas::Canvas;
use crate::draw::{blit, blit_part, Blend};
use crate::texture::Texture;
use gmrt::render::Renderer;
use gmrt::world::World;
use std::collections::BTreeMap;

/// One thing to draw: an instance's snapshot, taken when the frame begins so the
/// renderer does not borrow the world the frame loop is mutating.
#[derive(Debug, Clone, Copy)]
pub struct DrawItem {
    pub id: i32,
    pub sprite: i32,
    pub x: f64,
    pub y: f64,
    pub image_index: f64,
    pub xscale: f64,
    pub yscale: f64,
    pub origin: (f64, f64),
}

/// Draws instances in the runner's order: descending depth, then creation order.
pub struct FrameRenderer {
    pub items: BTreeMap<i32, DrawItem>,
    pub canvas: Canvas,
    /// Sprites by index; missing entries draw nothing.
    pub textures: BTreeMap<i32, Vec<Texture>>,
}

impl FrameRenderer {
    pub fn new(width: u32, height: u32) -> Self {
        FrameRenderer {
            items: BTreeMap::new(),
            canvas: Canvas::new(width, height),
            textures: BTreeMap::new(),
        }
    }

    /// Take the frame's snapshot: every visible instance, in the order the
    /// runner draws (depth descending, creation order breaking ties).
    pub fn capture(world: &World, width: u32, height: u32) -> Self {
        let mut r = FrameRenderer::new(width, height);
        let mut ordered: Vec<(f64, i32)> = world
            .live()
            .filter(|i| i.visible)
            .map(|i| (i.depth, i.id))
            .collect();
        ordered.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
        for (_, id) in ordered {
            let Some(inst) = world.get_ref(id) else { continue };
            let sprite = world.sprite_of(inst);
            let origin = world.sprites.get(&sprite).map(|s| (s.xorigin, s.yorigin)).unwrap_or((0.0, 0.0));
            r.items.insert(
                id,
                DrawItem {
                    id,
                    sprite,
                    x: inst.x,
                    y: inst.y,
                    image_index: inst.image_index,
                    xscale: inst.image_xscale,
                    yscale: inst.image_yscale,
                    origin,
                },
            );
        }
        r
    }
}

impl FrameRenderer {
    /// Paint the room behind the instances: its clear colour, then every tile
    /// that names a background this renderer has. Tiles carry `[x, y, bg, sx,
    /// sy, w, h, ...]` with a signed x (a tile at x = -2 is legal), and are drawn
    /// as a source rectangle at a destination of the same size.
    pub fn room(
        &mut self,
        colour: u32,
        tiles: &[(i64, i64, u32, u32, u32, u32, u32)],
        backgrounds: &BTreeMap<u32, Texture>,
    ) {
        self.canvas.fill_gm_colour(colour);
        for (x, y, bg, sx, sy, w, h) in tiles {
            let Some(tex) = backgrounds.get(bg) else { continue };
            blit_part(&mut self.canvas, tex, *sx, *sy, *w, *h, *x as f64, *y as f64, Blend::Normal);
        }
    }
}

impl Renderer for FrameRenderer {
    fn begin(&mut self, _w: u32, _h: u32) {
        // The room's colour is the caller's job (it knows the room record).
    }

    fn instance(&mut self, id: i32) {
        let Some(item) = self.items.get(&id).copied() else { return };
        let Some(frames) = self.textures.get(&item.sprite) else { return };
        if frames.is_empty() {
            return;
        }
        let index = (item.image_index.floor().max(0.0) as usize).min(frames.len() - 1);
        let tex = &frames[index];
        let dest_x = item.x - item.origin.0 * item.xscale;
        let dest_y = item.y - item.origin.1 * item.yscale;
        blit(&mut self.canvas, tex, dest_x, dest_y, item.xscale, item.yscale, Blend::Normal);
    }

    fn end(&mut self) {}
}
