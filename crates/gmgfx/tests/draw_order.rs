//! Contract test for the GM8 draw order (docs/parity-audit.md §2).
//!
//! The runner composites a frame in this fixed order:
//!
//!   room clear colour + tiles  →  behind background layers  →  instance draw ops  →  foreground background layers
//!
//! `FrameRenderer::room()` fills the canvas with the room's clear colour, so it
//! MUST run before the behind background layers — otherwise the fill erases
//! them (the title screen's background5 painted-then-wiped symptom). These
//! tests pin that order with pixel assertions on a synthetic canvas, so a
//! regression to `layers(true)` before `room()` is caught without the binary.

use gmdata::room::BackgroundLayer;
use gmgfx::canvas::Canvas;
use gmgfx::draw::blit;
use gmgfx::draw::Blend;
use gmgfx::renderer::FrameRenderer;
use gmgfx::texture::Texture;
use gmrt::draw::Op;
use gmrt::render::Renderer;
use std::collections::BTreeMap;

/// A uniform texture of the given size and raw BGRA pixel.
fn tex(w: u32, h: u32, px: [u8; 4]) -> Texture {
    Texture::raw(
        w,
        h,
        px.iter()
            .cycle()
            .take((w * h * 4) as usize)
            .copied()
            .collect::<Vec<u8>>()
            .into(),
    )
}

/// GM stores colours as 0x00BBGGRR: the low byte is red, the high byte is
/// blue. `c_red` is 0x0000FF → canvas BGRA [0, 0, 255, 255]. Getting this
/// backwards painted the HP bar blue and every primitive's red/blue swapped.
const ROOM_RED: u32 = 0x00_00FF;

/// A behind (non-foreground) background layer at (0,0) with no tiling.
fn behind_layer(bg: u32) -> BackgroundLayer {
    BackgroundLayer {
        enabled: true,
        foreground: false,
        background: bg,
        x: 0,
        y: 0,
        tile_h: false,
        tile_v: false,
        hspeed: 0,
        vspeed: 0,
        stretch: false,
    }
}

/// Textures for the tests: index 0 is green, index 1 is red (BGRA bytes).
fn textures() -> std::sync::Arc<gmgfx::texture::BackgroundTable> {
    std::sync::Arc::new(
        BTreeMap::from([
            (0, tex(8, 8, [0, 255, 0, 255])),
            (1, tex(8, 8, [0, 0, 255, 255])),
        ])
        .into(),
    )
}

#[test]
fn behind_layers_survive_room_fill() {
    // The GM8 order: room() first, then the behind layers. The layer pixels
    // must still be on the canvas afterwards — the fill must not come last.
    let mut r = FrameRenderer::new(32, 32);
    r.room(ROOM_RED, &textures());
    r.layers(true, &[behind_layer(0)], &textures(), (32, 32));
    assert_eq!(r.canvas.get(0, 0), [0, 255, 0, 255], "behind layer pixel");
    assert_eq!(
        r.canvas.get(31, 31),
        [0, 0, 255, 255],
        "fill shows past the layer's 8x8 extent"
    );
}

#[test]
fn room_fill_wipes_everything_before_it() {
    // The wrong order — layers first, room() second — is exactly the bug this
    // test exists to catch: the fill erases the layer. Pin the symptom so a
    // regression to that order fails here.
    let mut r = FrameRenderer::new(32, 32);
    r.layers(true, &[behind_layer(0)], &textures(), (32, 32));
    r.room(ROOM_RED, &textures());
    assert_eq!(
        r.canvas.get(0, 0),
        [0, 0, 255, 255],
        "fill erased the layer — the bug"
    );
}

#[test]
fn background_layer_speed_advances_its_scroll_each_frame() {
    // The city and Luon rooms use hspeed/vspeed layers for parallax. The
    // renderer used to ignore the fields and draw every layer at its fixed
    // x/y, so those layers never moved.
    let mut r = FrameRenderer::new(32, 32);
    let mut layer = behind_layer(0);
    layer.hspeed = 1;
    layer.vspeed = -2;
    r.room(ROOM_RED, &textures());
    r.layers(true, &[layer], &textures(), (32, 32));
    assert_eq!(
        r.background_offsets[0],
        (1.0, -2.0),
        "one frame of hspeed/vspeed"
    );
    r.layers(true, &[layer], &textures(), (32, 32));
    assert_eq!(
        r.background_offsets[0],
        (2.0, -4.0),
        "and again on the next frame"
    );
}

