//! The seam to the drawing layer. `gmrt` never draws; it tells a renderer what
//! the frame needs, in the runner's order.

/// What the frame loop asks of the drawing layer.
pub trait Renderer {
    /// Begin the draw phase for a room (`FUN_0053ab34`'s begin).
    fn begin(&mut self, room_width: u32, room_height: u32);
    /// Draw the frame's calls, in the order the Draw events made them.
    fn ops(&mut self, ops: &[crate::draw::Op]);
    /// End the draw phase and present.
    fn end(&mut self);
    /// Draw the room's behind background layers through the camera that the
    /// frame just followed. `FUN_004bf830` calls `FUN_004beca4` BEFORE it draws
    /// the backgrounds, so they must use the same view as the instances. The
    /// caller has already loaded the textures with `FrameRenderer::room`; this
    /// is the draw pass, not another texture load.
    fn background_layers(
        &mut self,
        _view: Option<&crate::view::View>,
        _colour: u32,
        _layers: &[gmdata::room::BackgroundLayer],
        _room: (u32, u32),
    ) {
    }
    /// Select the layer transform. The frame follows the camera after the Draw
    /// events (`FUN_004beca4`, called by `FUN_004bf830`), presents the world
    /// `ops` through it, then presents the screen overlay with `None` so it
    /// never moves. `FUN_004af130` afterwards is the animation advance.
    fn set_view(&mut self, _view: Option<&crate::view::View>) {}

    /// Fold this renderer's immutable-after-boot inputs (texture/font/
    /// background Arc identities, origins) into `h`; returns true only for
    /// a renderer that can reuse its canvas for the pending signature
    /// (FrameRenderer). Default false: Recording/wgpu never skip.
    fn signature_fold(
        &mut self,
        _h: &mut crate::draw::SignatureHasher,
        _layers: &[gmdata::room::BackgroundLayer],
    ) -> bool {
        false
    }

    /// Stash the pending frame signature (pass 23) so `background_layers`/
    /// `ops` can compare it against the last rasterised one. Default no-op
    /// for renderers that never skip.
    fn set_pending_signature(&mut self, _sig: Option<crate::draw::FrameSignature>) {}

    /// Advance the background scroll offsets without painting (pass 23):
    /// called by `present` only when the raster is about to be skipped, so
    /// parallax keeps moving on identical frames. Default no-op.
    fn advance_background_offsets(&mut self, _layers: &[gmdata::room::BackgroundLayer]) {}

    /// Whether the pending frame's raster was actually elided (pass 23).
    fn frame_was_skipped(&self) -> bool {
        false
    }
}

/// A renderer that records what it was asked, for headless tests.
#[derive(Default, Debug)]
pub struct Recording {
    pub begun: usize,
    pub instances: Vec<i32>,
    pub ops: usize,
    pub ended: usize,
    /// The last view handed to the renderer, so a test can tell which camera
    /// presented the draw list.
    pub view: Option<crate::view::View>,
    /// Every view handoff in order. The frame gives the world layer the
    /// followed camera, the overlay layer `None`, then restores the camera for
    /// foreground room layers.
    pub views: Vec<Option<crate::view::View>>,
    /// Alpha of every sprite op, in draw order. Lets a regression test catch a
    /// draw setting leaking from one frame into the next.
    pub alphas: Vec<f64>,
    /// The view the background pass used, so a test can assert it is the same
    /// followed camera the instances are presented through rather than the
    /// one-frame-old view the Draw events read.
    pub background_views: Vec<Option<crate::view::View>>,
}

impl Renderer for Recording {
    fn begin(&mut self, _w: u32, _h: u32) {
        self.begun += 1;
    }
    fn ops(&mut self, ops: &[crate::draw::Op]) {
        self.ops += ops.len();
        for op in ops {
            match op {
                crate::draw::Op::Sprite { sprite, alpha, .. } => {
                    self.instances.push(*sprite);
                    self.alphas.push(*alpha);
                }
                _ => {}
            }
        }
    }
    fn end(&mut self) {
        self.ended += 1;
    }
    fn background_layers(
        &mut self,
        view: Option<&crate::view::View>,
        _colour: u32,
        _layers: &[gmdata::room::BackgroundLayer],
        _room: (u32, u32),
    ) {
        self.background_views.push(view.copied());
    }
    fn set_view(&mut self, view: Option<&crate::view::View>) {
        self.view = view.copied();
        self.views.push(self.view);
    }
}
