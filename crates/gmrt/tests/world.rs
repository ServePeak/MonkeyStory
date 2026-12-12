//! Task 2: the world, ids and the GML host.

use gmrt::world::{ObjectDef, SpriteInfo, World};
use gmvm::error::Error;
use gmvm::host::{Host, Who};
use gmvm::value::Value;

fn r(v: f64) -> Value {
    Value::Real(v)
}

fn object(name: &str, parent: i32) -> ObjectDef {
    ObjectDef {
        name: name.into(),
        parent,
        sprite: -1,
        mask: -1,
        depth: 0.0,
        solid: false,
        visible: true,
        persistent: false,
        events: vec![].into(),
    }
}

fn world() -> World {
    let mut w = World::default();
    w.objects.push(object("Monkey", -1));
    w.objects.push(object("BabyMonkey", 0));
    w.objects.push(object("Slime", -1));
    w
}

#[test]
fn ids_are_unique_and_start_at_100001() {
    // The runner's counter starts at 100000 and pre-increments
    // (FUN_004aed84), so the first id is 100001.
    let mut w = world();
    let a = w.create(0);
    let b = w.create(0);
    assert_eq!(a, 100_001);
    assert_eq!(b, 100_002);
    w.destroy(a);
    let c = w.create(0);
    assert_eq!(c, 100_003, "the runner never reuses an id");
    assert_eq!(w.count(), 2);
}

#[test]
fn a_gml_assignment_to_x_invalidates_the_collision_cache() {
    let mut w = world();
    w.sprites.insert(
        0,
        SpriteInfo {
            width: 10.0,
            height: 10.0,
            ..Default::default()
        },
    );
    w.objects[0].sprite = 0;
    let id = w.create(0);
    w.self_id = id;
    assert_eq!(
        w.boxes()[0].1.left,
        0.0,
        "the cache starts at the spawn position"
    );
    w.instance_set(Who::Self_, "x", None, r(50.0)).unwrap();
    assert_eq!(
        w.boxes()[0].1.left,
        50.0,
        "the assignment must drop the cached box, not reuse the old one"
    );
}

#[test]
fn a_destroyed_instance_leaves_the_lists() {
    let mut w = world();
    let a = w.create(0);
    let b = w.create(2);
    w.destroy(a);
    assert!(matches!(w.get(a), Err(Error::Message(_))));
    assert_eq!(w.live().count(), 1);
    assert_eq!(w.of_object(0), Vec::<i32>::new());
    assert_eq!(w.of_object(2), vec![b]);
}

#[test]
fn the_host_reads_and_writes_instance_fields() {
    let mut w = world();
    let id = w.create(0);
    w.self_id = id;
    w.instance_set(Who::Self_, "x", None, r(42.0)).unwrap();
    assert_eq!(
        w.instance_get(Who::Self_, "x", None).unwrap(),
        Some(r(42.0))
    );
    assert_eq!(
        w.instance_get(Who::Self_, "id", None).unwrap(),
        Some(r(100_001.0))
    );
    assert_eq!(
        w.instance_get(Who::Self_, "object_index", None).unwrap(),
        Some(r(0.0))
    );
}

#[test]
fn a_user_variable_reads_zero_until_written() {
    let mut w = world();
    let id = w.create(0);
    w.self_id = id;
    assert_eq!(
        w.instance_get(Who::Self_, "hp", None).unwrap(),
        Some(r(0.0))
    );
    w.instance_set(Who::Self_, "hp", None, r(5.0)).unwrap();
    assert_eq!(
        w.instance_get(Who::Self_, "hp", None).unwrap(),
        Some(r(5.0))
    );
}

#[test]
fn room_code_globals_persist_between_runs() {
    let mut w = world();
    w.run_code("foo = 5;").expect("the first room code runs");
    w.run_code("seen = foo + 1;")
        .expect("the next room code runs");
    assert_eq!(w.globals.get("seen"), Some(&Value::Real(6.0)));
}