#[test]
fn sprite_draws_on_top_of_behind_layers() {
    // Instances draw after the behind layers: a sprite op must overwrite the
    // layer pixel beneath it.
    let mut r = FrameRenderer::new(32, 32);
    r.room(ROOM_RED, &textures());
    r.layers(true, &[behind_layer(0)], &textures(), (32, 32));
    r.textures =
        std::sync::Arc::new(BTreeMap::from([(7, vec![tex(4, 4, [0, 0, 255, 255])])]).into());
    r.origins = BTreeMap::from([(7, (0.0, 0.0))]);
    r.op(&Op::Sprite {
        sprite: 7,
        subimg: 0.0,
        x: 0.0,
        y: 0.0,
        xscale: 1.0,
        yscale: 1.0,
        rot: 0.0,
        colour: 0xFFFFFF,
        alpha: 1.0,
    });
    assert_eq!(r.canvas.get(0, 0), [0, 0, 255, 255], "sprite over layer");
    assert_eq!(
        r.canvas.get(5, 5),
        [0, 255, 0, 255],
        "layer still visible past the sprite's 4x4 extent"
    );
}

#[test]
fn foreground_layers_draw_after_sprites() {
    // A foreground layer at the sprite's pixel wins: the runner draws it in
    // the end-of-frame pass, after every instance.
    let mut r = FrameRenderer::new(32, 32);
    r.room(ROOM_RED, &textures());
    r.layers(true, &[behind_layer(0)], &textures(), (32, 32));
    r.textures =
        std::sync::Arc::new(BTreeMap::from([(7, vec![tex(4, 4, [0, 0, 255, 255])])]).into());
    r.origins = BTreeMap::from([(7, (0.0, 0.0))]);
    r.op(&Op::Sprite {
        sprite: 7,
        subimg: 0.0,
        x: 0.0,
        y: 0.0,
        xscale: 1.0,
        yscale: 1.0,
        rot: 0.0,
        colour: 0xFFFFFF,
        alpha: 1.0,
    });
    let mut front = behind_layer(0);
    front.foreground = true;
    r.layers(false, &[front], &textures(), (32, 32));
    assert_eq!(
        r.canvas.get(0, 0),
        [0, 255, 0, 255],
        "foreground layer over the sprite"
    );
}

