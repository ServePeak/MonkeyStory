//! Tasks 2 to 4: textures, blitting and the instance renderer.

use gmgfx::canvas::Canvas;
use gmgfx::draw::{blit, Blend};
use gmgfx::renderer::FrameRenderer;
use gmgfx::texture::{texture_from_sprite, Texture};
use gmrt::render::Renderer;
use gmrt::world::{ObjectDef, SpriteInfo, World};

fn tex(w: u32, h: u32, px: [u8; 4]) -> Texture {
    Texture {
        width: w,
        height: h,
        pixels: px.iter().cycle().take((w * h * 4) as usize).copied().collect(),
    }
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
    c.fill_gm_colour(0x00FF_00);
    let t = Texture { width: 1, height: 1, pixels: vec![9, 9, 9, 0] };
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
    let t = Texture { width: 0, height: 0, pixels: vec![] };
    blit(&mut c, &t, 0.0, 0.0, 1.0, 1.0, Blend::Normal);
    assert_eq!(c.fingerprint(), Canvas::new(4, 4).fingerprint());
}

#[test]
fn an_instance_draws_its_sub_image_at_its_position() {
    let mut w = World::default();
    w.objects.push(ObjectDef {
        name: "a".into(), parent: -1, sprite: 0, mask: -1, depth: 0.0,
        solid: false, visible: true, persistent: false, events: vec![],
    });
    w.sprites.insert(0, SpriteInfo { width: 2.0, height: 2.0, xorigin: 1.0, yorigin: 1.0, masks: vec![], frames: 1 });
    let id = w.create(0);
    w.get(id).unwrap().x = 8.0;
    w.get(id).unwrap().y = 8.0;

    let mut r = FrameRenderer::capture(&w, 16, 16);
    r.textures.insert(0, vec![tex(2, 2, [7, 8, 9, 255])]);
    r.begin(16, 16);
    r.ops(&[gmrt::draw::Op::Sprite { sprite: 0, subimg: 0.0, x: 8.0, y: 8.0, xscale: 1.0, yscale: 1.0, rot: 0.0, colour: 0xFFFFFF, alpha: 1.0 }]);
    r.end();
    assert_eq!(r.canvas.get(7, 7), [7, 8, 9, 255], "origin 1,1 puts the top-left at 7,7");
    assert_eq!(r.canvas.get(8, 8), [7, 8, 9, 255]);
    assert_eq!(r.canvas.get(9, 9), [0, 0, 0, 0]);
}

#[test]
fn an_instance_without_a_sprite_draws_nothing() {
    let mut w = World::default();
    w.objects.push(ObjectDef {
        name: "a".into(), parent: -1, sprite: -1, mask: -1, depth: 0.0,
        solid: false, visible: true, persistent: false, events: vec![],
    });
    let _id = w.create(0);
    let mut r = FrameRenderer::capture(&w, 8, 8);
    r.ops(&[gmrt::draw::Op::Sprite { sprite: 0, subimg: 0.0, x: 4.0, y: 4.0, xscale: 1.0, yscale: 1.0, rot: 0.0, colour: 0xFFFFFF, alpha: 1.0 }]);
    assert_eq!(r.canvas.fingerprint(), Canvas::new(8, 8).fingerprint());
    let empty = gmdata::sprite::Sprite { name: "s".into(), origin: (0, 0), frames: vec![], transparent: false, masks: vec![] };
    assert!(texture_from_sprite(&empty, 0).is_none());
}
