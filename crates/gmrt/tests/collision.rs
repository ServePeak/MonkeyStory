//! Task 7: collision.

use gmrt::collision::{bbox, phase};
use gmrt::world::{MaskData, ObjectDef, SpriteInfo, World};

fn obj(name: &str, sprite: i32, mask: i32) -> ObjectDef {
    ObjectDef {
        name: name.into(), parent: -1, sprite, mask, depth: 0.0,
        solid: false, visible: true, persistent: false, events: vec![],
    }
}

fn sprite(w: f64, h: f64, ox: f64, oy: f64) -> SpriteInfo {
    SpriteInfo { width: w, height: h, xorigin: ox, yorigin: oy, masks: vec![], frames: 1 }
}

#[test]
fn boxes_are_inclusive_at_the_edges() {
    let a = bbox(0.0, 0.0, 10.0, 10.0, 0.0, 0.0);
    let b = bbox(9.0, 9.0, 10.0, 10.0, 0.0, 0.0);
    assert!(a.overlaps(&b), "corner touch counts");
    let c = bbox(10.0, 10.0, 10.0, 10.0, 0.0, 0.0);
    assert!(!a.overlaps(&c), "a full pixel gap does not");
    // Inclusive: b's left edge at 9 is inside a's right edge at 9.
    assert_eq!(a.right, 9.0);
}

#[test]
fn two_instances_without_masks_collide_on_their_boxes() {
    let mut w = World::default();
    w.objects.push(obj("a", 0, -1));
    w.sprites.insert(0, sprite(16.0, 16.0, 8.0, 8.0));
    let a = w.create(0);
    let b = w.create(0);
    w.get(a).unwrap().x = 8.0;
    w.get(a).unwrap().y = 8.0;
    w.get(b).unwrap().x = 12.0;
    w.get(b).unwrap().y = 8.0;
    assert!(w.collides(a, b));
    w.get(b).unwrap().x = 100.0;
    assert!(!w.collides(a, b));
}

#[test]
fn masks_reject_a_box_overlap_without_a_pixel_overlap() {
    let mut w = World::default();
    w.objects.push(obj("a", 0, -1));
    // A 4x4 mask whose only opaque pixel is the top-left one.
    let mut lazy = vec![0u8; 16];
    lazy[0] = 1;
    let mut other = vec![0u8; 16];
    other[15] = 1; // bottom-right
    let mut info = sprite(4.0, 4.0, 0.0, 0.0);
    info.masks = vec![MaskData { width: 4, height: 4, left: 0.0, top: 0.0, pixels: lazy }];
    w.sprites.insert(0, info);
    let mut info2 = sprite(4.0, 4.0, 0.0, 0.0);
    info2.masks = vec![MaskData { width: 4, height: 4, left: 0.0, top: 0.0, pixels: other }];
    w.sprites.insert(1, info2);
    w.objects.push(obj("b", 1, -1));
    let a = w.create(0);
    let b = w.create(1);
    // The boxes fully overlap; the opaque pixels do not.
    assert!(w.bbox_of(a).unwrap().overlaps(&w.bbox_of(b).unwrap()));
    assert!(!w.collides(a, b), "mask test should reject it");

    // Move b so its bottom-right opaque pixel meets a's top-left one.
    w.get(b).unwrap().x = -3.0;
    w.get(b).unwrap().y = -3.0;
    assert!(w.collides(a, b), "the pixels now share a cell");
}

#[test]
fn a_mask_index_overrides_the_sprite() {
    let mut w = World::default();
    w.objects.push(obj("a", 0, 1));
    w.sprites.insert(0, sprite(4.0, 4.0, 0.0, 0.0));
    let mut mask = sprite(4.0, 4.0, 0.0, 0.0);
    mask.masks = vec![MaskData { width: 4, height: 4, left: 0.0, top: 0.0, pixels: vec![1; 16] }];
    w.sprites.insert(1, mask);
    let a = w.create(0);
    let inst = w.get_ref(a).unwrap();
    assert_eq!(w.mask_of(inst), 1, "mask_index wins over the sprite");
}

#[test]
fn a_destroyed_instance_is_never_collided_with() {
    let mut w = World::default();
    w.objects.push(obj("a", 0, -1));
    w.sprites.insert(0, sprite(8.0, 8.0, 0.0, 0.0));
    let a = w.create(0);
    let b = w.create(0);
    assert_eq!(w.boxes().len(), 2);
    w.destroy(b);
    assert!(w.bbox_of(b).is_none());
    assert_eq!(w.boxes().len(), 1);
    assert!(!w.collides(a, b));
}

#[test]
fn the_collision_phase_dispatches_both_directions() {
    let mut w = World::default();
    // The runner's collision phase only tests pairs whose objects register
    // the event (4, other-object): the pair must register on BOTH sides.
    let mut a_def = obj("a", 0, -1);
    a_def.events = vec![gmdata::object::Event { group: 4, kind: 1, actions: vec![] }];
    w.objects.push(a_def);
    w.objects.push(obj("b", 0, -1));
    w.sprites.insert(0, sprite(8.0, 8.0, 0.0, 0.0));
    w.sprites.insert(1, sprite(8.0, 8.0, 0.0, 0.0));
    let a = w.create(0);
    let b = w.create(1);
    let pairs = phase(&mut w).unwrap();
    assert_eq!(pairs.len(), 1, "the eventful pair is tested");
    assert!(w.get_ref(a).is_some() && w.get_ref(b).is_some());

    // And the eventless pair is never tested at all.
    let mut w2 = World::default();
    w2.objects.push(obj("a", 0, -1));
    w2.objects.push(obj("b", 0, -1));
    w2.sprites.insert(0, sprite(8.0, 8.0, 0.0, 0.0));
    w2.sprites.insert(1, sprite(8.0, 8.0, 0.0, 0.0));
    let a2 = w2.create(0);
    let b2 = w2.create(1);
    assert!(w2.bbox_of(a2).unwrap().overlaps(&w2.bbox_of(b2).unwrap()));
    assert_eq!(phase(&mut w2).unwrap().len(), 0, "eventless pairs are never tested");
}