/// The parallel (banded) replay added for the threading pass must be
/// byte-identical to the serial replay. Two 1024x1024 renderers (the
/// banded paths only engage at >= 1M pixels and >= 64 ops since the Mac
/// regression retune) draw the same op list (sprites, a stretched
/// sprite, a part, tiles) plus the same background layers; one goes
/// sequential, the other through the banded `Renderer::ops`/`layers`
/// paths. Any pixel difference fails here.
#[test]
fn banded_replay_matches_serial_replay() {
    fn scene() -> (FrameRenderer, BackgroundLayer, Vec<Op>) {
        let mut r = FrameRenderer::new(1024, 1024);
        r.room(ROOM_RED, &textures());
        let mut layer = behind_layer(0);
        layer.tile_h = true;
        layer.tile_v = true;
        layer.hspeed = 0;
        layer.vspeed = 0;
        let mut ops = vec![
            Op::Sprite {
                sprite: 7,
                subimg: 0.0,
                x: 3.0,
                y: 5.0,
                xscale: 1.0,
                yscale: 1.0,
                rot: 0.0,
                colour: 0x00FF_FFFF,
                alpha: 1.0,
            },
            Op::Sprite {
                sprite: 8,
                subimg: 0.0,
                x: 40.0,
                y: 20.0,
                xscale: 2.0,
                yscale: 1.0,
                rot: 0.0,
                colour: 0x00FF_FFFF,
                alpha: 1.0,
            },
            Op::SpriteStretched {
                sprite: 7,
                subimg: 0.0,
                x: 0.0,
                y: 30.0,
                w: 48.0,
                h: 9.0,
                colour: 0x00FF_FFFF,
                alpha: 1.0,
            },
            Op::SpritePart {
                sprite: 7,
                subimg: 0.0,
                left: 1.0,
                top: 1.0,
                w: 3.0,
                h: 2.0,
                x: 10.0,
                y: 44.0,
                xscale: 1.0,
                yscale: 1.0,
                colour: 0x00FF_FFFF,
                alpha: 1.0,
            },
            Op::Tile {
                bg: 0,
                sx: 0,
                sy: 0,
                w: 8,
                h: 8,
                x: 16.0,
                y: 52.0,
            },
            Op::Rectangle {
                x1: 2.0,
                y1: 58.0,
                x2: 20.0,
                y2: 62.0,
                filled: true,
                colour: 0x00FF_FFFF,
                alpha: 1.0,
            },
            Op::Sprite {
                sprite: 7,
                subimg: 0.0,
                x: 50.0,
                y: 55.0,
                xscale: 1.0,
                yscale: 1.0,
                rot: 0.0,
                colour: 0x00FF_FFFF,
                alpha: 1.0,
            },
            Op::Sprite {
                sprite: 7,
                subimg: 0.0,
                x: 10.0,
                y: 8.0,
                xscale: 1.0,
                yscale: 1.0,
                rot: 0.0,
                colour: 0x00FF_FFFF,
                alpha: 1.0,
            },
        ];
        // Pad past the 64-op banding gate with sprites scattered over the
        // whole surface, so several bands have work at differing rows.
        for i in 0..72i32 {
            ops.push(Op::Sprite {
                sprite: 7,
                subimg: 0.0,
                x: ((i * 137) % 1000) as f64,
                y: ((i * 291) % 1000) as f64,
                xscale: 1.0,
                yscale: 1.0,
                rot: 0.0,
                colour: 0x00FF_FFFF,
                alpha: 1.0,
            });
        }
        (r, layer, ops)
    }
    let (mut serial, layer_s, ops) = scene();
    let (mut banded, layer_b, _ops2) = scene();
    for r in [&mut serial, &mut banded] {
        r.textures = std::sync::Arc::new(
            BTreeMap::from([
                (7, vec![tex(4, 4, [0, 0, 255, 255])]),
                (8, vec![tex(4, 4, [255, 0, 0, 255])]),
            ])
            .into(),
        );
        r.origins = BTreeMap::from([(7, (0.0, 0.0)), (8, (0.0, 0.0))]);
    }
    // Serial: layers then ops, in order.
    serial.layers(true, &[layer_s], &textures(), (1024, 1024));
    for op in &ops {
        serial.op(op);
    }
    // Banded: the trait-level paths the frame loop calls.
    banded.layers(true, &[layer_b], &textures(), (1024, 1024));
    Renderer::ops(&mut banded, &ops);
    assert_eq!(
        banded.canvas.pixels, serial.canvas.pixels,
        "banded replay must be byte-identical to the serial replay"
    );
}

#[test]
fn canvas_pixel_is_bgra_and_gm_colours_are_bgr() {
    // The pixel layout everything above relies on: GM packs red in the low
    // byte (0x00BBGGRR), and the canvas stores BGRA.
    let mut c = Canvas::new(2, 2);
    c.fill_gm_colour(ROOM_RED);
    assert_eq!(
        c.get(0, 0),
        [0, 0, 255, 255],
        "c_red fills the red BGRA slot"
    );
    c.fill_gm_colour(0xFF_0000);
    assert_eq!(
        c.get(0, 0),
        [255, 0, 0, 255],
        "c_blue fills the blue BGRA slot"
    );
    let t = tex(1, 1, [10, 20, 30, 255]);
    blit(&mut c, &t, 0.0, 0.0, 1.0, 1.0, Blend::Normal);
    assert_eq!(c.get(0, 0), [10, 20, 30, 255]);
}

