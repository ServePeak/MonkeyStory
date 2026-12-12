//! The runtime's Renderer over a canvas: depth order, visibility, sub-images.

use crate::canvas::Canvas;
use crate::draw::{blit, blit_part, blit_part_ext, blit_tiled, Blend};
use crate::text::{draw_text, draw_text_opt};
use crate::texture::{BackgroundTable, SpriteTable, Texture};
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
        let sx = if v.wview != 0 {
            v.wport as f64 / v.wview as f64
        } else {
            1.0
        };
        let sy = if v.hview != 0 {
            v.hport as f64 / v.hview as f64
        } else {
            1.0
        };
        ViewRect {
            x: v.xview,
            y: v.yview,
            w: v.wview,
            h: v.hview,
            px: v.xport as f64,
            py: v.yport as f64,
            sx,
            sy,
        }
    }
}

/// Draws instances in the runner's order: descending depth, then creation order.
pub struct FrameRenderer {
    pub items: BTreeMap<i32, DrawItem>,
    pub canvas: Canvas,
    /// Sprites by index; missing entries draw nothing. Shared with the caller
    /// rather than copied: the map holds every sub-image of every sprite
    /// (121 MB in MonkeyStory's data), and a room change used to duplicate all
    /// of it for the new renderer.
    pub textures: std::sync::Arc<SpriteTable>,
    /// The room's view, when it has one: the world layer is drawn through it.
    /// The overlay layer is presented with this cleared, because its
    /// coordinates are already physical screen coordinates.
    pub view: Option<ViewRect>,
    /// Sprite origins, so a drawn sprite lands where the runner puts it.
    pub origins: BTreeMap<i32, (f64, f64)>,
    /// Fonts by slot. Shared handles, so a room change clones pointers rather
    /// than every font's six glyph tables and atlas.
    pub fonts: BTreeMap<i32, std::sync::Arc<gmdata::font::Font>>,
    /// Background textures by slot, for tiles and background layers. Shared
    /// for the same reason as `textures`.
    pub backgrounds: std::sync::Arc<BackgroundTable>,
    /// Per background-layer scroll offset, in pixels. The room record's
    /// `hspeed`/`vspeed` are real parallax layers (the city and Luon rooms have
    /// them); the renderer used to draw every layer at its fixed `x`/`y`, so
    /// those layers never moved. One offset per layer index, advanced once on
    /// the behind pass (the first call each frame).
    pub background_offsets: Vec<(f64, f64)>,
    /// Row offset of this renderer's canvas within the full frame: 0 for the
    /// real canvas, the band's top row for a band canvas (see
    /// `background_layers`/`ops_parallel`). Ops and map still compute in
    /// full-frame coordinates; the offset is applied only to the canvas
    /// height-width clip and to the destination y handed to the blitters, so
    /// a band replay lands on exactly the pixels the full-canvas replay
    /// writes there.
    pub y_offset: i64,
    /// Pass 23 pre-raster skip: signature of the last frame this renderer
    /// actually rasterised (None = never). Cleared by `room`,
    /// `capture_into` and canvas resize — anything that invalidates the
    /// composed canvas. Band canvases keep None, so they never skip.
    pub last_raster_signature: Option<gmrt::draw::FrameSignature>,
    /// Signature stashed by `present` for the frame in flight (pass 23).
    /// `background_layers` compares it against `last_raster_signature`;
    /// on a match the clear/behind paint is elided and `frame_skipped`
    /// is set for the rest of the pass.
    pub pending_signature: Option<gmrt::draw::FrameSignature>,
    /// Whether the current frame's raster was elided (pass 23).
    pub frame_skipped: bool,
}

impl FrameRenderer {
    pub fn new(width: u32, height: u32) -> Self {
        FrameRenderer {
            items: BTreeMap::new(),
            canvas: Canvas::new(width, height),
            textures: Default::default(),
            view: None,
            origins: BTreeMap::new(),
            fonts: BTreeMap::new(),
            backgrounds: Default::default(),
            background_offsets: Vec::new(),
            y_offset: 0,
            last_raster_signature: None,
            pending_signature: None,
            frame_skipped: false,
        }
    }

    /// Take the frame's snapshot: every visible instance, in the order the
    /// runner draws (depth descending, creation order breaking ties).
    pub fn capture(world: &World, width: u32, height: u32) -> Self {
        let mut r = FrameRenderer::new(width, height);
        r.snapshot(world);
        r
    }

    /// A renderer with no surface yet, so a room change can hand
    /// `capture_into` the outgoing canvas instead of allocating another one.
    pub fn blank() -> Self {
        FrameRenderer::new(0, 0)
    }

    /// Take a new room's snapshot into an existing renderer, resizing its
    /// canvas in place (E2). A door between two rooms used to build a whole
    /// new renderer, and with it another 1.17 MB zeroed surface.
    pub fn capture_into(&mut self, world: &World, width: u32, height: u32) {
        self.canvas.resize(width, height);
        self.view = None;
        // Per-layer scroll offsets belong to the room being left.
        self.background_offsets.clear();
        // The canvas was resized/replaced: last frame's composition is gone.
        self.invalidate_skip();
        self.snapshot(world);
    }

    fn snapshot(&mut self, world: &World) {
        let mut ordered: Vec<(f64, i32)> = world
            .live()
            .filter(|i| i.visible)
            .map(|i| (i.depth, i.id))
            .collect();
        ordered.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.1.cmp(&b.1))
        });
        self.items.clear();
        // Refresh origins in place on a reused renderer (capture_into):
        // collect() built a whole new BTreeMap per room change and dropped
        // the old one's nodes. Insert overwrites in place; only a sprite
        // that disappeared from the new world's table needs a retain pass.
        for (i, s) in world.sprites.iter() {
            self.origins.insert(*i, (s.xorigin, s.yorigin));
        }
        self.origins.retain(|k, _| world.sprites.contains_key(k));
        for (_, id) in ordered {
            let Some(inst) = world.get_ref(id) else {
                continue;
            };
            let sprite = world.sprite_of(inst);
            let origin = world
                .sprites
                .get(&sprite)
                .map(|s| (s.xorigin, s.yorigin))
                .unwrap_or((0.0, 0.0));
            self.items.insert(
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
    }
}

