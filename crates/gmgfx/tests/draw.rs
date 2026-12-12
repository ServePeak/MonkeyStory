//! Tasks 2 to 4: textures, blitting and the instance renderer.

use gmgfx::canvas::Canvas;
use gmgfx::draw::{blit, Blend};
use gmgfx::renderer::FrameRenderer;
use gmgfx::texture::{texture_from_sprite, Texture};
use gmrt::render::Renderer;
use gmrt::world::{ObjectDef, SpriteInfo, World};
use std::collections::BTreeMap;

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

#[test]
fn a_texture_draws_at_the_destination() {
    let mut c = Canvas::new(16, 16);
    let t = tex(2, 2, [10, 20, 30, 255]);
    blit(&mut c, &t, 5.0, 5.0, 1.0, 1.0, Blend::Normal);
    assert_eq!(c.get(5, 5), [10, 20, 30, 255]);
    assert_eq!(c.get(6, 6), [10, 20, 30, 255]);
    assert_eq!(c.get(7, 7), [0, 0, 0, 0]);
}

#[test]
fn scaling_clips_at_the_edge_without_panic() {
    let mut c = Canvas::new(4, 4);
    let t = tex(2, 2, [1, 2, 3, 255]);
    blit(&mut c, &t, 3.0, 3.0, 2.0, 2.0, Blend::Normal);
    assert_eq!(c.get(3, 3), [1, 2, 3, 255]);
    assert_eq!(c.get(0, 0), [0, 0, 0, 0]);
}

#[test]
fn a_transparent_pixel_leaves_the_destination_alone() {
    let mut c = Canvas::new(2, 2);
    c.fill_gm_colour(0x00_FF00);
    let t = Texture::raw(1, 1, vec![9, 9, 9, 0].into());
    blit(&mut c, &t, 0.0, 0.0, 1.0, 1.0, Blend::Normal);
    assert_eq!(c.get(0, 0), [0, 255, 0, 255], "still the fill colour");
}

#[test]
fn add_blending_saturates() {
    let mut c = Canvas::new(1, 1);
    c.set(0, 0, [200, 10, 0, 255]);
    let t = tex(1, 1, [100, 30, 5, 255]);
    blit(&mut c, &t, 0.0, 0.0, 1.0, 1.0, Blend::Add);
    assert_eq!(c.get(0, 0), [255, 40, 5, 255]);
}

#[test]
fn zero_area_textures_draw_nothing() {
    let mut c = Canvas::new(4, 4);
    let t = Texture::raw(0, 0, Vec::<u8>::new().into());
    blit(&mut c, &t, 0.0, 0.0, 1.0, 1.0, Blend::Normal);
    assert_eq!(c.fingerprint(), Canvas::new(4, 4).fingerprint());
}

#[test]
fn a_filled_ellipse_paints_its_interior_and_an_outline_does_not() {
    let mut r = FrameRenderer::capture(&World::default(), 32, 32);
    r.begin(32, 32);
    r.ops(&[gmrt::draw::Op::Ellipse {
        x1: 4.0,
        y1: 4.0,
        x2: 28.0,
        y2: 28.0,
        filled: true,
        colour: 0x0000_00FF,
        alpha: 1.0,
    }]);
    r.end();
    assert_eq!(
        r.canvas.get(16, 16),
        [0, 0, 255, 255],
        "the interior is filled red"
    );

    let mut outline = FrameRenderer::capture(&World::default(), 32, 32);
    outline.begin(32, 32);
    outline.ops(&[gmrt::draw::Op::Ellipse {
        x1: 4.0,
        y1: 4.0,
        x2: 28.0,
        y2: 28.0,
        filled: false,
        colour: 0x0000_00FF,
        alpha: 1.0,
    }]);
    outline.end();
    assert_eq!(
        outline.canvas.get(16, 16),
        [0, 0, 0, 0],
        "outline leaves the interior empty"
    );
}

#[test]
fn an_instance_draws_its_sub_image_at_its_position() {
    let mut w = World::default();
    w.objects.push(ObjectDef {
        name: "a".into(),
        parent: -1,
        sprite: 0,
        mask: -1,
        depth: 0.0,
        solid: false,
        visible: true,
        persistent: false,
        events: vec![].into(),
    });
    w.sprites.insert(
        0,
        SpriteInfo {
            width: 2.0,
            height: 2.0,
            xorigin: 1.0,
            yorigin: 1.0,
            masks: vec![],
            frames: 1,
        },
    );
    let id = w.create(0);
    w.get(id).unwrap().x = 8.0;
    w.get(id).unwrap().y = 8.0;

    let mut r = FrameRenderer::capture(&w, 16, 16);
    std::sync::Arc::make_mut(&mut r.textures).insert(0, vec![tex(2, 2, [7, 8, 9, 255])]);
    r.begin(16, 16);
    r.ops(&[gmrt::draw::Op::Sprite {
        sprite: 0,
        subimg: 0.0,
        x: 8.0,
        y: 8.0,
        xscale: 1.0,
        yscale: 1.0,
        rot: 0.0,
        colour: 0xFFFFFF,
        alpha: 1.0,
    }]);
    r.end();
    assert_eq!(
        r.canvas.get(7, 7),
        [7, 8, 9, 255],
        "origin 1,1 puts the top-left at 7,7"
    );
    assert_eq!(r.canvas.get(8, 8), [7, 8, 9, 255]);
    assert_eq!(r.canvas.get(9, 9), [0, 0, 0, 0]);
}