/// Pass 23 pre-raster skip: presenting the identical frame twice (same
/// signature) must elide the second raster — the canvas is untouched, the
/// skip is reported — while a changed op repaints. Driven through the
/// `Renderer` trait exactly as `present()` does: `set_pending_signature`,
/// `background_layers`, `set_view`, `ops`.
#[test]
fn identical_frame_signature_skips_the_second_raster() {
    use gmrt::draw::{hash_backgrounds, hash_state, hash_view, SignatureHasher};
    let layers = [behind_layer(0)];
    let ops = [Op::Rectangle {
        x1: 2.0,
        y1: 2.0,
        x2: 5.0,
        y2: 5.0,
        filled: true,
        colour: 0x0000FF,
        alpha: 1.0,
    }];
    let present_sig = |r: &mut FrameRenderer, ops: &[Op], layers: &[BackgroundLayer]| {
        let mut h = SignatureHasher::default();
        hash_state(&mut h, &gmrt::draw::State::default());
        h.word(ops.len() as u64);
        for op in ops {
            op.hash_into(&mut h);
        }
        hash_view(&mut h, None);
        hash_backgrounds(&mut h, ROOM_RED, layers, (32, 32));
        r.signature_inputs_fold(&mut h, layers);
        h.finish()
    };

    let mut r = FrameRenderer::new(32, 32);
    r.room(ROOM_RED, &textures());

    let sig = present_sig(&mut r, &ops, &layers);
    r.set_pending_signature(Some(sig));
    r.background_layers(None, ROOM_RED, &layers, (32, 32));
    r.set_view(None);
    r.ops(&ops);
    assert!(!r.frame_was_skipped(), "first present must rasterise");
    r.end();
    let first = r.canvas.clone();

    // Identical second frame: elided, canvas byte-identical, offsets advanced.
    let sig2 = present_sig(&mut r, &ops, &layers);
    assert_eq!(sig, sig2, "identical inputs must hash identically");
    r.set_pending_signature(Some(sig2));
    r.background_layers(None, ROOM_RED, &layers, (32, 32));
    r.ops(&ops);
    assert!(
        r.frame_was_skipped(),
        "identical frame must skip the raster"
    );
    r.end();
    assert_eq!(
        r.canvas.pixels, first.pixels,
        "skipped frame must not repaint"
    );
    assert_eq!(r.background_offsets[0], (0.0, 0.0));

    // A changed op changes the signature and repaints.
    let ops2 = [Op::Rectangle {
        x1: 10.0,
        y1: 10.0,
        x2: 15.0,
        y2: 15.0,
        filled: true,
        colour: 0x0000FF,
        alpha: 1.0,
    }];
    let sig3 = present_sig(&mut r, &ops2, &layers);
    assert_ne!(sig, sig3, "changed op must change the signature");
    r.set_pending_signature(Some(sig3));
    r.background_layers(None, ROOM_RED, &layers, (32, 32));
    r.ops(&ops2);
    assert!(!r.frame_was_skipped(), "changed frame must rasterise");
    r.end();
    assert_eq!(
        r.canvas.get(12, 12),
        [0, 0, 255, 255],
        "new rect painted (GM red 0x0000FF is canvas BGRA blue-channel 255)"
    );
    assert_eq!(
        r.canvas.get(3, 3),
        [0, 255, 0, 255],
        "old rect gone (behind layer re-painted)"
    );

    // A moving parallax layer changes the after-advance offsets every
    // frame, so its signature never repeats and it never skips.
    let mut moving = behind_layer(0);
    moving.hspeed = 1;
    let sig_a = present_sig(&mut r, &ops2, &[moving]);
    r.set_pending_signature(Some(sig_a));
    r.background_layers(None, ROOM_RED, &[moving], (32, 32));
    r.ops(&ops2);
    assert!(!r.frame_was_skipped());
    r.end();
    assert!(!r.frame_was_skipped());
    let sig_b = present_sig(&mut r, &ops2, &[moving]);
    assert_ne!(sig_a, sig_b, "parallax advance must change the signature");
    r.set_pending_signature(Some(sig_b));
    r.background_layers(None, ROOM_RED, &[moving], (32, 32));
    r.ops(&ops2);
    r.end();
    assert!(!r.frame_was_skipped(), "moving parallax must never skip");
}