impl FrameRenderer {
    /// Fill the room's clear colour and take the background textures. The
    /// tiles themselves are drawn by the draw pass (`Op::Tile`), depth-sorted
    /// with the instances the way the runner's own draw list is.
    /// Drop the last-raster signature (pass 23): the composed canvas no
    /// longer holds a reusable frame (room entry, resize, clear).
    fn invalidate_skip(&mut self) {
        self.last_raster_signature = None;
        self.pending_signature = None;
        self.frame_skipped = false;
    }

    /// Fold this renderer's inputs into a frame signature (pass 23):
    /// canvas size, texture/font/background Arc identities, and the full
    /// origins map (id + f64 bits; completeness over sampling — ~957
    /// entries, folded every armed frame). Returns false for band
    /// canvases (y_offset != 0) and empty surfaces: they never skip.
    pub fn signature_inputs_fold(
        &self,
        h: &mut gmrt::draw::SignatureHasher,
        layers: &[gmdata::room::BackgroundLayer],
    ) -> bool {
        if self.y_offset != 0 || self.canvas.width == 0 || self.canvas.height == 0 {
            return false;
        }
        h.word(0x4652_414d); // "FRAM"
        h.u32(self.canvas.width);
        h.u32(self.canvas.height);
        h.word(std::sync::Arc::as_ptr(&self.textures) as *const u8 as usize as u64);
        h.word(std::sync::Arc::as_ptr(&self.backgrounds) as *const u8 as usize as u64);
        h.word(self.textures.len() as u64);
        h.word(self.backgrounds.len() as u64);
        h.word(self.fonts.len() as u64);
        for (slot, font) in self.fonts.iter() {
            h.i32(*slot);
            h.word(std::sync::Arc::as_ptr(font) as *const u8 as usize as u64);
        }
        // Background offsets AFTER this frame's advance: the behind pass
        // adds hspeed/vspeed per enabled layer (missing entries start at
        // 0.0, exactly `advance_offsets`). A moving parallax layer changes
        // the signature every frame and so never skips; a still one keeps
        // a stable signature and skips.
        h.word(layers.len() as u64);
        for (i, layer) in layers.iter().enumerate() {
            let (ox, oy) = self
                .background_offsets
                .get(i)
                .copied()
                .unwrap_or((0.0, 0.0));
            if layer.enabled {
                h.f64(ox + layer.hspeed as f64);
                h.f64(oy + layer.vspeed as f64);
            } else {
                h.f64(ox);
                h.f64(oy);
            }
        }
        h.word(self.origins.len() as u64);
        for (id, (ox, oy)) in self.origins.iter() {
            h.i32(*id);
            h.f64(*ox);
            h.f64(*oy);
        }
        true
    }