#[test]
fn room_is_readable_globally_and_assigning_it_warps() {
    let mut w = world();
    w.current_room = Some(5);
    w.run_code("seen = room;").expect("the read runs");
    assert_eq!(w.globals.get("seen"), Some(&Value::Real(5.0)));
    w.run_code("room = 7;").expect("the assignment runs");
    assert_eq!(w.room_change, Some(7));
}

#[test]
fn explicit_global_variables_live_on_the_world_not_the_caller() {
    let mut w = world();
    let first = w.create(0);
    w.self_id = first;
    w.run_instance_code("global.hprand = 7;")
        .expect("the write runs");
    assert_eq!(
        w.instance_get(Who::Global, "hprand", None).unwrap(),
        Some(r(7.0))
    );

    // A later event on a different instance must see the same global.
    let second = w.create(0);
    w.self_id = second;
    w.run_instance_code("seen = global.hprand + 1;")
        .expect("the read runs");
    assert_eq!(
        w.get(second).unwrap().vars.get("seen"),
        Some(&r(8.0)),
        "the second instance reads the first instance's global"
    );
    assert!(
        !w.get(second).unwrap().vars.contains_key("hprand"),
        "global.hprand must not be stored as an instance variable"
    );
}

#[test]
fn alarms_are_reachable_by_subscript() {
    let mut w = world();
    let id = w.create(0);
    w.self_id = id;
    w.instance_set(Who::Self_, "alarm", Some(3), r(7.0))
        .unwrap();
    assert_eq!(
        w.instance_get(Who::Self_, "alarm", Some(3)).unwrap(),
        Some(r(7.0))
    );
    assert_eq!(
        w.instance_get(Who::Self_, "alarm", Some(12)).unwrap(),
        None,
        "out of range"
    );
}

#[test]
fn with_an_object_selects_descendants_too() {
    let mut w = world();
    let m = w.create(0);
    let baby = w.create(1);
    let s = w.create(2);
    assert_eq!(
        w.of_object(0),
        vec![m, baby],
        "a child instance answers for its parent"
    );
    assert_eq!(w.of_object(2), vec![s]);
}

#[test]
fn with_accepts_the_special_object_selectors() {
    let mut w = world();
    let a = w.create(0);
    let b = w.create(2);
    let c = w.create(1);
    w.self_id = a;
    w.other_id = b;
    assert_eq!(w.select(&r(-3.0)).unwrap(), vec![a, b, c], "all");
    assert_eq!(w.select(&r(-1.0)).unwrap(), vec![a], "self");
    assert_eq!(w.select(&r(-2.0)).unwrap(), vec![b], "other");
    assert_eq!(w.select(&r(-4.0)).unwrap(), Vec::<i32>::new(), "noone");
    assert_eq!(
        w.select(&r(c as f64)).unwrap(),
        vec![c],
        "a concrete instance id"
    );
}

#[test]
fn with_can_be_entered_and_left() {
    let mut w = world();
    let a = w.create(0);
    let b = w.create(2);
    w.self_id = a;
    w.enter_instance(b);
    assert_eq!(w.self_id, b);
    assert_eq!(w.other_id, a);
    w.leave_instance();
    assert_eq!(w.self_id, a);
}

#[test]
fn object_accessors_read_the_first_instance() {
    let mut w = world();
    let id = w.create(0);
    w.get(id).unwrap().x = 7.0;
    assert_eq!(w.object_get("Monkey", "x", None).unwrap(), r(7.0));
    assert!(w.object_get("NoSuchObject", "x", None).is_err());
}

