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

/// The rectangle the world is drawn through, when the room uses views.
#[derive(Debug, Clone, Copy)]
pub struct ViewRect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub px: f64,
    pub py: f64,
    pub sx: f64,
    pub sy: f64,
}

impl ViewRect {
    /// The first visible view's rectangle, mapped into its port.
    pub fn of(v: &gmrt::view::View) -> Self {
        let sx = if v.wview != 0 { v.wport as f64 / v.wview as f64 } else { 1.0 };
        let sy = if v.hview != 0 { v.hport as f64 / v.hview as f64 } else { 1.0 };
        ViewRect { x: v.xview, y: v.yview, w: v.wview, h: v.hview, px: v.xport as f64, py: v.yport as f64, sx, sy }
    }
}

/// Draws instances in the runner's order: descending depth, then creation order.
pub struct FrameRenderer {
    pub items: BTreeMap<i32, DrawItem>,
    pub canvas: Canvas,
    /// Sprites by index; missing entries draw nothing.
    pub textures: BTreeMap<i32, Vec<Texture>>,
    /// The room's view, when it has one: everything is drawn through it.
    pub view: Option<ViewRect>,
}

impl FrameRenderer {
    pub fn new(width: u32, height: u32) -> Self {
        FrameRenderer {
            items: BTreeMap::new(),
            canvas: Canvas::new(width, height),
            textures: BTreeMap::new(),
            view: None,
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
            let (dx, dy) = self.map(*x as f64, *y as f64);
            blit_part(&mut self.canvas, tex, *sx, *sy, *w, *h, dx, dy, Blend::Normal);
        }
    }

    /// World coordinates to canvas coordinates: through the view when there is
    /// one, otherwise one to one.
    fn map(&self, x: f64, y: f64) -> (f64, f64) {
        match &self.view {
            Some(v) => (
                (x - v.x as f64) * v.sx + v.px,
                (y - v.y as f64) * v.sy + v.py,
            ),
            None => (x, y),
        }
    }

    /// Draw one background layer, tiled as the layer says. `behind` selects the
    /// layers that draw under the instances; the others are drawn by `end`.
    pub fn layers(
        &mut self,
        behind: bool,
        layers: &[gmdata::room::BackgroundLayer],
        backgrounds: &BTreeMap<u32, Texture>,
        room: (u32, u32),
    ) {
        for layer in layers {
            if !layer.enabled || layer.foreground != !behind {
                continue;
            }
            let Some(tex) = backgrounds.get(&layer.background) else { continue };
            if tex.width == 0 || tex.height == 0 {
                continue;
            }
            let tw = tex.width as f64;
            let th = tex.height as f64;
            if layer.stretch {
                // The loader scales a stretched layer by the room/resource
                // aspect, so it fills the room exactly.
                let (dx, dy) = self.map(0.0, 0.0);
                let (x1, y1) = self.map(room.0 as f64, room.1 as f64);
                blit(&mut self.canvas, tex, dx, dy, (x1 - dx) / tw, (y1 - dy) / th, Blend::Normal);
                continue;
            }
            let cols = if layer.tile_h { ((room.0 as f64 - layer.x as f64) / tw).ceil().max(1.0) as i64 } else { 1 };
            let rows = if layer.tile_v { ((room.1 as f64 - layer.y as f64) / th).ceil().max(1.0) as i64 } else { 1 };
            for ty in 0..rows {
                for tx in 0..cols {
                    let wx = layer.x as f64 + tx as f64 * tw;
                    let wy = layer.y as f64 + ty as f64 * th;
                    let (dx, dy) = self.map(wx, wy);
                    let scale_x = self.view.map(|v| v.sx).unwrap_or(1.0);
                    let scale_y = self.view.map(|v| v.sy).unwrap_or(1.0);
                    blit(&mut self.canvas, tex, dx, dy, scale_x, scale_y, Blend::Normal);
                }
            }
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
        let (dest_x, dest_y) = self.map(item.x - item.origin.0 * item.xscale, item.y - item.origin.1 * item.yscale);
        let (sx, sy) = match self.view {
            Some(v) => (v.sx, v.sy),
            None => (1.0, 1.0),
        };
        blit(&mut self.canvas, tex, dest_x, dest_y, item.xscale * sx, item.yscale * sy, Blend::Normal);
    }

    fn end(&mut self) {}
}