    pub fn room(&mut self, colour: u32, backgrounds: &std::sync::Arc<BackgroundTable>) {
        // A fresh clear replaces the composed frame: no reuse after this.
        self.invalidate_skip();
        self.canvas.fill_gm_colour(colour);
        // The caller repeats this every frame to clear the canvas. The
        // background map is large (every texture's pixels), so cloning it
        // per frame dominated the frame time; the first call is enough.
        if self.backgrounds.is_empty() {
            self.backgrounds = std::sync::Arc::clone(backgrounds);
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
    /// Advance every layer's scroll offset exactly as the behind pass
    /// does (pass 23, shared by `layers` and the skip path).
    fn advance_offsets(&mut self, layers: &[gmdata::room::BackgroundLayer]) {
        if self.background_offsets.len() < layers.len() {
            self.background_offsets.resize(layers.len(), (0.0, 0.0));
        }
        for (i, layer) in layers.iter().enumerate() {
            if layer.enabled {
                self.background_offsets[i].0 += layer.hspeed as f64;
                self.background_offsets[i].1 += layer.vspeed as f64;
            }
        }
    }

    pub fn layers(
        &mut self,
        behind: bool,
        layers: &[gmdata::room::BackgroundLayer],
        backgrounds: &BackgroundTable,
        room: (u32, u32),
    ) {
        // The behind pass runs once per frame, before the draw list; advance
        // every layer there, including foreground layers drawn by the later
        // pass. The later pass reuses the same offsets.
        // Pass 23: the foreground pass (`behind == false`) is called by the
        // shell after `present`; on a skipped frame the composed canvas
        // already holds those layers, so repaint nothing. The behind pass
        // on a skipped frame is decided in `background_layers` (which
        // returns before calling us), so this guard only ever fires for
        // the foreground shell call.
        if !behind && self.frame_skipped {
            return;
        }
        if behind {
            self.advance_offsets(layers);
        }
        // Banded replay is for genuinely large surfaces only (see
        // `bgra_to_0rgb`): at normal room sizes it measured slower on the
        // Mac than the serial pass, because every frame paid a pool
        // wake/join plus per-band canvas allocation for work the serial
        // tiled blit already finishes in well under a millisecond.
        if self.y_offset == 0 && self.canvas.width as u64 * self.canvas.height as u64 >= 1 << 20 {
            let (w, h) = (self.canvas.width, self.canvas.height);
            let nothing = layers.iter().all(|l| !l.enabled || l.foreground != !behind);
            if !nothing {
                return self.layers_banded(behind, layers, backgrounds, room, w, h);
            }
        }
        self.layers_serial(behind, layers, backgrounds, room);
    }

    /// Draw this pass's layers (already offset-advanced) into the rows below
    /// `y_offset` by replaying the serial pass against a band canvas: the
    /// band is a shifted copy of the canvas, the view is lifted by the same
    /// shift, and the paint is clipped to the band's rows. Sampling and
    /// blending arithmetic are unchanged, so the rows are byte-identical.
    fn layers_banded(
        &mut self,
        behind: bool,
        layers: &[gmdata::room::BackgroundLayer],
        backgrounds: &BackgroundTable,
        room: (u32, u32),
        w: u32,
        h: u32,
    ) {
        use rayon::prelude::*;
        // Every layer form paints pixels independently of canvas height:
        // sampling is computed from (dest - origin), and both shift by the
        // same band offset, so tiled, stretched and plain layers all replay
        // byte-identically into a band. (Lines and ellipse outlines are the
        // canvas-dependent walks; they live in the op pass, not here.)
        let bands = rayon::current_num_threads()
            .min(8)
            .min(h as usize / 64)
            .max(1);
        if bands <= 1 {
            return self.layers_serial(behind, layers, backgrounds, room);
        }
        let rows_per = (h as usize).div_ceil(bands);
        let offsets = self.background_offsets.clone();
        let view = self.view;
        let textures = std::sync::Arc::clone(&self.textures);
        let fonts = self.fonts.clone();
        let backgrounds_arc = std::sync::Arc::clone(&self.backgrounds);
        let mut out: Vec<&mut [u8]> = Vec::with_capacity(bands);
        {
            let mut rest: &mut [u8] = &mut self.canvas.pixels;
            for b in 0..bands {
                let lo = b * rows_per;
                let hi = ((b + 1) * rows_per).min(h as usize);
                let rows = hi.saturating_sub(lo);
                if rows == 0 {
                    break;
                }
                let (band_slice, tail) =
                    std::mem::take(&mut rest).split_at_mut(rows * w as usize * 4);
                out.push(band_slice);
                rest = tail;
            }
        }
        out.par_iter_mut().enumerate().for_each(|(band, slice)| {
            let lo = band * rows_per;
            let rows = slice.len() / (w as usize * 4);
            let mut bg = FrameRenderer::new(w, rows as u32);
            // `FrameRenderer::new` zero-filled a fresh canvas only for the
            // next line to overwrite it with the slice copy; reuse that
            // allocation instead of allocating twice per band per frame.
            bg.canvas.pixels.clear();
            bg.canvas.pixels.extend_from_slice(slice);
            bg.y_offset = lo as i64;
            bg.view = view;
            bg.textures = std::sync::Arc::clone(&textures);
            bg.fonts = fonts.clone();
            bg.backgrounds = std::sync::Arc::clone(&backgrounds_arc);
            bg.background_offsets = offsets.clone();
            bg.layers_serial(behind, layers, backgrounds, room);
            slice.copy_from_slice(&bg.canvas.pixels);
        });
    }

    fn layers_serial(
        &mut self,
        behind: bool,
        layers: &[gmdata::room::BackgroundLayer],
        backgrounds: &BackgroundTable,
        room: (u32, u32),
    ) {
        for (index, layer) in layers.iter().enumerate() {
            if !layer.enabled || layer.foreground != !behind {
                continue;
            }
            let Some(tex) = backgrounds.get(&layer.background) else {
                continue;
            };
            if tex.width == 0 || tex.height == 0 {
                continue;
            }
            let tw = tex.width as f64;
            let th = tex.height as f64;
            let (raw_ox, raw_oy) = self
                .background_offsets
                .get(index)
                .copied()
                .unwrap_or((0.0, 0.0));
            if layer.stretch {
                // The loader scales a stretched layer by the room/resource
                // aspect, so it fills the room exactly.
                let (dx, dy) = self.map(0.0, 0.0);
                let (x1, y1) = self.map(room.0 as f64, room.1 as f64);
                blit(
                    &mut self.canvas,
                    tex,
                    dx,
                    dy - self.y_offset as f64,
                    (x1 - dx) / tw,
                    (y1 - dy) / th,
                    Blend::Normal,
                );
                continue;
            }
            // A tiled layer wraps its scroll offset by one tile; the extra
            // tile on the left/top fills the uncovered edge. A non-tiled layer
            // simply moves with its speed.
            let ox = if layer.tile_h {
                raw_ox.rem_euclid(tw)
            } else {
                raw_ox
            };
            let oy = if layer.tile_v {
                raw_oy.rem_euclid(th)
            } else {
                raw_oy
            };
            let base_x = layer.x as f64 + ox;
            let base_y = layer.y as f64 + oy;
            let cols = if layer.tile_h {
                (((room.0 as f64 - base_x) / tw).ceil().max(1.0) as i64) + 1
            } else {
                1
            };
            let rows = if layer.tile_v {
                (((room.1 as f64 - base_y) / th).ceil().max(1.0) as i64) + 1
            } else {
                1
            };
            let first_x = if layer.tile_h && ox != 0.0 {
                base_x - tw
            } else {
                base_x
            };
            let first_y = if layer.tile_v && oy != 0.0 {
                base_y - th
            } else {
                base_y
            };
            // B7: one pass for the whole grid. The view mapping is affine, so
            // at a unit scale the grid is the same integer steps the per-tile
            // loop produced, and the clip and set-up happen once per layer
            // instead of once per tile (a tiled room drew hundreds of them a
            // frame). A non-unit view scale keeps the per-tile calls.
            let scale_x = self.view.map(|v| v.sx).unwrap_or(1.0);
            let scale_y = self.view.map(|v| v.sy).unwrap_or(1.0);
            let (bx, by) = self.map(first_x, first_y);
            let by = by - self.y_offset as f64;
            if scale_x == 1.0 && scale_y == 1.0 {
                blit_tiled(
                    &mut self.canvas,
                    tex,
                    bx,
                    by,
                    1.0,
                    1.0,
                    cols,
                    rows,
                    Blend::Normal,
                );
            } else {
                for ty in 0..rows {
                    for tx in 0..cols {
                        let wx = first_x + tx as f64 * tw;
                        let wy = first_y + ty as f64 * th;
                        let (dx, dy) = self.map(wx, wy);
                        blit(
                            &mut self.canvas,
                            tex,
                            dx,
                            dy - self.y_offset as f64,
                            scale_x,
                            scale_y,
                            Blend::Normal,
                        );
                    }
                }
            }
        }
    }
}

impl Renderer for FrameRenderer {
    fn background_layers(
        &mut self,
        view: Option<&gmrt::view::View>,
        colour: u32,
        layers: &[gmdata::room::BackgroundLayer],
        room: (u32, u32),
    ) {
        self.view = view.map(ViewRect::of);
        // Pass 23 pre-raster skip: an identical signature means the canvas
        // still holds this exact frame. Advance scroll offsets exactly as
        // the behind pass would (parallax must keep moving), paint nothing,
        // and record the elision for `ops`/`layers(false)` this frame.
        if self.y_offset == 0
            && self.pending_signature.is_some()
            && self.pending_signature == self.last_raster_signature
        {
            self.frame_skipped = true;
            self.advance_offsets(layers);
            return;
        }
        self.frame_skipped = false;
        // Same high threshold as `bgra_to_0rgb`: the clear fill at room
        // sizes is ~0.3 ms serial, and a pool join per frame cost more
        // than it saved on the Mac.
        if self.canvas.pixels.len() >= 1 << 22 && rayon::current_num_threads() > 1 {
            use rayon::prelude::*;
            // The clear colour is most of a title frame; splitting it by row
            // bands is a pure fill, so the bytes cannot differ.
            let stride = self.canvas.width as usize * 4;
            if stride > 0 {
                self.canvas
                    .pixels
                    .par_chunks_mut(stride * 16)
                    .for_each(|chunk| {
                        crate::canvas::fill_pixels(chunk, colour);
                    });
            }
        } else {
            self.canvas.fill_gm_colour(colour);
        }
        // `layers` borrows the texture map too. Move it out for the call so the
        // renderer is not borrowed both mutably (canvas/offsets) and
        // immutably (textures); a BTreeMap move is constant time.
        let backgrounds = std::sync::Arc::clone(&self.backgrounds);
        self.layers(true, layers, &backgrounds, room);
        // NOTE: `last_raster_signature` is recorded in `end()`, after the
        // ops passes — recording it here would make `ops` see a match on
        // the very first frame and elide its own paint.
    }
    fn begin(&mut self, _w: u32, _h: u32) {
        // The room's colour is the caller's job (it knows the room record).
    }

    fn ops(&mut self, ops: &[gmrt::draw::Op]) {
        // Pass 23: on a skipped frame `background_layers` already decided;
        // repaint nothing. (Band canvases never carry a pending signature.)
        // The pending==last check also covers frames with no background
        // pass at all, where `background_layers` never ran.
        if self.frame_skipped
            || (self.y_offset == 0
                && self.pending_signature.is_some()
                && self.pending_signature == self.last_raster_signature)
        {
            self.frame_skipped = true;
            return;
        }
        // The banded replay is the default path; small surfaces and band
        // canvases (y_offset != 0) fall back to the serial loop inside it.
        self.ops_parallel(ops);
    }

    fn end(&mut self) {
        // Record what this frame rasterised so an identical next frame
        // skips (pass 23). On a skipped frame this is the same signature.
        self.last_raster_signature = self.pending_signature;
        // Consume the pending signature for this frame (pass 23). It stays
        // in `pending_signature` until the next `present` unstashes/replaces
        // it; clearing here keeps a stray direct `ops` call honest (no
        // signature => never a match).
        self.pending_signature = None;
    }

    fn signature_fold(
        &mut self,
        h: &mut gmrt::draw::SignatureHasher,
        layers: &[gmdata::room::BackgroundLayer],
    ) -> bool {
        self.signature_inputs_fold(h, layers)
    }

    fn set_pending_signature(&mut self, sig: Option<gmrt::draw::FrameSignature>) {
        self.pending_signature = sig;
    }

    fn advance_background_offsets(&mut self, layers: &[gmdata::room::BackgroundLayer]) {
        self.advance_offsets(layers);
    }

    fn frame_was_skipped(&self) -> bool {
        self.frame_skipped
    }

    fn set_view(&mut self, view: Option<&gmrt::view::View>) {
        self.view = view.map(ViewRect::of);
    }
}

impl FrameRenderer {
    /// Draw the frame's calls in parallel: replay the same op list against
    /// one row band each, over the rayon pool. Every op paints pixels
    /// independently (blending is per-pixel local), and each band clips to
    /// its own rows, so the result is byte-identical to the sequential
    /// pass — only stricter agreement on the band edges is needed, and the
    /// clip rectangles already give it. Simulated state never crosses
    /// threads: the ops are pure records by the time the renderer sees
    /// them. Small surfaces stay sequential.
    fn ops_serial(&mut self, ops: &[gmrt::draw::Op]) {
        for op in ops {
            self.op(op);
        }
    }

    fn ops_parallel(&mut self, ops: &[gmrt::draw::Op]) {
        use rayon::prelude::*;
        let (w, h) = (self.canvas.width, self.canvas.height);
        // Lines (Bresenham from the clipped start) and ellipse outlines
        // (sample count from canvas height) depend on the canvas they walk,
        // so a list containing either stays on the serial path rather than
        // risking a pixel difference at a band edge.
        let canvas_dependent = ops.iter().any(|op| match op {
            gmrt::draw::Op::Line { .. } => true,
            gmrt::draw::Op::Ellipse { filled: false, .. } => true,
            _ => false,
        });
        // Only large surfaces band: at room sizes the per-band canvas
        // allocation + slice copies + pool join measured slower than the
        // serial replay on the Mac (see `bgra_to_0rgb`).
        if self.y_offset != 0
            || canvas_dependent
            || ops.is_empty()
            || w == 0
            || (w as u64) * (h as u64) < 1 << 20
            || ops.len() < 64
        {
            self.ops_serial(ops);
            return;
        }
        let bands = rayon::current_num_threads()
            .min(8)
            .min(h as usize / 64)
            .max(1);
        if bands <= 1 {
            self.ops_serial(ops);
            return;
        }
        let rows_per = (h as usize).div_ceil(bands);
        let offsets = self.background_offsets.clone();
        let view = self.view;
        let textures = std::sync::Arc::clone(&self.textures);
        let fonts = self.fonts.clone();
        let backgrounds_arc = std::sync::Arc::clone(&self.backgrounds);
        // Only the origins the op list actually names: cloning the whole
        // map (957 entries) per band per frame would eat the win.
        let mut origins: BTreeMap<i32, (f64, f64)> = BTreeMap::new();
        for op in ops {
            let sprite = match op {
                gmrt::draw::Op::Sprite { sprite, .. }
                | gmrt::draw::Op::SpriteStretched { sprite, .. }
                | gmrt::draw::Op::SpritePart { sprite, .. } => *sprite,
                _ => continue,
            };
            if let Some(o) = self.origins.get(&sprite) {
                origins.insert(sprite, *o);
            }
        }
        let mut slices: Vec<&mut [u8]> = Vec::with_capacity(bands);
        {
            let mut rest: &mut [u8] = &mut self.canvas.pixels;
            for b in 0..bands {
                let lo = b * rows_per;
                let hi = ((b + 1) * rows_per).min(h as usize);
                if hi <= lo {
                    break;
                }
                let (band_slice, tail) =
                    std::mem::take(&mut rest).split_at_mut((hi - lo) * w as usize * 4);
                slices.push(band_slice);
                rest = tail;
            }
        }
        slices.par_iter_mut().enumerate().for_each(|(band, slice)| {
            let lo = band * rows_per;
            let rows = slice.len() / (w as usize * 4);
            let mut bg = FrameRenderer::new(w, rows as u32);
            bg.canvas.pixels.clear();
            bg.canvas.pixels.extend_from_slice(slice);
            bg.y_offset = lo as i64;
            bg.view = view;
            bg.textures = std::sync::Arc::clone(&textures);
            bg.fonts = fonts.clone();
            bg.backgrounds = std::sync::Arc::clone(&backgrounds_arc);
            bg.background_offsets = offsets.clone();
            bg.origins = origins.clone();
            bg.ops_serial(ops);
            slice.copy_from_slice(&bg.canvas.pixels);
        });
    }
}

impl FrameRenderer {
    /// Draw one recorded call. Sprite origins place the sprite the way the
    /// runner does; colour and alpha tint it; the view transform applies last.
    pub fn op(&mut self, op: &gmrt::draw::Op) {
        use gmrt::draw::Op;
        let (sx, sy) = match self.view {
            Some(v) => (v.sx, v.sy),
            None => (1.0, 1.0),
        };
        let yo = self.y_offset as f64;
        match op {
            Op::Sprite {
                sprite,
                subimg,
                x,
                y,
                xscale,
                yscale,
                rot,
                colour,
                alpha,
            } => {
                let Some(frames) = self.textures.get(sprite) else {
                    return;
                };
                if frames.is_empty() {
                    return;
                }
                let index = (subimg.floor().max(0.0) as usize).min(frames.len() - 1);
                let tex = &frames[index];
                let (ox, oy) = self.origins.get(sprite).copied().unwrap_or((0.0, 0.0));
                let (dx, dy) = self.map(x - ox * xscale, y - oy * yscale);
                blit_rotated(
                    &mut self.canvas,
                    tex,
                    dx,
                    dy - yo,
                    xscale * sx,
                    yscale * sy,
                    *rot,
                    *colour,
                    *alpha,
                );
            }
            Op::SpriteStretched {
                sprite,
                subimg,
                x,
                y,
                w,
                h,
                colour,
                alpha,
            } => {
                let Some(frames) = self.textures.get(sprite) else {
                    return;
                };
                if frames.is_empty() {
                    return;
                }
                let index = (subimg.floor().max(0.0) as usize).min(frames.len() - 1);
                let tex = &frames[index];
                let (dx, dy) = self.map(*x, *y);
                if tex.width > 0 && tex.height > 0 {
                    blit_tinted(
                        &mut self.canvas,
                        tex,
                        dx,
                        dy - yo,
                        w * sx / tex.width as f64,
                        h * sy / tex.height as f64,
                        *colour,
                        *alpha,
                    );
                }
            }
            Op::SpritePart {
                sprite,
                subimg,
                left,
                top,
                w,
                h,
                x,
                y,
                xscale,
                yscale,
                colour,
                alpha,
            } => {
                let Some(frames) = self.textures.get(sprite) else {
                    return;
                };
                if frames.is_empty() {
                    return;
                }
                let index = (subimg.floor().max(0.0) as usize).min(frames.len() - 1);
                let tex = &frames[index];
                // A bar whose numerator went below zero (the EXP bar before
                // the 314 XP zero point, or a negative HP/MP fill) computes a
                // negative width. Casting that to u32 made a 4-billion-pixel
                // texture; GM clips it to an empty part instead.
                if !(*w > 0.0) || !(*h > 0.0) {
                    return;
                }
                let left = (*left).max(0.0).min(tex.width as f64) as u32;
                let top = (*top).max(0.0).min(tex.height as f64) as u32;
                let w = (*w).min(tex.width as f64 - left as f64).max(0.0);
                let h = (*h).min(tex.height as f64 - top as f64).max(0.0);
                if w <= 0.0 || h <= 0.0 {
                    return;
                }
                let (dx, dy) = self.map(*x, *y);
                let dy = dy - yo;
                // Draw the sub-rectangle straight out of the source texture:
                // cropping it into a fresh `Texture` first allocated and
                // copied the bar every frame (the HP/MP/EXP bars and ghosts).
                blit_part_ext(
                    &mut self.canvas,
                    tex,
                    left,
                    top,
                    w as u32,
                    h as u32,
                    dx,
                    dy,
                    xscale * sx,
                    yscale * sy,
                    *colour,
                    *alpha,
                );
            }
            Op::Rectangle {
                x1,
                y1,
                x2,
                y2,
                filled,
                colour,
                alpha,
            } => {
                let (dx1, dy1) = self.map(*x1, *y1);
                let (dx2, dy2) = self.map(*x2, *y2);
                draw_rect(
                    &mut self.canvas,
                    dx1,
                    dy1 - yo,
                    dx2,
                    dy2 - yo,
                    *filled,
                    *colour,
                    *alpha,
                    sx,
                );
            }
            Op::Line {
                x1,
                y1,
                x2,
                y2,
                colour,
                alpha,
            } => {
                let (dx1, dy1) = self.map(*x1, *y1);
                let (dx2, dy2) = self.map(*x2, *y2);
                draw_line(
                    &mut self.canvas,
                    dx1,
                    dy1 - yo,
                    dx2,
                    dy2 - yo,
                    *colour,
                    *alpha,
                );
            }
            Op::Ellipse {
                x1,
                y1,
                x2,
                y2,
                filled,
                colour,
                alpha,
            } => {
                let (dx1, dy1) = self.map(*x1, *y1);
                let (dx2, dy2) = self.map(*x2, *y2);
                draw_ellipse(
                    &mut self.canvas,
                    dx1,
                    dy1 - yo,
                    dx2,
                    dy2 - yo,
                    *filled,
                    *colour,
                    *alpha,
                );
            }
            Op::Tile {
                bg,
                sx,
                sy,
                w,
                h,
                x,
                y,
            } => {
                let Some(tex) = self.backgrounds.get(bg) else {
                    return;
                };
                let (dx, dy) = self.map(*x, *y);
                blit_part(
                    &mut self.canvas,
                    tex,
                    *sx,
                    *sy,
                    *w,
                    *h,
                    dx,
                    dy - yo,
                    Blend::Normal,
                );
            }
            Op::Text {
                font,
                text,
                x,
                y,
                colour,
                alpha,
                halign,
                valign,
            } => {
                let Some(f) = self.fonts.get(font) else {
                    return;
                };
                let (dx, dy) = self.map(*x, *y);
                let dy = dy - yo;
                let rgba = bgr_to_bgra(*colour, *alpha);
                // The runner's draw_text (FUN_00549908): split into lines,
                // shift y by the TOTAL height for the alignment (center:
                // count*height/2, bottom: count*height), then per line measure
                // and shift x (center/right), draw, and advance y by the line
                // height.
                // FUN_005493e4 turns \n into \r, coalesces \r\n into one
                // separator and does NOT emit a trailing empty line.
                let line_count = text_line_count(text);
                let line_height = crate::text::line_height(f);
                let mut pen_y = dy;
                match *valign {
                    1 => pen_y -= (line_count as f64 * line_height / 2.0).floor(),
                    2 => pen_y -= line_count as f64 * line_height,
                    _ => {}
                }
                for line in text_lines(text) {
                    let line_x = match *halign {
                        1 => {
                            let width =
                                draw_text_opt(&mut self.canvas, f, line, dx, pen_y, rgba, false)
                                    - dx;
                            dx - (width / 2.0).floor()
                        }
                        2 => {
                            let width =
                                draw_text_opt(&mut self.canvas, f, line, dx, pen_y, rgba, false)
                                    - dx;
                            dx - width
                        }
                        _ => dx,
                    };
                    draw_text(&mut self.canvas, f, line, line_x, pen_y, rgba);
                    pen_y += line_height;
                }
            }
        }
    }
}

/// Alpha-blend one pixel; the canvas stores BGRA bytes and owns the twin's
/// integer source-over math (`Canvas::blend_pixel`).
fn blend(dst: &mut Canvas, x: i64, y: i64, src: [u8; 4]) {
    dst.blend_pixel(x, y, src);
}

/// GM stores colours as 0x00BBGGRR (`c_red` is 255). The canvas and every
/// texture are BGRA byte order, so the red byte must stay in slot 2.
/// Split text the way the runner's `FUN_005493e4` does: both \r and \n
/// separate lines, a trailing \r\n is one separator, and a separator at the
/// end does not create an extra empty line.
///
/// Lazy (B6): a text op used to collect the split into a `Vec<&str>` every
/// frame just to read its length for vertical alignment and then walk it; the
/// walk is now the only pass. Callers that need the count first use
/// `text_line_count`, which does the same scan without allocating.
fn text_lines(text: &str) -> impl Iterator<Item = &str> {
    let bytes = text.as_bytes();
    let mut start = 0;
    let mut i = 0;
    let mut done = false;
    std::iter::from_fn(move || {
        if done {
            return None;
        }
        while i < bytes.len() {
            if bytes[i] == b'\r' || bytes[i] == b'\n' {
                let line = &text[start..i];
                if bytes[i] == b'\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                    i += 1;
                }
                i += 1;
                start = i;
                return Some(line);
            }
            i += 1;
        }
        done = true;
        if start < bytes.len() {
            Some(&text[start..])
        } else {
            None
        }
    })
}

/// How many lines `text_lines` yields, without building them.
fn text_line_count(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut count = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\r' || bytes[i] == b'\n' {
            count += 1;
            if bytes[i] == b'\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                i += 1;
            }
        }
        i += 1;
    }
    if !bytes.is_empty() && bytes[bytes.len() - 1] != b'\r' && bytes[bytes.len() - 1] != b'\n' {
        count += 1;
    }
    count
}