/// The bounding-box variables. The game reads them (`Monkey.bbox_bottom` is what
/// decides whether a jump-through ledge opens), and GameMaker's edges are
/// inclusive: right and bottom are the last pixel inside, not one past it.
#[test]
fn the_bounding_box_variables_are_computed_from_position_and_sprite() {
    let mut w = world();
    w.sprites.insert(
        5,
        gmrt::world::SpriteInfo {
            width: 30.0,
            height: 40.0,
            xorigin: 10.0,
            yorigin: 12.0,
            ..Default::default()
        },
    );
    w.objects[0].sprite = 5;
    let id = w.create(0);
    if let Ok(mut inst) = w.get(id) {
        inst.x = 100.0;
        inst.y = 200.0;
    }
    w.self_id = id;
    assert_eq!(
        w.instance_get(Who::Self_, "bbox_left", None).unwrap(),
        Some(r(90.0)),
        "x - xorigin"
    );
    assert_eq!(
        w.instance_get(Who::Self_, "bbox_top", None).unwrap(),
        Some(r(188.0)),
        "y - yorigin"
    );
    assert_eq!(
        w.instance_get(Who::Self_, "bbox_right", None).unwrap(),
        Some(r(119.0)),
        "the last pixel inside: left + width - 1"
    );
    assert_eq!(
        w.instance_get(Who::Self_, "bbox_bottom", None).unwrap(),
        Some(r(227.0)),
        "the last pixel inside: top + height - 1"
    );
    // The same variables through an object's name, which is how the game reads
    // another instance's box.
    assert_eq!(
        w.object_get("Monkey", "bbox_bottom", None).unwrap(),
        r(227.0)
    );
    // A child object reads its own instance's box, not the parent's first.
    let baby = w.create(1);
    if let Ok(mut inst) = w.get(baby) {
        inst.x = 10.0;
        inst.y = 20.0;
    }
    assert_eq!(
        w.object_get("BabyMonkey", "bbox_bottom", None).unwrap(),
        r(47.0),
        "20 - 12 + 40 - 1"
    );
    // The broad-phase box rounds each edge with the runner's x87
    // round-to-nearest-even: 10.5 rounds to 10, not 11.
    w.self_id = id;
    if let Ok(mut inst) = w.get(id) {
        inst.x = 10.5;
        inst.y = 10.5;
    }
    assert_eq!(
        w.instance_get(Who::Self_, "bbox_left", None).unwrap(),
        Some(r(0.0)),
        "10.5 - 10 = 0.5 rounds to even 0"
    );
    assert_eq!(
        w.instance_get(Who::Self_, "bbox_top", None).unwrap(),
        Some(r(-2.0)),
        "10.5 - 12 = -1.5 rounds to even -2"
    );
    // A sprite-less instance has no box, and the variables read 0.
    let bare = w.create(2);
    w.self_id = bare;
    assert_eq!(
        w.instance_get(Who::Self_, "bbox_bottom", None).unwrap(),
        Some(r(0.0))
    );
}

/// `sprite_width` and `sprite_height` are the sprite's own size, not the scaled
/// bounding box: the game's monsters read them (`basemonster` does, in a
/// collision event).
#[test]
fn sprite_size_variables_report_the_sprites_own_size() {
    let mut w = world();
    w.sprites.insert(
        5,
        gmrt::world::SpriteInfo {
            width: 30.0,
            height: 40.0,
            xorigin: 10.0,
            yorigin: 12.0,
            ..Default::default()
        },
    );
    w.objects[0].sprite = 5;
    let id = w.create(0);
    w.self_id = id;
    if let Ok(mut inst) = w.get(id) {
        inst.image_xscale = 2.0;
        inst.image_yscale = 3.0;
    }
    assert_eq!(
        w.instance_get(Who::Self_, "sprite_width", None).unwrap(),
        Some(r(30.0))
    );
    assert_eq!(
        w.instance_get(Who::Self_, "sprite_height", None).unwrap(),
        Some(r(40.0))
    );
    // The box does scale, which is what keeps the two apart: at x = 0 the left
    // edge is -10*2 and the right is that plus 30*2, less one for the inclusive
    // edge.
    assert_eq!(
        w.instance_get(Who::Self_, "bbox_right", None).unwrap(),
        Some(r(39.0)),
        "-20 + 60 - 1"
    );
}

