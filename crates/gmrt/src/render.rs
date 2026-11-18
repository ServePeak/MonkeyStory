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
    /// The view the current draw pass uses. The frame loop calls this before
    /// the Draw events; `view_xview`/`view_yview` have not been advanced for
    /// this pass yet, because FUN_004af130 advances them afterwards.
    fn set_view(&mut self, _view: Option<&crate::view::View>) {}
}

/// A renderer that records what it was asked, for headless tests.
#[derive(Default, Debug)]
pub struct Recording {
    pub begun: usize,
    pub instances: Vec<i32>,
    pub ops: usize,
    pub ended: usize,
    /// The last view handed to the draw pass, so a test can tell which camera
    /// the pass used.
    pub view: Option<crate::view::View>,
}

impl Renderer for Recording {
    fn begin(&mut self, _w: u32, _h: u32) {
        self.begun += 1;
    }
    fn ops(&mut self, ops: &[crate::draw::Op]) {
        self.ops += ops.len();
        for op in ops {
            if let crate::draw::Op::Sprite { sprite, .. } = op {
                self.instances.push(*sprite);
            }
        }
    }
    fn end(&mut self) {
        self.ended += 1;
    }
    fn set_view(&mut self, view: Option<&crate::view::View>) {
        self.view = view.copied();
    }
}