fn bgr_to_bgra(colour: u32, alpha: f64) -> [u8; 4] {
    let r = (colour & 0xFF) as u8;
    let g = ((colour >> 8) & 0xFF) as u8;
    let b = ((colour >> 16) & 0xFF) as u8;
    [b, g, r, (alpha.clamp(0.0, 1.0) * 255.0) as u8]
}

fn blit_tinted(
    dst: &mut Canvas,
    tex: &Texture,
    x: f64,
    y: f64,
    xs: f64,
    ys: f64,
    colour: u32,
    alpha: f64,
) {
    blit_rotated(dst, tex, x, y, xs, ys, 0.0, colour, alpha);
}

/// Blit with an optional rotation (degrees counter-clockwise, GM8's
/// image_angle / draw_sprite_ext rot). Rotation pivots on the ORIGIN — the
/// (x, y) anchor — matching the runner's transform order (translate to
/// origin, rotate, scale, translate back). A zero rotation takes the
/// axis-aligned fast paths.
fn blit_rotated(
    dst: &mut Canvas,
    tex: &Texture,
    x: f64,
    y: f64,
    xs: f64,
    ys: f64,
    rot: f64,
    colour: u32,
    alpha: f64,
) {
    if rot == 0.0 {
        if colour == 0x00FF_FFFF && alpha >= 0.999 {
            blit(dst, tex, x, y, xs, ys, Blend::Normal);
            return;
        }
        if !(x.is_finite() && y.is_finite() && xs.is_finite() && ys.is_finite()) {
            return;
        }
        let tint = bgr_to_bgra(colour, alpha);
        let w = (tex.width as f64 * xs.abs()).round().max(1.0) as i64;
        let h = (tex.height as f64 * ys.abs()).round().max(1.0) as i64;
        let x0 = x.round() as i64;
        let y0 = y.round() as i64;
        let Some((dx_start, dx_end, dy_start, dy_end)) =
            crate::clip::visible(dst.width, dst.height, x0, y0, w, h)
        else {
            return;
        };
        for dy in dy_start..dy_end {
            for dx in dx_start..dx_end {
                let tx = (((dx - x0) as f64 / w as f64) * tex.width as f64) as u32;
                let ty = (((dy - y0) as f64 / h as f64) * tex.height as f64) as u32;
                let p = tex.pixel(
                    tx.min(tex.width.saturating_sub(1)),
                    ty.min(tex.height.saturating_sub(1)),
                );
                if p[3] == 0 {
                    continue;
                }
                // Integer composite, as the twin's render core does:
                // floating-point multiplication drifted one LSB for 154 of
                // the 256x256 alpha pairs.
                let a = crate::canvas::div255(p[3] as u32 * tint[3] as u32) as u8;
                blend(
                    dst,
                    dx,
                    dy,
                    [
                        crate::canvas::div255(p[0] as u32 * tint[0] as u32) as u8,
                        crate::canvas::div255(p[1] as u32 * tint[1] as u32) as u8,
                        crate::canvas::div255(p[2] as u32 * tint[2] as u32) as u8,
                        a,
                    ],
                );
            }
        }
        return;
    }
    if !(x.is_finite() && y.is_finite() && xs.is_finite() && ys.is_finite()) {
        return;
    }
    let tint = bgr_to_bgra(colour, alpha);
    // GM8's transform: the sprite's ORIGIN is the pivot — destination =
    // (x,y) + R(rot) * (source - origin) * scale. Inverse: source = origin +
    // R(-rot) * (dest - (x,y)) / scale. GM rotates counter-clockwise in a
    // y-down screen space, which is the standard matrix with a flipped sin.
    let rad = rot.to_radians();
    let (sin, cos) = rad.sin_cos();
    let fw = tex.width as f64;
    let fh = tex.height as f64;
    // Bounding box: project the four source corners through the forward
    // transform.
    let forward = |sx: f64, sy: f64| {
        let dx = (sx - 0.0) * xs;
        let dy = (sy - 0.0) * ys;
        (x + dx * cos + dy * sin, y - dx * sin + dy * cos)
    };
    let pts = [
        forward(0.0, 0.0),
        forward(fw, 0.0),
        forward(0.0, fh),
        forward(fw, fh),
    ];
    let min_x = pts.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let max_x = pts.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
    let min_y = pts.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let max_y = pts.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    for py in min_y.floor() as i64..max_y.ceil() as i64 {
        for px in min_x.floor() as i64..max_x.ceil() as i64 {
            if px < 0 || py < 0 || px >= dst.width as i64 || py >= dst.height as i64 {
                continue;
            }
            // Inverse-rotate the destination offset back into source space.
            let ox = px as f64 + 0.5 - x;
            let oy = py as f64 + 0.5 - y;
            let sx = (ox * cos - oy * sin) / xs;
            let sy = (ox * sin + oy * cos) / ys;
            if sx < 0.0 || sy < 0.0 || sx >= fw || sy >= fh {
                continue;
            }
            let tx = sx as u32;
            let ty = sy as u32;
            let p = tex.pixel(tx, ty);
            if p[3] == 0 {
                continue;
            }
            let a = crate::canvas::div255(p[3] as u32 * tint[3] as u32) as u8;
            blend(
                dst,
                px,
                py,
                [
                    crate::canvas::div255(p[0] as u32 * tint[0] as u32) as u8,
                    crate::canvas::div255(p[1] as u32 * tint[1] as u32) as u8,
                    crate::canvas::div255(p[2] as u32 * tint[2] as u32) as u8,
                    a,
                ],
            );
        }
    }
}