/// A parameter the editor wrote as a resource reference: `mp recov.x`, where the
/// object's own name has a space in it. The game has such objects, and the
/// runtime resolves the text by name instead of compiling it.
#[test]
fn a_resource_reference_names_an_instance_by_its_object() {
    let mut w = world();
    w.objects.push(object("mp recov", -1));
    let id = w.create(3);
    if let Ok(mut inst) = w.get(id) {
        inst.x = 321.0;
        inst.y = 654.0;
        inst.vars.insert("shown".into(), Value::Real(7.0));
    }
    assert_eq!(w.resource_reference("mp recov.x"), Some(r(321.0)));
    assert_eq!(w.resource_reference("mp recov.y"), Some(r(654.0)));
    assert_eq!(w.resource_reference("mp recov.shown"), Some(r(7.0)));
    // An object with no instance reads 0, and a name that is not an object is
    // not a reference at all.
    assert_eq!(w.resource_reference("nothing here.x"), None);
    assert_eq!(w.resource_reference("mp recov"), None, "no field");
}

/// Arrays, which the game's inventory scripts lean on (`Monkey.slot[1] = ...`,
/// 22 uses each in `slotscr`, `slotmove` and `slotre`).
///
/// GameMaker keeps them in the same variable map as scalars, with the index in
/// the name; two indices encode `row * 32000 + col`. The test drives them the
/// way the game does — through the interpreter, reading back through the
/// instance — because the point is the whole path, not the map.
#[test]
fn arrays_round_trip_through_the_interpreter() {
    let mut w = world();
    let id = w.create(0);
    w.self_id = id;
    w.run_instance_code("slot[1] = 5")
        .expect("writing an array element");
    w.run_instance_code("slot[2] = slot[1] + 1")
        .expect("reading one back");
    w.run_instance_code("Monkey.slot[3] = slot[2] * 2")
        .expect("and through an object");
    w.run_instance_code("grid[2][3] = 11")
        .expect("a second index");
    w.run_instance_code("x = slot[1]")
        .expect("a read into a built-in field");
    w.run_instance_code("y = grid[2][3]")
        .expect("and a two-index read");

    let inst = w.get_ref(id).expect("the instance");
    assert_eq!(inst.vars.get("slot[1]"), Some(&r(5.0)), "the first element");
    assert_eq!(inst.vars.get("slot[2]"), Some(&r(6.0)), "the second");
    assert_eq!(
        inst.vars.get("slot[3]"),
        Some(&r(12.0)),
        "and the one written by object"
    );
    // A two-index element is row * 32000 + col, which is how the runner encodes
    // it, so it lands under that name.
    assert_eq!(
        inst.vars.get(&format!("grid[{}]", 2 * 32000 + 3)),
        Some(&r(11.0)),
        "the grid cell"
    );
    assert_eq!(inst.x, 5.0, "the read reached a built-in field");
    assert_eq!(inst.y, 11.0, "and so did the two-index read");
}

