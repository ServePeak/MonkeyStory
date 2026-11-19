//! The draw list: what the Draw events asked to be drawn, in order.
//!
//! The runner draws immediately, into the Direct3D surface, from inside the
//! Draw event's actions: `draw_sprite` is an action like any other. The port
//! keeps the same order by recording the calls and replaying them after the
//! events, which makes the sequence testable without a device.

/// One drawing call. Colours are GM's BGR integers.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    Sprite {
        sprite: i32,
        subimg: f64,
        x: f64,
        y: f64,
        xscale: f64,
        yscale: f64,
        /// Rotation in degrees counter-clockwise (draw_sprite_ext's rot /
        /// image_angle). 0 for every draw this game makes today.
        rot: f64,
        colour: u32,
        alpha: f64,
    },
    SpriteStretched {
        sprite: i32,
        subimg: f64,
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        colour: u32,
        alpha: f64,
    },
    SpritePart {
        sprite: i32,
        subimg: f64,
        left: f64,
        top: f64,
        w: f64,
        h: f64,
        x: f64,
        y: f64,
        xscale: f64,
        yscale: f64,
        colour: u32,
        alpha: f64,
    },
    Rectangle {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        filled: bool,
        colour: u32,
        alpha: f64,
    },
    Ellipse {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        filled: bool,
        colour: u32,
        alpha: f64,
    },
    Line {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        colour: u32,
        alpha: f64,
    },
    /// One room tile: a source rectangle of a background texture blitted at
    /// the tile's position. Emitted by the draw pass, depth-sorted with the
    /// instances the way the runner's own draw list is.
    Tile {
        bg: u32,
        sx: u32,
        sy: u32,
        w: u32,
        h: u32,
        x: f64,
        y: f64,
    },
    Text {
        font: i32,
        text: String,
        x: f64,
        y: f64,
        colour: u32,
        alpha: f64,
        halign: i32,
        valign: i32,
    },
}

/// The drawing state the Draw events set and every call reads.
#[derive(Debug, Clone)]
pub struct State {
    pub colour: u32,
    pub alpha: f64,
    pub font: i32,
    pub halign: i32,
    pub valign: i32,
}

impl Default for State {
    fn default() -> Self {
        // GM's defaults: white, opaque, the first font, left/top alignment.
        State { colour: 0x00FF_FFFF, alpha: 1.0, font: 0, halign: 0, valign: 0 }
    }
}

impl Op {
    /// Move every coordinate in the op. Used to convert the overlay's old-view
    /// room coordinates into physical screen coordinates once per frame.
    pub fn shift(&mut self, dx: f64, dy: f64) {
        match self {
            Op::Sprite { x, y, .. }
            | Op::SpriteStretched { x, y, .. }
            | Op::SpritePart { x, y, .. }
            | Op::Text { x, y, .. }
            | Op::Tile { x, y, .. } => {
                *x += dx;
                *y += dy;
            }
            Op::Rectangle { x1, y1, x2, y2, .. }
            | Op::Ellipse { x1, y1, x2, y2, .. }
            | Op::Line { x1, y1, x2, y2, .. } => {
                *x1 += dx;
                *y1 += dy;
                *x2 += dx;
                *y2 += dy;
            }
        }
    }

    /// The op's top edge in world coordinates. The status bar is recognised by
    /// its bottom-of-view band; this is what puts an op in that band.
    pub fn top(&self) -> f64 {
        match self {
            Op::Sprite { y, .. }
            | Op::SpriteStretched { y, .. }
            | Op::SpritePart { y, .. }
            | Op::Text { y, .. }
            | Op::Tile { y, .. } => *y,
            Op::Rectangle { y1, y2, .. } | Op::Ellipse { y1, y2, .. } | Op::Line { y1, y2, .. } => y1.min(*y2),
        }
    }
}

/// The frame's drawing: state plus the ordered calls.
#[derive(Debug, Default, Clone)]
pub struct DrawList {
    pub state: State,
    /// World-space draw calls: player, monsters, tiles, overhead name and any
    /// other object that lives in the room. The renderer applies the camera to
    /// this layer.
    pub ops: Vec<Op>,
    /// Screen-space draw calls: windows, menus, HUD, shop and the game cursor.
    /// These coordinates already include `view_xview`/`view_yview`; the
    /// renderer draws this layer without the camera, so it never moves.
    pub overlay: Vec<Op>,
}

impl DrawList {
    pub fn begin(&mut self) {
        self.ops.clear();
        self.overlay.clear();
        // A frame starts opaque. `draw_set_alpha` is a global in the runner,
        // and the game leaves SCOREKEEP's final `draw_set_alpha(0.75)` set; if
        // that value survived into the next frame, every enemy, the Monkey and
        // every sprite drawn before SCOREKEEP (depth > -10) came out at 75%
        // alpha. The author's own scripts set alpha before any translucent
        // draw, so alpha is the one draw setting that must not leak between
        // frames. Colour/font/alignment still persist the way the runner's
        // globals do.
        self.state.alpha = 1.0;
    }

    pub fn push(&mut self, op: Op) {
        self.ops.push(op);
    }

    /// One room tile: a source rectangle of a background blitted at its place.
    pub fn tile(&mut self, x: f64, y: f64, bg: u32, sx: u32, sy: u32, w: u32, h: u32) {
        self.push(Op::Tile { bg, sx, sy, w, h, x, y });
    }

    /// The instance's implicit draw: an object with a sprite and no Draw event
    /// has its sprite drawn at its position, scaled and rotated as it stands.
    pub fn implicit_sprite(&mut self, sprite: i32, subimg: f64, x: f64, y: f64, xscale: f64, yscale: f64, rot: f64) {
        if sprite < 0 {
            return;
        }
        // GM8's implicit instance draw blends with `image_blend`, which
        // defaults to white and which this game never writes — NOT with the
        // draw-colour state (`draw_set_colour`), which the game leaves black
        // around text draws. Multiplying by that state blackened every
        // implicitly drawn sprite (the walking monkey, the save splash).
        self.push(Op::Sprite {
            sprite,
            subimg,
            x,
            y,
            xscale,
            yscale,
            rot,
            colour: 0x00FF_FFFF,
            alpha: 1.0,
        });
    }
}