/// Alpha-blend one pixel into a canvas: exactly `blit_tinted`'s inner
/// loop for a single pixel (the tint multiply, then the private
/// `blend`), exposed for the M3 differential suite. The twin's
/// `twin_px_blend` is the oracle this must match bit-exactly.
/// `src` and `tint` are BGRA, like the canvas.
pub fn tint_blend_pixel(dst: &mut Canvas, x: i64, y: i64, src: [u8; 4], tint: [u8; 4]) {
    if src[3] == 0 {
        return;
    }
    // The twin's twin_px_blend (queue/render.c), bit-exact: two integer
    // stages in the twin's order — the tint multiply floors first, then
    // the source-over composite floors. Combining them into one
    // division drifts a LSB on the boundary values; the differential
    // suite catches exactly that.
    let a = crate::canvas::div255(src[3] as u32 * tint[3] as u32);
    let ia = 255u32 - a;
    let modc = |s: u8, m: u8| crate::canvas::div255(s as u32 * m as u32);
    let mix = |s: u8, m: u8, d: u8| crate::canvas::div255(modc(s, m) * a + d as u32 * ia);
    let out_a = a + crate::canvas::div255(dst.get(x, y)[3] as u32 * ia);
    dst.set(
        x,
        y,
        [
            mix(src[0], tint[0], dst.get(x, y)[0]) as u8,
            mix(src[1], tint[1], dst.get(x, y)[1]) as u8,
            mix(src[2], tint[2], dst.get(x, y)[2]) as u8,
            out_a as u8,
        ],
    );
}