/// `sprite_index` is the instance's own variable, and the draw follows it.
///
/// GameMaker gives a new instance its object's sprite as `sprite_index` — -1 when
/// the object has none, even if a parent does — and the game sets it constantly:
/// every facing, every attack, every animation frame. The port only ever wrote it
/// from `action_sprite_set`, so a fresh read was 0 and the *draw* went straight to
/// the object chain, which ignored what the game had set.
#[test]
fn sprite_index_starts_from_the_object_and_drives_the_draw() {
    let mut w = world();
    w.sprites.insert(
        5,
        gmrt::world::SpriteInfo {
            width: 30.0,
            height: 40.0,
            ..Default::default()
        },
    );
    w.sprites.insert(
        9,
        gmrt::world::SpriteInfo {
            width: 10.0,
            height: 10.0,
            ..Default::default()
        },
    );
    w.objects[0].sprite = 5;
    w.objects[1].sprite = -1; // a child that inherits the parent's sprite
    let id = w.create(0);
    w.self_id = id;
    assert_eq!(
        w.instance_get(Who::Self_, "sprite_index", None).unwrap(),
        Some(r(5.0)),
        "the object's sprite"
    );
    assert_eq!(
        w.sprite_of(w.get_ref(id).unwrap()),
        5,
        "and that is what is drawn"
    );

    // Setting it changes the variable and the drawing.
    if let Ok(mut inst) = w.get(id) {
        inst.sprite_index = 9;
    }
    assert_eq!(
        w.instance_get(Who::Self_, "sprite_index", None).unwrap(),
        Some(r(9.0))
    );
    assert_eq!(
        w.sprite_of(w.get_ref(id).unwrap()),
        9,
        "the draw follows the variable"
    );
    assert_eq!(
        w.instance_get(Who::Self_, "sprite_width", None).unwrap(),
        Some(r(10.0)),
        "and so does the size"
    );

    // A child object with no sprite of its own reads -1 but draws the parent's.
    let child = w.create(1);
    w.self_id = child;
    assert_eq!(
        w.instance_get(Who::Self_, "sprite_index", None).unwrap(),
        Some(r(-1.0)),
        "its own value is -1"
    );
    assert_eq!(
        w.sprite_of(w.get_ref(child).unwrap()),
        5,
        "but the chain still draws the parent's sprite"
    );
    w.sprites.get_mut(&5).unwrap().frames = 3;
    assert_eq!(
        w.sprite_frame_count(child),
        3.0,
        "and its animation counts the parent sprite's frames"
    );
}

/// `xstart`/`ystart` are readable, and `action_move_start` is what returns to
/// them.
#[test]
fn start_position_variables_are_readable() {
    let mut w = world();
    let id = w.create(0);
    w.self_id = id;
    if let Ok(mut inst) = w.get(id) {
        inst.x = 12.0;
        inst.y = 34.0;
        inst.xstart = 12.0;
        inst.ystart = 34.0;
    }
    assert_eq!(
        w.instance_get(Who::Self_, "xstart", None).unwrap(),
        Some(r(12.0))
    );
    assert_eq!(
        w.instance_get(Who::Self_, "ystart", None).unwrap(),
        Some(r(34.0))
    );
    assert_eq!(
        w.object_get("Monkey", "xstart", None).unwrap(),
        r(12.0),
        "and through an object"
    );
}

#[test]
fn mouse_hit_testing_uses_the_mask_not_just_the_bbox() {
    use gmrt::world::{MaskData, SpriteInfo};
    let mut w = World::default();
    let mut obj = object("button", -1);
    obj.sprite = 0;
    w.objects.push(obj);
    // A 4x4 box whose precise mask is only the left column.
    let mut pixels = vec![0u8; 16];
    for y in 0..4 {
        pixels[y * 4] = 1;
    }
    w.sprites.insert(
        0,
        SpriteInfo {
            width: 4.0,
            height: 4.0,
            xorigin: 0.0,
            yorigin: 0.0,
            masks: vec![MaskData {
                width: 4,
                height: 4,
                left: 0.0,
                top: 0.0,
                right: 3.0,
                bottom: 3.0,
                pixels: pixels.into(),
            }],
            frames: 1,
        },
    );
    let id = w.create(0);
    w.get(id).unwrap().x = 10.0;
    w.get(id).unwrap().y = 10.0;
    w.invalidate_boxes();
    // Inside the bbox but in the transparent right side: not a hit.
    assert!(
        !w.instances_at(13.0, 12.0).contains(&id),
        "bbox-only hit test"
    );
    // Inside the opaque left column: a hit.
    assert!(w.instances_at(10.0, 12.0).contains(&id), "mask hit");
}

#[test]
fn carried_persistent_instances_keep_the_id_counter_ahead() {
    let mut w = world();
    let old = w.create(0);
    w.get(old).unwrap().persistent = true;
    let carried = w.take_persistent();
    let mut next = world();
    assert_eq!(next.next_id, 100_001, "a fresh world starts at the base id");
    next.restore_persistent(carried);
    let newborn = next.create(0);
    assert!(
        newborn > old,
        "newborn id {newborn} must not collide with carried {old}"
    );
    assert_eq!(next.get_ref(old).map(|i| i.id), Some(old));
    assert_eq!(next.get_ref(newborn).map(|i| i.id), Some(newborn));
}