#[test]
fn an_instance_without_a_sprite_draws_nothing() {
    let mut w = World::default();
    w.objects.push(ObjectDef {
        name: "a".into(),
        parent: -1,
        sprite: -1,
        mask: -1,
        depth: 0.0,
        solid: false,
        visible: true,
        persistent: false,
        events: vec![].into(),
    });
    let _id = w.create(0);
    let mut r = FrameRenderer::capture(&w, 8, 8);
    r.ops(&[gmrt::draw::Op::Sprite {
        sprite: 0,
        subimg: 0.0,
        x: 4.0,
        y: 4.0,
        xscale: 1.0,
        yscale: 1.0,
        rot: 0.0,
        colour: 0xFFFFFF,
        alpha: 1.0,
    }]);
    assert_eq!(r.canvas.fingerprint(), Canvas::new(8, 8).fingerprint());
    let empty = gmdata::sprite::Sprite {
        name: "s".into(),
        origin: (0, 0),
        frames: vec![],
        transparent: false,
        masks: vec![],
    };
    assert!(texture_from_sprite(&empty, 0).is_none());
}

/// GM colours are BGR integers; the canvas is BGRA. A red `c_red` (255) must
/// paint the red channel and a blue `c_blue` (0xFF0000) the blue channel.
///
/// Kills: `bgr_to_rgba` returning RGB bytes into a BGRA canvas. That swapped
/// red and blue for every rectangle, ellipse, line, text and coloured sprite
/// The unrotated tint path composites alpha with integer arithmetic, as the
/// twin's render core does. A floating-point product lost one LSB for many
/// byte pairs (85 * 153 / 255 = 51, the old f64 path produced 50).
#[test]
fn tinted_sprite_composites_alpha_like_the_twin() {
    let mut r = FrameRenderer::new(2, 2);
    r.textures =
        std::sync::Arc::new(BTreeMap::from([(1, vec![tex(2, 2, [255, 255, 255, 85])])]).into());
    r.origins = BTreeMap::from([(1, (0.0, 0.0))]);
    r.ops(&[gmrt::draw::Op::Sprite {
        sprite: 1,
        subimg: 0.0,
        x: 0.0,
        y: 0.0,
        xscale: 1.0,
        yscale: 1.0,
        rot: 0.0,
        colour: 0xFFFFFF,
        alpha: 0.6,
    }]);
    let got = r.canvas.get(0, 0);
    assert_eq!(got[3], 51, "85 * (0.6 * 255) / 255, integer: {got:?}");
}

/// tint — the HP bar (draw_rectangle with c_red) rendered blue.
#[test]
fn gm_red_and_blue_reach_the_channels_they_name() {
    let mut red = FrameRenderer::new(4, 4);
    red.ops(&[gmrt::draw::Op::Rectangle {
        x1: 0.0,
        y1: 0.0,
        x2: 3.0,
        y2: 3.0,
        filled: true,
        colour: 0x0000_00FF,
        alpha: 1.0,
    }]);
    assert_eq!(red.canvas.get(1, 1), [0, 0, 255, 255], "c_red paints red");

    let mut blue = FrameRenderer::new(4, 4);
    blue.ops(&[gmrt::draw::Op::Ellipse {
        x1: 0.0,
        y1: 0.0,
        x2: 3.0,
        y2: 3.0,
        filled: true,
        colour: 0x00_FF0000,
        alpha: 1.0,
    }]);
    assert_eq!(
        blue.canvas.get(1, 1),
        [255, 0, 0, 255],
        "c_blue paints blue"
    );

    // The sprite tint path uses the same conversion: a white texture tinted red
    // must be red, not blue.
    let mut tinted = FrameRenderer::new(2, 2);
    tinted.textures =
        std::sync::Arc::new(BTreeMap::from([(1, vec![tex(2, 2, [255, 255, 255, 255])])]).into());
    tinted.origins = BTreeMap::from([(1, (0.0, 0.0))]);
    tinted.ops(&[gmrt::draw::Op::Sprite {
        sprite: 1,
        subimg: 0.0,
        x: 0.0,
        y: 0.0,
        xscale: 1.0,
        yscale: 1.0,
        rot: 0.0,
        colour: 0x0000_00FF,
        alpha: 1.0,
    }]);
    assert_eq!(
        tinted.canvas.get(0, 0),
        [0, 0, 255, 255],
        "red tint stays red"
    );
}