fn draw_rect(
    dst: &mut Canvas,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    filled: bool,
    colour: u32,
    alpha: f64,
    _scale: f64,
) {
    let rgba = bgr_to_bgra(colour, alpha);
    // A rectangle the game computed by dividing by an unset variable is an
    // infinity, which Direct3D clips away and a loop would chase for ever.
    let Some((lx, rx, ty, by)) = crate::clip::clip_rect(dst.width, dst.height, x1, y1, x2, y2)
    else {
        return;
    };
    if filled {
        for y in ty..=by {
            for x in lx..=rx {
                blend(dst, x, y, rgba);
            }
        }
    } else {
        // An outline keeps its edges at the authored coordinates: clipping
        // shortens each edge, it does not move a partly off-canvas edge onto
        // the canvas border (which used to add phantom top/left lines).
        let (x1i, y1i) = (x1.round() as i64, y1.round() as i64);
        let (x2i, y2i) = (x2.round() as i64, y2.round() as i64);
        let (w, h) = (dst.width as i64, dst.height as i64);
        if (0..h).contains(&y1i) {
            for x in lx..=rx {
                blend(dst, x, y1i, rgba);
            }
        }
        if (0..h).contains(&y2i) {
            for x in lx..=rx {
                blend(dst, x, y2i, rgba);
            }
        }
        if (0..w).contains(&x1i) {
            for y in ty..=by {
                blend(dst, x1i, y, rgba);
            }
        }
        if (0..w).contains(&x2i) {
            for y in ty..=by {
                blend(dst, x2i, y, rgba);
            }
        }
    }
}

