//! The draw list: what the Draw events asked to be drawn, in order.
//!
//! The runner draws immediately, into the Direct3D surface, from inside the
//! Draw event's actions: `draw_sprite` is an action like any other. The port
//! keeps the same order by recording the calls and replaying them after the
//! events, which makes the sequence testable without a device.

/// One drawing call. Colours are GM's BGR integers.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// A whole sprite frame at a position, optionally scaled.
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
    /// A whole sprite stretched into a rectangle.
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
    /// A sub-rectangle of a sprite frame.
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
    /// A rectangle outline, or filled when `filled`.
    Rectangle {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        filled: bool,
        colour: u32,
        alpha: f64,
    },
    /// An ellipse outline, or filled when `filled`.
    Ellipse {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        filled: bool,
        colour: u32,
        alpha: f64,
    },
    /// A straight line between two points.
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
    /// A background tile placed in the room.
    Tile {
        bg: u32,
        sx: u32,
        sy: u32,
        w: u32,
        h: u32,
        x: f64,
        y: f64,
    },
    /// A string drawn with the current font and alignment state.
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

/// The frame signature the pre-raster skip compares (pass 23). A cheap
/// FNV-1a-style word hash — only ever compared with another signature from
/// this same code, never a recorded value (the same discipline as
/// `Canvas::fingerprint`). Completeness over cleverness: every field that
/// can change a rasterised pixel is folded in, including the draw `State`
/// (which records themselves snapshot per op, but the state is part of the
/// frame's identity and the next frame's draws inherit it), the room
/// background inputs, and — folded by the renderer side — texture/font/
/// origin identities. A signature collision needs both a hash collision
/// AND equal op streams; the consequence of a freak collision is one
/// stale frame, and the desktop A3 fingerprint still gates the upload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FrameSignature(pub u64);

#[derive(Debug, Clone, Copy)]
pub struct SignatureHasher(u64);

impl Default for SignatureHasher {
    fn default() -> Self {
        SignatureHasher(0xcbf2_9ce4_8422_2325)
    }
}

impl SignatureHasher {
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    #[inline]
    pub fn word(&mut self, w: u64) {
        self.0 ^= w;
        self.0 = self.0.wrapping_mul(Self::PRIME);
    }
    #[inline]
    pub fn u32(&mut self, v: u32) {
        self.word(v as u64);
    }
    #[inline]
    pub fn i32(&mut self, v: i32) {
        self.word(v as u32 as u64);
    }
    #[inline]
    pub fn f64(&mut self, v: f64) {
        self.word(v.to_bits());
    }
    #[inline]
    pub fn bytes(&mut self, b: &[u8]) {
        self.word(b.len() as u64);
        let mut chunks = b.chunks_exact(8);
        for c in &mut chunks {
            self.word(u64::from_le_bytes([
                c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7],
            ]));
        }
        for &x in chunks.remainder() {
            self.word(x as u64);
        }
    }
    #[inline]
    pub fn finish(self) -> FrameSignature {
        FrameSignature(self.0)
    }
}

/// Fold the draw `State` into a signature: colour, alpha bits, font,
/// alignment. Ops already snapshot colour/alpha per call; the state is
/// folded anyway because it is the frame's drawing identity and the
/// first op of the next frame inherits it.
pub fn hash_state(h: &mut SignatureHasher, s: &State) {
    h.word(0x53_54_41_54_45); // "STATE"
    h.u32(s.colour);
    h.f64(s.alpha);
    h.i32(s.font);
    h.i32(s.halign);
    h.i32(s.valign);
}

/// Fold the room background inputs (everything `background_layers` reads
/// besides the textures themselves) into a signature. Texture contents
/// are immutable after boot and identified renderer-side by Arc pointer;
/// layer fields are data and are hashed here in full.
pub fn hash_backgrounds(
    h: &mut SignatureHasher,
    colour: u32,
    layers: &[gmdata::room::BackgroundLayer],
    room: (u32, u32),
) {
    h.word(0x424b_4752); // "BKGR"
    h.u32(colour);
    h.u32(room.0);
    h.u32(room.1);
    h.word(layers.len() as u64);
    for l in layers {
        h.word(l.enabled as u64);
        h.word(l.foreground as u64);
        h.u32(l.background);
        h.i32(l.x);
        h.i32(l.y);
        h.word(l.tile_h as u64);
        h.word(l.tile_v as u64);
        h.i32(l.hspeed);
        h.i32(l.vspeed);
        h.word(l.stretch as u64);
    }
}

/// Fold the followed camera view (the `ViewRect` source fields) into a
/// signature. Only the fields the rasteriser reads: the rect, its port,
/// and the derived scales are functions of those, so wview/hview/wport/
/// hport + xview/yview/xport/yport suffice (+visible via Option).
pub fn hash_view(h: &mut SignatureHasher, v: Option<&crate::view::View>) {
    h.word(0x5649_4557); // "VIEW"
    match v {
        None => h.word(0),
        Some(v) => {
            h.word(1);
            h.i32(v.xview);
            h.i32(v.yview);
            h.i32(v.wview);
            h.i32(v.hview);
            h.i32(v.xport);
            h.i32(v.yport);
            h.i32(v.wport);
            h.i32(v.hport);
        }
    }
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
        State {
            colour: 0x00FF_FFFF,
            alpha: 1.0,
            font: 0,
            halign: 0,
            valign: 0,
        }
    }
}

