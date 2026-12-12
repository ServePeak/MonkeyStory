//! Task 7: collision.

use gmdata::object::{Action, Event};
use gmrt::collision::{bbox, phase};
use gmrt::world::{MaskData, ObjectDef, SpriteInfo, World};

fn obj(name: &str, sprite: i32, mask: i32) -> ObjectDef {
    ObjectDef {
        name: name.into(),
        parent: -1,
        sprite,
        mask,
        depth: 0.0,
        solid: false,
        visible: true,
        persistent: false,
        events: vec![].into(),
    }
}

fn sprite(w: f64, h: f64, ox: f64, oy: f64) -> SpriteInfo {
    SpriteInfo {
        width: w,
        height: h,
        xorigin: ox,
        yorigin: oy,
        masks: vec![],
        frames: 1,
    }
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
    info.masks = vec![MaskData {
        width: 4,
        height: 4,
        left: 0.0,
        top: 0.0,
        right: 3.0,
        bottom: 3.0,
        pixels: lazy.into(),
    }];
    w.sprites.insert(0, info);
    let mut info2 = sprite(4.0, 4.0, 0.0, 0.0);
    info2.masks = vec![MaskData {
        width: 4,
        height: 4,
        left: 0.0,
        top: 0.0,
        right: 3.0,
        bottom: 3.0,
        pixels: other.into(),
    }];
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

/// FUN_004aa958 subtracts the sprite origin from every mask bbox edge before
/// rounding. Skipping that in the precise phase shifts the scan window away
/// from the opaque pixels whenever a sprite has a non-zero origin, so two
/// instances whose real ink overlaps test as non-colliding. The broad-phase
/// box is origin-normalised, so this gap hides behind a passing `bbox`
/// overlap assertion.
#[test]
fn precise_mask_collision_normalises_the_sprite_origin() {
    let mut w = World::default();
    // 8x8 sprite, origin (4,4); its opaque ink is the bottom-right quadrant,
    // i.e. bbox offsets 4..7 in sprite pixel-array coordinates.
    let mut pixels = vec![0u8; 64];
    for y in 4..8 {
        for x in 4..8 {
            pixels[y * 8 + x] = 1;
        }
    }
    let mut info = sprite(8.0, 8.0, 4.0, 4.0);
    info.masks = vec![MaskData {
        width: 8,
        height: 8,
        left: 4.0,
        top: 4.0,
        right: 7.0,
        bottom: 7.0,
        pixels: pixels.into(),
    }];
    w.sprites.insert(0, info);
    w.objects.push(obj("a", 0, -1));
    let a = w.create(0);
    let b = w.create(0);
    // True ink of A: x/y 0..3. True ink of B at (2,2): x/y 2..5. They share
    // the cell (2,2)..(3,3).
    w.get(b).unwrap().x = 2.0;
    w.get(b).unwrap().y = 2.0;
    assert!(w.bbox_of(a).unwrap().overlaps(&w.bbox_of(b).unwrap()));
    assert!(w.collides(a, b));
}

#[test]
fn the_mask_frame_is_the_floor_of_the_image_index() {
    let mut w = World::default();
    w.objects.push(obj("a", 0, -1));
    w.objects.push(obj("b", 1, -1));
    let full = MaskData {
        width: 4,
        height: 4,
        left: 0.0,
        top: 0.0,
        right: 3.0,
        bottom: 3.0,
        pixels: vec![1; 16].into(),
    };
    let empty = MaskData {
        width: 4,
        height: 4,
        left: 0.0,
        top: 0.0,
        right: 3.0,
        bottom: 3.0,
        pixels: vec![0; 16].into(),
    };
    let mut a = sprite(4.0, 4.0, 0.0, 0.0);
    a.frames = 2;
    a.masks = vec![full.clone(), empty];
    w.sprites.insert(0, a);
    let mut b = sprite(4.0, 4.0, 0.0, 0.0);
    b.masks = vec![full];
    w.sprites.insert(1, b);
    let ai = w.create(0);
    let bi = w.create(1);
    w.get(ai).unwrap().image_index = 0.5;
    // FUN_004238e8 is floor: frame 0 is the frame in use, and it is opaque.
    // Rust's round() would select frame 1, whose mask is empty.
    assert!(
        w.collides(ai, bi),
        "the floor frame 0 mask is the one tested"
    );
    w.get(ai).unwrap().image_index = 1.5;
    assert!(
        !w.collides(ai, bi),
        "past 1.0 the empty frame 1 mask is tested"
    );
}

#[test]
fn a_mask_index_overrides_the_sprite() {
    let mut w = World::default();
    w.objects.push(obj("a", 0, 1));
    w.sprites.insert(0, sprite(4.0, 4.0, 0.0, 0.0));
    let mut mask = sprite(4.0, 4.0, 0.0, 0.0);
    mask.masks = vec![MaskData {
        width: 4,
        height: 4,
        left: 0.0,
        top: 0.0,
        right: 3.0,
        bottom: 3.0,
        pixels: vec![1; 16].into(),
    }];
    w.sprites.insert(1, mask);
    let a = w.create(0);
    let inst = w.get_ref(a).unwrap();
    assert_eq!(w.mask_of(inst), 1, "mask_index wins over the sprite");
}

fn act(name: &str, field72: u32, relative: bool) -> Action {
    Action {
        f04: 1,
        f0c: 0,
        f08: 0,
        bool16: false,
        bool20: false,
        bool24: false,
        invert: false,
        field28: 0,
        name: name.into(),
        code: String::new(),
        field36: 0,
        int_params: vec![],
        field72,
        relative,
        negate: false,
        str_params: vec![],
    }
}

/// `FUN_00539878` (the pair-list writer) walks object indices A=0..n-1 and,
/// for each, object indices B=A..n-1, appending the pair when either object
/// has a Collision event naming the other. `FUN_00539bb4` then walks instances
/// of A in creation order and, inside each, instances of B in creation order.
/// The port's `BTreeSet` of global instance slots instead walks creation order
/// across all objects, so interleaved spawns of two object types fire the same
/// pairs in a different order. This records the order of one object's event
/// through a global, which is observable GML state.
#[test]
fn collision_events_fire_in_the_runners_object_grouped_pair_order() {
    use gmvm::value::Value;

    let record_other = Action {
        f0c: 7,
        str_params: vec!["global.seq = global.seq * 10 + other.tag;".into()],
        ..act("", 0, false)
    };
    let mut a = obj("a", 0, -1);
    a.events = vec![Event {
        group: 4,
        kind: 1,
        actions: vec![record_other],
    }]
    .into();
    let mut w = World::default();
    w.objects.push(a); // object 0
    w.objects.push(obj("b", 0, -1)); // object 1
    w.sprites.insert(0, sprite(16.0, 16.0, 0.0, 0.0));

    // Creation order interleaves the two object types: b3(0), a1(1), b4(2),
    // a2(3), b5(4). All five boxes overlap.
    let b3 = w.create(1);
    let a1 = w.create(0);
    let b4 = w.create(1);
    let a2 = w.create(0);
    let b5 = w.create(1);
    for (id, tag) in [(b3, 3), (a1, 1), (b4, 4), (a2, 2), (b5, 5)] {
        w.get(id)
            .unwrap()
            .vars
            .insert("tag".into(), Value::Real(tag as f64));
    }

    phase(&mut w).expect("the collision phase runs");
    let seq = match w.globals.get("seq") {
        Some(Value::Real(n)) => *n as u64,
        other => panic!("expected a recorded sequence, got {other:?}"),
    };
    // Runner: all of a1's b instances (3,4,5), then all of a2's (3,4,5).
    assert_eq!(
        seq, 345345,
        "the runner groups instances by object; global-slot order gives 334545"
    );
}

/// FUN_00539bb4 tests each pair at its own turn, so an event that moves an
/// actor can create a new overlap later in the SAME phase. A pair list built
/// once from the frame's initial boxes could never see it.
#[test]
fn a_pair_created_by_an_earlier_collision_event_is_dispatched() {
    let mut w = World::default();
    // a's collision with object 1 (b) moves every b to c's position.
    let mut a = obj("a", 0, -1);
    let move_b = Action {
        f0c: 7,
        str_params: vec!["other.x = 100; other.y = 100;".into()],
        ..act("", 0, false)
    };
    a.events = vec![Event {
        group: 4,
        kind: 1,
        actions: vec![move_b],
    }]
    .into();
    w.objects.push(a);
    w.objects.push(obj("b", 0, -1));
    // c's collision with object 1 (b) creates a probe.
    let mut c = obj("c", 0, -1);
    c.events = vec![Event {
        group: 4,
        kind: 1,
        actions: vec![Action {
            name: "action_create_object".into(),
            int_params: vec![3],
            ..act("", 0, false)
        }],
    }]
    .into();
    w.objects.push(c);
    w.objects.push(obj("probe", 0, -1));
    w.sprites.insert(0, sprite(8.0, 8.0, 0.0, 0.0));
    let (a_id, b_id, c_id) = (w.create(0), w.create(1), w.create(2));
    for (id, x, y) in [(a_id, 0.0, 0.0), (b_id, 0.0, 0.0), (c_id, 100.0, 100.0)] {
        let mut inst = w.get(id).unwrap();
        inst.x = x;
        inst.y = y;
    }
    w.invalidate_boxes();
    let pairs = phase(&mut w).expect("the collision phase runs");
    assert!(
        pairs.contains(&(b_id, c_id)),
        "the new overlap was tested: {pairs:?}"
    );
    assert!(w.live().any(|i| i.object == 3), "c's collision event ran");
}

/// The runner tests a pair and dispatches both directions without checking
/// whether the first event destroyed one of the instances (`FUN_00539bb4`
/// calls `FUN_004b20b0` twice unconditionally after one test), so enemy 1's
/// event still runs when the bullet's event destroyed the bullet. But
/// `FUN_004ad1a0` re-tests both alive flags for every later pair, so the
/// dead bullet never reaches enemy 2 in the same phase: a banana that the
/// first enemy's handler destroys hits only that enemy.
///
/// Kills: skipping the second direction of a tested pair, or dispatching
/// later pairs that involve an instance destroyed earlier in the phase.
#[test]
fn a_dead_instance_skips_later_pairs_but_both_directions_of_a_tested_pair_still_fire() {
    let mut w = World::default();
    let mut bullet = obj("bullet", 0, -1);
    bullet.events = vec![Event {
        group: 4,
        kind: 1,
        actions: vec![act("action_kill_object", u32::MAX, false)],
    }]
    .into();
    w.objects.push(bullet);
    let mut enemy = obj("enemy", 1, -1);
    let inc = Action {
        f04: 1,
        f0c: 7,
        f08: 603,
        bool16: false,
        bool20: false,
        bool24: true,
        invert: true,
        field28: 0,
        name: String::new(),
        code: String::new(),
        field36: 0,
        int_params: vec![],
        field72: u32::MAX,
        relative: false,
        negate: false,
        str_params: vec!["hits += 1".into()],
    };
    enemy.events = vec![Event {
        group: 4,
        kind: 0,
        actions: vec![inc],
    }]
    .into();
    w.objects.push(enemy);
    w.sprites.insert(0, sprite(8.0, 8.0, 0.0, 0.0));
    w.sprites.insert(1, sprite(8.0, 8.0, 0.0, 0.0));
    let b = w.create(0);
    let e1 = w.create(1);
    let e2 = w.create(1);
    for id in [b, e1, e2] {
        let mut inst = w.get(id).unwrap();
        inst.x = 8.0;
        inst.y = 8.0;
    }
    phase(&mut w).unwrap();
    assert!(
        w.get_ref(b).is_none(),
        "the bullet's own event destroyed it on the first pair"
    );
    let hits = |w: &World, id: i32| w.get_ref(id).and_then(|i| i.vars.get("hits")).cloned();
    assert_eq!(
        hits(&w, e1),
        Some(gmvm::value::Value::Real(1.0)),
        "the first enemy was hit in both directions"
    );
    assert_eq!(
        hits(&w, e2),
        None,
        "the second enemy is untouched: the bullet died on the first pair"
    );
}

/// The real banana pattern: the projectile has no enemy handler of its own;
/// the enemy's handler deals damage and then destroys the other instance
/// (kill-other: applies-to -2, exactly as `basemonster` 4/1 and 4/75 do).
/// A banana overlapping two enemies in one frame damages only the first.
#[test]
fn a_banana_killed_by_the_first_enemy_does_not_hit_the_second() {
    let kill_other = Action {
        f04: 1,
        f0c: 0,
        f08: 0,
        bool16: false,
        bool20: false,
        bool24: true,
        invert: true,
        field28: 0,
        name: "action_kill_object".into(),
        code: String::new(),
        field36: 0,
        int_params: vec![],
        field72: 4294967294,
        relative: false,
        negate: false,
        str_params: vec![],
    };
    let damage = Action {
        f04: 1,
        f0c: 7,
        f08: 603,
        bool16: false,
        bool20: false,
        bool24: true,
        invert: true,
        field28: 0,
        name: String::new(),
        code: String::new(),
        field36: 0,
        int_params: vec![],
        field72: u32::MAX,
        relative: false,
        negate: false,
        str_params: vec!["hits += 1".into()],
    };
    let mut w = World::default();
    w.objects.push(obj("Banana", 0, -1));
    let mut enemy = obj("enemy", 1, -1);
    enemy.events = vec![Event {
        group: 4,
        kind: 0,
        actions: vec![damage, kill_other],
    }]
    .into();
    w.objects.push(enemy);
    w.sprites.insert(0, sprite(8.0, 8.0, 0.0, 0.0));
    w.sprites.insert(1, sprite(8.0, 8.0, 0.0, 0.0));
    let banana = w.create(0);
    let e1 = w.create(1);
    let e2 = w.create(1);
    for id in [banana, e1, e2] {
        let mut inst = w.get(id).unwrap();
        inst.x = 8.0;
        inst.y = 8.0;
    }
    phase(&mut w).unwrap();
    assert!(
        w.get_ref(banana).is_none(),
        "the first enemy's kill-other destroyed the banana"
    );
    let hits = |w: &World, id: i32| w.get_ref(id).and_then(|i| i.vars.get("hits")).cloned();
    assert_eq!(
        hits(&w, e1),
        Some(gmvm::value::Value::Real(1.0)),
        "the first enemy took the hit"
    );
    assert_eq!(
        hits(&w, e2),
        None,
        "the second enemy was not hit by the same banana"
    );
}

/// The explicit multi-hit shapes stay multi-hit: a projectile whose handler
/// does NOT kill it (the bouncing Lucky/Freezing pattern — the enemy handler
/// has no kill-other for 4/311, and the banana itself bounces instead of
/// dying) is alive for every pair and damages each enemy it overlaps.
#[test]
fn a_projectile_that_survives_its_hit_damages_every_overlapped_enemy() {
    let damage = Action {
        f04: 1,
        f0c: 7,
        f08: 603,
        bool16: false,
        bool20: false,
        bool24: true,
        invert: true,
        field28: 0,
        name: String::new(),
        code: String::new(),
        field36: 0,
        int_params: vec![],
        field72: u32::MAX,
        relative: false,
        negate: false,
        str_params: vec!["hits += 1".into()],
    };
    let mut w = World::default();
    w.objects.push(obj("LuckyBanana", 0, -1));
    let mut enemy = obj("enemy", 1, -1);
    enemy.events = vec![Event {
        group: 4,
        kind: 0,
        actions: vec![damage],
    }]
    .into();
    w.objects.push(enemy);
    w.sprites.insert(0, sprite(8.0, 8.0, 0.0, 0.0));
    w.sprites.insert(1, sprite(8.0, 8.0, 0.0, 0.0));
    let banana = w.create(0);
    let e1 = w.create(1);
    let e2 = w.create(1);
    for id in [banana, e1, e2] {
        let mut inst = w.get(id).unwrap();
        inst.x = 8.0;
        inst.y = 8.0;
    }
    phase(&mut w).unwrap();
    assert!(
        w.get_ref(banana).map(|i| i.alive).unwrap_or(false),
        "nothing killed the bouncing banana"
    );
    let hits = |w: &World, id: i32| w.get_ref(id).and_then(|i| i.vars.get("hits")).cloned();
    assert_eq!(hits(&w, e1), Some(gmvm::value::Value::Real(1.0)));
    assert_eq!(hits(&w, e2), Some(gmvm::value::Value::Real(1.0)));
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
    a_def.events = vec![gmdata::object::Event {
        group: 4,
        kind: 1,
        actions: vec![],
    }]
    .into();
    w.objects.push(a_def);
    w.objects.push(obj("b", 0, -1));
    w.sprites.insert(0, sprite(8.0, 8.0, 0.0, 0.0));
    w.sprites.insert(1, sprite(8.0, 8.0, 0.0, 0.0));
    let a = w.create(0);
    let b = w.create(1);
    let pairs = phase(&mut w).unwrap();
    assert_eq!(pairs.len(), 1, "the eventful pair is tested");
    assert!(
        w.get_ref(a).map(|i| i.alive).unwrap_or(false)
            && w.get_ref(b).map(|i| i.alive).unwrap_or(false)
    );

    // And the eventless pair is never tested at all.
    let mut w2 = World::default();
    w2.objects.push(obj("a", 0, -1));
    w2.objects.push(obj("b", 0, -1));
    w2.sprites.insert(0, sprite(8.0, 8.0, 0.0, 0.0));
    w2.sprites.insert(1, sprite(8.0, 8.0, 0.0, 0.0));
    let a2 = w2.create(0);
    let b2 = w2.create(1);
    assert!(w2.bbox_of(a2).unwrap().overlaps(&w2.bbox_of(b2).unwrap()));
    assert_eq!(
        phase(&mut w2).unwrap().len(),
        0,
        "eventless pairs are never tested"
    );
}

/// Kills: using the sprite rectangle as the collision box, and treating the
/// mask's bbox `left/top` as the origin of its pixel array. `teleshaper` (the
/// teleporter trigger) is a 65x136 mask whose ink is only rows 122..135; the
/// bottom strip is the portal plate. The earlier test used the full sprite
/// rectangle for the broad phase and added `top` again when indexing the
/// pixels, so a player standing on the plate never met the trigger.
#[test]
fn a_mask_box_is_the_bbox_and_its_pixels_start_at_the_sprite_origin() {
    let mut w = World::default();
    w.objects.push(obj("trigger", 0, -1));
    w.objects.push(obj("player", 1, -1));

    let mut trigger = vec![0u8; 100];
    for y in 8..10 {
        for x in 2..8 {
            trigger[y * 10 + x] = 1;
        }
    }
    let mut info = sprite(10.0, 10.0, 0.0, 0.0);
    info.masks = vec![MaskData {
        width: 10,
        height: 10,
        left: 2.0,
        top: 8.0,
        right: 7.0,
        bottom: 9.0,
        pixels: trigger.into(),
    }];
    w.sprites.insert(0, info);

    let mut ink = vec![0u8; 100];
    ink[0] = 1;
    let mut player = sprite(10.0, 10.0, 0.0, 0.0);
    player.masks = vec![MaskData {
        width: 10,
        height: 10,
        left: 0.0,
        top: 0.0,
        right: 9.0,
        bottom: 9.0,
        pixels: ink.into(),
    }];
    w.sprites.insert(1, player);

    let trigger_id = w.create(0);
    let player_id = w.create(1);
    w.get(trigger_id).unwrap().x = 0.0;
    w.get(trigger_id).unwrap().y = 0.0;
    w.get(player_id).unwrap().x = 2.0;
    w.get(player_id).unwrap().y = 8.0;

    let box_ = w.bbox_of(trigger_id).expect("the mask has a box");
    assert_eq!(
        (box_.left, box_.top, box_.right, box_.bottom),
        (2.0, 8.0, 8.0, 10.0)
    );
    assert!(
        w.collides(trigger_id, player_id),
        "the player's ink at (2,8) is on the trigger's only ink row"
    );
    // One pixel to the left is outside the trigger's bbox and must not collide.
    w.get(player_id).unwrap().x = 1.0;
    assert!(!w.collides(trigger_id, player_id));
}

/// `FUN_00539bb4` tests and dispatches one collision pair before it moves on
/// to the next pair. A monster touching two adjacent wall tiles therefore
/// runs its 4/<wall> event at the first tile, which reverts the solid pair to
/// its previous position; the second tile is then tested at that reverted
/// position and no longer collides. The port used to collect every overlapping
/// pair first and dispatch them afterwards, so both tiles ran
/// `action_reverse_xdir` in the same frame: +3 became -3 and then +3 again,
/// leaving the monster wedged on the platform corner.
///
/// Kills: precomputing the pair list and dispatching all of it after the
/// collision walk.
#[test]
fn a_pair_is_retested_after_the_previous_pairs_event_reverts_the_mover() {
    let mut w = World::default();
    let mut monster = obj("monster", 0, -1);
    monster.events = vec![gmdata::object::Event {
        group: 4,
        kind: 1,
        actions: vec![gmdata::object::Action {
            f04: 1,
            f0c: 0,
            f08: 0,
            bool16: false,
            bool20: false,
            bool24: false,
            invert: false,
            field28: 0,
            name: "action_reverse_xdir".into(),
            code: String::new(),
            field36: 0,
            int_params: vec![],
            field72: u32::MAX,
            relative: false,
            negate: false,
            str_params: vec![],
        }],
    }]
    .into();
    w.objects.push(monster);
    let mut wall = obj("wall", 0, -1);
    wall.solid = true;
    w.objects.push(wall);
    w.sprites.insert(0, sprite(8.0, 8.0, 0.0, 0.0));
    let a = w.create(0);
    let b1 = w.create(1);
    let b2 = w.create(1);
    // The mover is at x=2, overlapping both wall tiles. Its previous position
    // is outside both, like a monster that walked into the corner this frame.
    for (id, x, y) in [(a, 2.0, 0.0), (b1, 6.0, 0.0), (b2, 6.0, 4.0)] {
        let mut inst = w.get(id).unwrap();
        inst.x = x;
        inst.y = y;
        inst.xprevious = if id == a { -10.0 } else { x };
        inst.yprevious = y;
    }
    w.get(a).unwrap().hspeed = 3.0;
    assert!(
        w.collides(a, b1) && w.collides(a, b2),
        "both tiles start overlapping"
    );
    phase(&mut w).unwrap();
    assert_eq!(
        w.get(a).unwrap().hspeed,
        -3.0,
        "the first wall flips hspeed exactly once; the reverted mover cannot hit the second tile"
    );
    let (ax, ay) = {
        let g = w.get(a).unwrap();
        (g.x, g.y)
    };
    assert_eq!((ax, ay), (-10.0, 0.0), "the solid pair reverted the mover");
}

/// Kills: undoing both axes for every solid collision. An actor that lands on
/// a platform overlaps it by one pixel vertically but by its whole width
/// horizontally, so the vertical axis is the penetration. Its horizontal step
/// must survive; reverting x too made every enemy that stood on a platform
/// freeze in place after its first step.
#[test]
fn a_solid_landing_resets_both_axes_before_the_event() {
    let mut w = World::default();
    let mut lander = obj("nub", 0, -1);
    lander.events = vec![Event {
        group: 4,
        kind: 1,
        actions: vec![],
    }]
    .into();
    w.objects.push(lander);
    let mut wall = obj("wall", 0, -1);
    wall.solid = true;
    w.objects.push(wall);
    w.sprites.insert(0, sprite(8.0, 8.0, 0.0, 0.0));
    let a = w.create(0);
    let b = w.create(1);
    // The walker was one pixel higher last step and moved right and down onto
    // the top of the wall this step.
    for (id, x, y, px, py) in [(a, 10.0, 1.0, 5.0, 0.0), (b, 10.0, 8.0, 10.0, 8.0)] {
        let mut inst = w.get(id).unwrap();
        inst.x = x;
        inst.y = y;
        inst.xprevious = px;
        inst.yprevious = py;
    }
    assert!(
        w.collides(a, b),
        "the boxes touch on the platform's top row"
    );
    phase(&mut w).unwrap();
    // `FUN_004abf7c` copies xprevious/yprevious back together. The event's
    // own move_contact is what turns that reset into a landing; an axis-only
    // revert let walkers drift along a wall they were supposed to be stopped
    // by.
    assert_eq!(w.get(a).unwrap().x, 5.0, "the whole position is reset");
    assert_eq!(w.get(a).unwrap().y, 0.0, "both axes come from previous");
}

/// Kills: adding every solid pair to the collision table. The runner iterates
/// its object-pair table, which only contains object pairs that define a
/// Collision event for each other. These two are solid and have events, but
/// for a third object; they must not be paired. Nubv2/NUB/player are in the
/// same situation: treating "either solid" as a pair made enemies block the
/// player and every other enemy type, and pushed the player around by
/// invisible actors.
#[test]
fn solid_actors_without_a_mutual_collision_event_do_not_pair() {
    let mut w = World::default();
    let mut mover = obj("Nubv2", 0, -1);
    mover.solid = true;
    mover.events = vec![Event {
        group: 4,
        kind: 99,
        actions: vec![],
    }]
    .into();
    w.objects.push(mover);
    let mut wall = obj("other", 0, -1);
    wall.solid = true;
    wall.events = vec![Event {
        group: 4,
        kind: 98,
        actions: vec![],
    }]
    .into();
    w.objects.push(wall);
    w.sprites.insert(0, sprite(8.0, 8.0, 0.0, 0.0));
    let a = w.create(0);
    let b = w.create(1);
    for (id, x, y, px) in [(a, 2.0, 0.0, -10.0), (b, 6.0, 0.0, 6.0)] {
        let mut inst = w.get(id).unwrap();
        inst.x = x;
        inst.y = y;
        inst.xprevious = px;
        inst.yprevious = y;
    }
    w.get(a).unwrap().hspeed = 3.0;
    assert!(w.collides(a, b), "the boxes overlap");
    let pairs = phase(&mut w).unwrap();
    assert!(
        pairs.is_empty(),
        "no object pair means no collision phase work"
    );
    assert_eq!(
        w.get(a).unwrap().x,
        2.0,
        "the mover was not reset or pushed"
    );
}

/// The runner does not lift solid spawns either. Nubv2 is `solid` in the
/// shipped object table, but the game's constructor still keeps the authored
/// y (and yprevious/ystart) even when its mask overlaps the platform.
#[test]
fn a_solid_enemy_spawn_keeps_its_platform_overlap() {
    let mut w = World::default();
    let mut mover = obj("Nubv2", 0, -1);
    mover.solid = true;
    let mut platform = obj("wall", 0, -1);
    platform.solid = true;
    w.objects.push(mover);
    w.objects.push(platform);
    w.sprites.insert(0, sprite(8.0, 8.0, 0.0, 0.0));
    let a = w.create(0);
    let b = w.create(1);
    for (id, x, y) in [(a, 0.0, 0.0), (b, 0.0, 4.0)] {
        let mut inst = w.get(id).unwrap();
        inst.x = x;
        inst.y = y;
        inst.xprevious = x;
        inst.yprevious = y;
        inst.ystart = y;
    }
    w.get(a).unwrap().hspeed = 5.0;
    assert!(w.collides(a, b), "the spawn starts inside the platform");
    w.settle_spawned_actor(a);
    let (iy, iyp, iys) = {
        let inst = w.get(a).unwrap();
        (inst.y, inst.yprevious, inst.ystart)
    };
    assert_eq!(iy, 0.0, "a solid spawn keeps its authored y");
    assert_eq!(iyp, 0.0, "a solid spawn keeps yprevious");
    assert_eq!(iys, 0.0, "a solid spawn keeps ystart");
    assert!(w.collides(a, b), "the overlap is unchanged");
}

/// The runner has NO spawn settling: its instance constructor only copies the
/// spawn x/y, zeroes the speeds, computes the bbox and marks the instance
/// alive (004ab45c). The only `move_contact` sites in the GML dump are
/// Collision/Step events, never Create (0/0); `place_free`,
/// `move_contact_solid` and `move_contact_all` never appear at all. An enemy
/// placed overlapping a solid must therefore keep the exact coordinates the
/// data gave it.
///
/// Surface: this calls `settle_spawned_actor` directly — the narrowest public
/// entry point. The full spawn path (`mkboot::start` / `instance_create`)
/// requires the shipped executable fixture and a room full of unrelated
/// instances, which would hide whether the lift itself happened.
#[test]
fn an_enemy_spawned_inside_a_solid_keeps_its_spawn_coordinates() {
    let mut w = World::default();
    let mut enemy = obj("Nubv2", 0, -1);
    enemy.solid = true;
    let mut platform = obj("wall", 0, -1);
    platform.solid = true;
    w.objects.push(enemy);
    w.objects.push(platform);
    w.sprites.insert(0, sprite(8.0, 8.0, 0.0, 0.0));
    let a = w.create(0);
    let b = w.create(1);
    for (id, x, y) in [(a, 0.0, 0.0), (b, 0.0, 4.0)] {
        let mut inst = w.get(id).unwrap();
        inst.x = x;
        inst.y = y;
        inst.xprevious = x;
        inst.yprevious = y;
        inst.ystart = y;
    }
    w.get(a).unwrap().hspeed = 5.0;
    assert!(w.collides(a, b), "the spawn starts inside the platform");
    w.settle_spawned_actor(a);
    let (iy, iyp, iys) = {
        let inst = w.get(a).unwrap();
        (inst.y, inst.yprevious, inst.ystart)
    };
    assert_eq!(iy, 0.0, "the runner does not lift a spawn out of a solid");
    assert_eq!(iyp, 0.0, "yprevious must stay at the spawn row");
    assert_eq!(iys, 0.0, "ystart must stay at the spawn row");
    assert!(w.collides(a, b), "the spawn overlap is unchanged");
}

/// Kills: classifying enemies by an ad-hoc per-object exception, or letting
/// their solid flag make them collide with the player/each other. The shipped
/// data has the player and Nubv2 both solid, but Nubv2 has no Collision event
/// naming the player; the base class is what keeps this rule global.
#[test]
fn the_real_object_table_uses_the_enemy_base_class() {
    use gmrt::collision_table::CollisionClass;
    let path = gmdata::fixtures::executable().expect("G1: set MONKEYSTORY_EXE");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("the game");
    let slot = game
        .rooms
        .iter()
        .position(|r| {
            r.as_ref()
                .map(|r| r.name == "Monkey Cage 2")
                .unwrap_or(false)
        })
        .expect("Monkey Cage 2");
    let room = game.rooms[slot].as_ref().unwrap();
    let world = mkboot::booted_world(&game, room).expect("a world");
    let table = world.collision_table.as_ref().expect("the table");
    let object = |name: &str| {
        world
            .objects
            .iter()
            .position(|o| o.name == name)
            .unwrap_or_else(|| panic!("object {name}"))
    };
    let (player, nub, nubv2, wall, block) = (
        object("Monkey"),
        object("NUB!!!!!"),
        object("Nubv2"),
        object("Wall"),
        object("Monsterblock"),
    );
    assert_eq!(table.class_of(player), Some(CollisionClass::Player));
    assert_eq!(table.class_of(nub), Some(CollisionClass::Enemy));
    assert_eq!(table.class_of(nubv2), Some(CollisionClass::Enemy));
    assert!(!table.allows(nubv2, player), "enemy vs player");
    assert!(!table.allows(nub, player), "early enemy vs player");
    assert!(!table.allows(nubv2, nub), "enemy type vs other enemy type");
    assert!(table.allows(nubv2, wall), "enemy still collides with Wall");
    assert!(
        table.allows(nubv2, block),
        "enemy still collides with Monsterblock"
    );
    assert!(
        table.allows(nub, block),
        "NUB still collides with Monsterblock"
    );
}

/// Kills: applying the enemy base class only to the collision-event phase.
/// `place_free` / `action_move_contact` test the solid flag, so a solid enemy
/// still stopped another enemy's downward landing (the "enemies stand on top
/// of each other" bug) and a solid Nubv2 blocked the player even though no
/// collision event exists between them. The same global class table must
/// filter solid queries too.
#[test]
fn a_solid_enemy_does_not_block_place_free_but_a_wall_does() {
    use gmrt::collision_table::CollisionTable;
    let mut w = World::default();
    w.objects.push(obj("Monkey", 0, -1));
    let mut enemy = obj("Nubv2", 0, -1);
    enemy.solid = true;
    w.objects.push(enemy);
    let mut wall = obj("Wall", 0, -1);
    wall.solid = true;
    w.objects.push(wall);
    w.sprites.insert(0, sprite(8.0, 8.0, 0.0, 0.0));
    w.collision_table = Some(std::sync::Arc::new(CollisionTable::from_defs(&w.objects)));
    let player = w.create(0);
    let foe = w.create(1);
    let solid = w.create(2);
    for (id, x, y) in [(player, 40.0, 40.0), (foe, 0.0, 0.0), (solid, 50.0, 50.0)] {
        let mut inst = w.get(id).unwrap();
        inst.x = x;
        inst.y = y;
        inst.xprevious = x;
        inst.yprevious = y;
    }
    assert!(
        w.place_free_at(player, 0.0, 0.0),
        "the player must not be blocked by a solid enemy"
    );
    assert!(
        w.place_free_at(foe, 0.0, 0.0),
        "the caller is never its own obstacle"
    );
    assert!(
        !w.place_free_at(foe, 50.0, 50.0),
        "a solid wall still blocks the enemy"
    );
}

/// Kills: using the raw mask bbox without subtracting the sprite origin.
/// `FUN_004aa958` subtracts the sprite's +0xc/+0x10 origin before rounding.
/// The town rope is a 7x32 sprite with origin (3,16), so omitting it moved the
/// climbable strip 16px down and cut the rope off before the platform.
#[test]
fn a_masked_box_is_offset_by_the_sprite_origin() {
    let mut w = World::default();
    w.objects.push(obj("a", 0, -1));
    let mut info = sprite(8.0, 8.0, 2.0, 3.0);
    info.masks = vec![MaskData {
        width: 8,
        height: 8,
        left: 0.0,
        top: 0.0,
        right: 7.0,
        bottom: 7.0,
        pixels: vec![1; 64].into(),
    }];
    w.sprites.insert(0, info);
    let a = w.create(0);
    w.get(a).unwrap().x = 10.0;
    w.get(a).unwrap().y = 20.0;
    let b = w.bbox_of(a).expect("masked box");
    // The runner's broad-phase right/bottom are the exclusive edge
    // (`(mask.right - origin) + 1`), which is why the fixture sprite's 8px mask
    // spans 8..16 rather than 8..15.
    assert_eq!((b.left, b.top), (8.0, 17.0));
    assert_eq!((b.right, b.bottom), (16.0, 25.0));
}

/// Kills: drawing/placing the town rope by its sprite origin instead of its
/// mask-relative box. Sprite 889 is 7x32 with origin (3,16); its room instances
/// start at y=228 so the visual rope reaches the platform at y=216..228. The
/// raw mask box starts at y=229, leaving a one-pixel gap: the player can climb
/// up the rope but `place_meeting(x,y,rope)` turns false before their feet
/// reach the platform, so they slide back down. This asserts the real city
/// rope's top edge overlaps the platform it is attached to.
#[test]
fn the_real_town_rope_reaches_its_platform() {
    let path = gmdata::fixtures::executable().expect("G1: set MONKEYSTORY_EXE");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("the game");
    let slot = game
        .rooms
        .iter()
        .position(|r| {
            r.as_ref()
                .map(|r| r.name == "MonkeyCageCity")
                .unwrap_or(false)
        })
        .expect("MonkeyCageCity");
    let room = game.rooms[slot].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("a world");
    world.current_room = Some(slot as i32);
    mkboot::start(&mut world, room).expect("start");
    let rope_top = world
        .live()
        .filter(|i| world.objects[i.object].name == "rope")
        .filter_map(|i| world.bbox_of(i.id))
        .map(|b| b.top)
        .fold(f64::INFINITY, f64::min);
    let platform = world
        .live()
        .filter(|i| world.objects[i.object].name == "NotSolidjump")
        .filter_map(|i| world.bbox_of(i.id))
        .find(|b| b.left <= 1559.0 && b.right >= 1554.0)
        .expect("the rope's platform");
    assert!(
        rope_top <= platform.bottom,
        "rope top {rope_top} ends below platform bottom {}; \
         the climbable strip must reach the ledge",
        platform.bottom
    );
}

/// Projectiles keep the exact create position too. The old enemy-only
/// settlement was narrowed to exempt a Banana created at `Monkey.y + 9`, but
/// the runner has no spawn settlement at all, so no moving spawn may be
/// shifted out of a solid.
#[test]
fn a_projectile_spawn_is_not_lifted_out_of_the_platform() {
    let mut w = World::default();
    let mut banana = obj("Banana", 0, -1);
    banana.solid = false;
    let mut platform = obj("Wall", 0, -1);
    platform.solid = true;
    w.objects.push(banana);
    w.objects.push(platform);
    w.sprites.insert(0, sprite(8.0, 8.0, 0.0, 0.0));
    let a = w.create(0);
    let b = w.create(1);
    for (id, x, y) in [(a, 0.0, 0.0), (b, 0.0, 6.0)] {
        let mut inst = w.get(id).unwrap();
        inst.x = x;
        inst.y = y;
        inst.xprevious = x;
        inst.yprevious = y;
    }
    w.get(a).unwrap().hspeed = 5.0;
    let (x0, y0) = {
        let g = w.get(a).unwrap();
        (g.x, g.y)
    };
    w.settle_spawned_actor(a);
    let (ax, ay) = {
        let g = w.get(a).unwrap();
        (g.x, g.y)
    };
    assert_eq!((ax, ay), (x0, y0));
}

/// `collides_at`/`place_meeting` now read the per-frame id->box cache.
/// Warming that cache (as the collision phase does) must not change any
/// probe's answer compared with the freshly computed boxes.
#[test]
fn collision_probes_agree_before_and_after_warming_the_box_cache() {
    let mut w = World::default();
    w.objects.push(obj("solid", 0, -1));
    w.sprites.insert(0, sprite(16.0, 16.0, 8.0, 8.0));
    let player = w.create(0);
    w.get(player).unwrap().x = 8.0;
    w.get(player).unwrap().y = 8.0;
    let block = w.create(0);
    w.get(block).unwrap().x = 16.0;
    w.get(block).unwrap().y = 8.0;
    w.get(block).unwrap().solid = true;

    let probes = [
        (7.0, 8.0),
        (8.0, 8.0),
        (15.0, 8.0),
        (16.0, 8.0),
        (24.0, 8.0),
    ];
    let sample = |w: &World| -> Vec<(bool, bool)> {
        probes
            .iter()
            .map(|&(x, y)| {
                (
                    w.place_free_at(player, x, y),
                    w.place_empty_at(player, x, y),
                )
            })
            .collect()
    };
    let cold = sample(&w);
    let _ = w.boxes(); // populate the id -> box map
    let warm = sample(&w);
    assert_eq!(
        cold, warm,
        "the cached boxes must be the freshly computed ones"
    );
    w.invalidate_boxes();
    assert_eq!(cold, sample(&w), "invalidating restores the same answers");
}