fn draw_line(dst: &mut Canvas, x1: f64, y1: f64, x2: f64, y2: f64, colour: u32, alpha: f64) {
    // Bresenham, which is what the runner's line drawing reduces to — on the
    // part of the segment that is on the canvas.
    let rgba = bgr_to_bgra(colour, alpha);
    let Some(((sx0, sy0), (sx1, sy1))) =
        crate::clip::clip_line(dst.width, dst.height, x1, y1, x2, y2)
    else {
        return;
    };
    let (mut x0, mut y0) = (sx0, sy0);
    let (x1, y1) = (sx1, sy1);
    let dx = (x1 - x0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let dy = -(y1 - y0).abs();
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        blend(dst, x0, y0, rgba);
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
}

fn draw_ellipse(
    dst: &mut Canvas,
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    filled: bool,
    colour: u32,
    alpha: f64,
) {
    let rgba = bgr_to_bgra(colour, alpha);
    let (cx, cy) = ((x1 + x2) / 2.0, (y1 + y2) / 2.0);
    let (rx, ry) = ((x2 - x1).abs() / 2.0, (y2 - y1).abs() / 2.0);
    if !(cx.is_finite() && cy.is_finite() && rx.is_finite() && ry.is_finite())
        || rx <= 0.0
        || ry <= 0.0
    {
        return;
    }
    // An ellipse that misses the canvas draws nothing, and one that covers it
    // is walked at most around the canvas' own perimeter.
    if crate::clip::clip_rect(dst.width, dst.height, cx - rx, cy - ry, cx + rx, cy + ry).is_none() {
        return;
    }
    if filled {
        // The DnD "filled" checkbox and draw_ellipse's outline=false both
        // mean the interior is painted. The old path always walked the
        // outline, so the teleport ring's filled ellipse drew as a thin oval.
        let y0 = (cy - ry).ceil().max(0.0) as i64;
        let y1 = (cy + ry).floor().min((dst.height - 1) as f64) as i64;
        for y in y0..=y1 {
            let t = (y as f64 - cy) / ry;
            let half = rx * (1.0 - t * t).max(0.0).sqrt();
            let x0 = (cx - half).ceil().max(0.0) as i64;
            let x1 = (cx + half).floor().min((dst.width - 1) as f64) as i64;
            for x in x0..=x1 {
                blend(dst, x, y, rgba);
            }
        }
        return;
    }
    let steps = (((rx + ry) * 4.0) as usize + 8).min(((dst.width + dst.height) as usize) * 8);
    for i in 0..steps {
        let t = i as f64 / steps as f64 * std::f64::consts::TAU;
        let x = cx + rx * t.cos();
        let y = cy + ry * t.sin();
        blend(dst, x.round() as i64, y.round() as i64, rgba);
    }
}
