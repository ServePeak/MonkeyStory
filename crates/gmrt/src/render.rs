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
    /// Select the layer transform. The frame follows the camera after the Draw
    /// events (`FUN_004beca4`, called by `FUN_004bf830`), presents the world
    /// `ops` through it, then presents the screen overlay with `None` so it
    /// never moves. `FUN_004af130` afterwards is the animation advance.
    fn set_view(&mut self, _view: Option<&crate::view::View>) {}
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
    fn set_view(&mut self, view: Option<&crate::view::View>) {
        self.view = view.copied();
        self.views.push(self.view);
    }
}