/// The runner clamps every view index outside 0..7 to view 0. `view_angle` is
/// a double at CView+0x28, initialised to zero by the room loader; it is in the
/// runner's variable table even though this game never reads it.
#[test]
fn view_accessors_clamp_to_view_zero_and_expose_angle() {
    use gmrt::view::View;
    let mut w = world();
    w.views.enabled = true;
    w.views.list = vec![View {
        visible: true,
        xview: 0,
        yview: 0,
        wview: 640,
        hview: 550,
        xport: 0,
        yport: 0,
        wport: 640,
        hport: 550,
        angle: 0.0,
        hborder: 200,
        vborder: 200,
        hspeed: -1,
        vspeed: -1,
        object: 0,
    }];
    w.instance_set(Who::Self_, "view_xview", Some(9), r(42.0))
        .unwrap();
    assert_eq!(
        w.views.list[0].xview, 42,
        "an out-of-range setter writes view 0"
    );
    assert_eq!(
        w.instance_get(Who::Self_, "view_xview", Some(9)).unwrap(),
        Some(r(42.0)),
        "an out-of-range getter reads view 0"
    );
    w.instance_set(Who::Self_, "view_angle", Some(9), r(12.5))
        .unwrap();
    assert_eq!(
        w.views.list[0].angle, 12.5,
        "view_angle is a writable double"
    );
    assert_eq!(
        w.instance_get(Who::Self_, "view_angle", Some(0)).unwrap(),
        Some(r(12.5)),
        "and reads back"
    );
}

/// Kills: the default save/audio directory being the system temp directory.
/// A save the player made has to survive a relaunch; macOS and cleanup tools
/// empty temp, which made a save look like it never worked.
#[test]
fn saves_live_in_a_persistent_app_data_directory() {
    let w = World::default();
    let dir = w.audio_dir.to_string_lossy().to_lowercase();
    assert!(
        dir.contains("monkeystory")
            && !dir.starts_with(&std::env::temp_dir().to_string_lossy().to_lowercase()),
        "default data directory is app-owned, not temp: {}",
        w.audio_dir.display()
    );
}

/// Kills: looking only in the persistent Application Support directory. A
/// player who downloads `level40.sav` beside MonkeyStory.app expects Load to
/// see it; the search must include the executable's directory and the app
/// bundle's parent.
#[test]
fn a_save_beside_the_executable_is_found() {
    let exe = std::env::current_exe().expect("the test executable");
    let dir = exe.parent().expect("a directory").to_path_buf();
    let name = format!("monkeystory-near-exe-{}.sav", std::process::id());
    let path = dir.join(&name);
    std::fs::write(&path, b"probe").expect("write beside the test executable");
    let world = World::default();
    let found = world.find_data_file(&name);
    let _ = std::fs::remove_file(&path);
    assert_eq!(found.as_deref(), Some(path.as_path()));
}

/// Kills: appending `.sav` to the typed name. The runner's `file_exists`
/// (`table_00560498` -> `FUN_0040adc0`) is `GetFileAttributesA` on the string
/// exactly as typed; it never tries `<name>.sav`. The game's Load prompt is a
/// free-text field, and the runner answers whether that exact file exists.
#[test]
fn a_typed_name_does_not_gain_an_extension() {
    let dir = std::env::temp_dir().join(format!("monkeystory-ext-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("level40.sav");
    std::fs::write(&path, b"probe").expect("write");
    let mut world = World::default();
    world.audio_dir = dir.clone();
    assert_eq!(
        world.find_data_file("level40"),
        None,
        "the literal name is not there"
    );
    assert_eq!(
        world.find_data_file("level40.sav").as_deref(),
        Some(path.as_path()),
        "the literal name is, with its extension typed"
    );
    let _ = std::fs::remove_dir_all(dir);
}
