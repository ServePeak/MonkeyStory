//! The seam to the drawing layer. `gmrt` never draws; it tells a renderer what
//! the frame needs, in the runner's order.

/// What the frame loop asks of the drawing layer.
pub trait Renderer {
    /// Begin the draw phase for a room (`FUN_0053ab34`'s begin).
    fn begin(&mut self, room_width: u32, room_height: u32);
    /// Draw one instance; the renderer decides what its sprite looks like.
    fn instance(&mut self, id: i32);
    /// End the draw phase and present.
    fn end(&mut self);
}

/// A renderer that records what it was asked, for headless tests.
#[derive(Default, Debug)]
pub struct Recording {
    pub begun: usize,
    pub instances: Vec<i32>,
    pub ended: usize,
}

impl Renderer for Recording {
    fn begin(&mut self, _w: u32, _h: u32) {
        self.begun += 1;
    }
    fn instance(&mut self, id: i32) {
        self.instances.push(id);
    }
    fn end(&mut self) {
        self.ended += 1;
    }
}