impl Op {
    /// Fold this op's every raster-relevant field into a frame signature
    /// (pass 23 pre-raster skip): two frames with equal signatures rasterise
    /// identically, so the second can reuse the composed canvas. f64 fields
    /// are hashed by bit pattern — a changed bit pattern may rasterise the
    /// same (e.g. -0.0 vs 0.0) but never the reverse, so this is sound,
    /// only occasionally conservative. `Text` hashes its bytes + length.
    pub fn hash_into(&self, h: &mut SignatureHasher) {
        use Op::*;
        match self {
            Sprite {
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
                h.word(1);
                h.i32(*sprite);
                h.f64(*subimg);
                h.f64(*x);
                h.f64(*y);
                h.f64(*xscale);
                h.f64(*yscale);
                h.f64(*rot);
                h.u32(*colour);
                h.f64(*alpha);
            }
            SpriteStretched {
                sprite,
                subimg,
                x,
                y,
                w,
                h: hh,
                colour,
                alpha,
            } => {
                h.word(2);
                h.i32(*sprite);
                h.f64(*subimg);
                h.f64(*x);
                h.f64(*y);
                h.f64(*w);
                h.f64(*hh);
                h.u32(*colour);
                h.f64(*alpha);
            }
            SpritePart {
                sprite,
                subimg,
                left,
                top,
                w,
                h: hh,
                x,
                y,
                xscale,
                yscale,
                colour,
                alpha,
            } => {
                h.word(3);
                h.i32(*sprite);
                h.f64(*subimg);
                h.f64(*left);
                h.f64(*top);
                h.f64(*w);
                h.f64(*hh);
                h.f64(*x);
                h.f64(*y);
                h.f64(*xscale);
                h.f64(*yscale);
                h.u32(*colour);
                h.f64(*alpha);
            }
            Rectangle {
                x1,
                y1,
                x2,
                y2,
                filled,
                colour,
                alpha,
            } => {
                h.word(4);
                h.f64(*x1);
                h.f64(*y1);
                h.f64(*x2);
                h.f64(*y2);
                h.word(if *filled { 1 } else { 0 });
                h.u32(*colour);
                h.f64(*alpha);
            }
            Ellipse {
                x1,
                y1,
                x2,
                y2,
                filled,
                colour,
                alpha,
            } => {
                h.word(5);
                h.f64(*x1);
                h.f64(*y1);
                h.f64(*x2);
                h.f64(*y2);
                h.word(if *filled { 1 } else { 0 });
                h.u32(*colour);
                h.f64(*alpha);
            }
            Line {
                x1,
                y1,
                x2,
                y2,
                colour,
                alpha,
            } => {
                h.word(6);
                h.f64(*x1);
                h.f64(*y1);
                h.f64(*x2);
                h.f64(*y2);
                h.u32(*colour);
                h.f64(*alpha);
            }
            Tile {
                bg,
                sx,
                sy,
                w,
                h: hh,
                x,
                y,
            } => {
                h.word(7);
                h.u32(*bg);
                h.u32(*sx);
                h.u32(*sy);
                h.u32(*w);
                h.u32(*hh);
                h.f64(*x);
                h.f64(*y);
            }
            Text {
                font,
                text,
                x,
                y,
                colour,
                alpha,
                halign,
                valign,
            } => {
                h.word(8);
                h.i32(*font);
                h.bytes(text.as_bytes());
                h.f64(*x);
                h.f64(*y);
                h.u32(*colour);
                h.f64(*alpha);
                h.i32(*halign);
                h.i32(*valign);
            }
        }
    }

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
            Op::Rectangle { y1, y2, .. } | Op::Ellipse { y1, y2, .. } | Op::Line { y1, y2, .. } => {
                y1.min(*y2)
            }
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
    /// Start a new frame's op list, discarding the previous frame's.
    pub fn begin(&mut self) {
        self.ops.clear();
        self.overlay.clear();
        // The draw state is NOT reset at a frame boundary. `draw_set_alpha`
        // writes the runner's global double (`DAT_0058d348`/`DAT_0058d34c`,
        // image value 1.0) and its only writer is the setter; colour, font
        // and alignment are the same kind of global and already persist here.
        // Forcing alpha to 1.0 made explicit draws opaque where the runner
        // inherits the previous event's value (SCOREKEEP leaves 0.7 for the
        // NPC shop drawn after it at depth -11).
    }

    /// Append one recorded draw call, in dispatch order.
    pub fn push(&mut self, op: Op) {
        self.ops.push(op);
    }

    /// One room tile: a source rectangle of a background blitted at its place.
    pub fn tile(&mut self, x: f64, y: f64, bg: u32, sx: u32, sy: u32, w: u32, h: u32) {
        self.push(Op::Tile {
            bg,
            sx,
            sy,
            w,
            h,
            x,
            y,
        });
    }

    /// The instance's implicit draw: an object with a sprite and no Draw event
    /// has its sprite drawn at its position, scaled and rotated as it stands.
    pub fn implicit_sprite(
        &mut self,
        sprite: i32,
        subimg: f64,
        x: f64,
        y: f64,
        xscale: f64,
        yscale: f64,
        rot: f64,
    ) {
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
