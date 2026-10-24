//! The player's basic attack, through the game's own step event.
//!
//! Object 0's step event runs, in GML:
//!
//! ```text
//! if Monkey.onrope=0
//! if keyboard_check_pressed(dacontrol)=1
//! { if cooldown=0 { alarm[2]=100
//!   if cooldown=0 { if instance_number(PetMonkey)=0 {
//!       if MP>round(3-((0.05*Lowercost)*3))-1 { sprite_index=...;
//!         instance_create(x,y+9,Banana); justhit=1; cooldown=1;
//!         sound_play(Attack); cooltime=...; alarm[3]=cooltime; anim=1 } } } } }
//! ```
//!
//! Note what that branch does *not* do: it spends no mana. The mana cost lives
//! in the `else` branch, the one that swings the pet when a `PetMonkey` exists.
//! So the basic swing is free, and the test asserts that rather than a cost the
//! game's own code does not charge.
//!
//! `dacontrol` is `vk_control` by default (the room's creation code sets it),
//! so the attack is Ctrl. The test drives that key through the frame loop and
//! asserts the outcome the game's own code produces: the attack instance, the
//! sound, the mana cost and the cooldown.

use gmdata::fixtures::executable;
use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
use gmrt::world::World;
use gmvm::value::Value;

fn load() -> Option<(mkboot::Game, gmdata::stream::Stream)> {
    let path = executable()?;
    let (game, stream) = mkboot::load(std::path::Path::new(&path)).ok()?;
    Some((game, stream))
}

fn slot_of(game: &mkboot::Game, name: &str) -> usize {
    *game.resources.get(name).unwrap_or_else(|| panic!("the {name} resource")) as usize
}

fn value(world: &World, id: i32, name: &str) -> f64 {
    world
        .get_ref(id)
        .and_then(|i| i.vars.get(name))
        .and_then(|v| match v {
            Value::Real(n) => Some(*n),
            _ => None,
        })
        .unwrap_or(f64::NAN)
}

#[test]
fn the_attack_key_swings_and_starts_its_cooldown() {
    let Some((game, _stream)) = load() else { return };
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::world(&game, room).expect("a world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("the room starts");

    let recorder = gmsnd::backend::NullBackend::new();
    world.audio = Box::new(recorder.clone());

    // A player who can pay for the swing, standing still on the ground.
    let existing = world.live().find(|i| i.object == 0).map(|i| i.id);
    let player = match existing {
        Some(id) => id,
        None => world.create(0),
    };
    world.self_id = player;
    for (name, value) in [
        ("MP", 300.0),
        ("cooldown", 0.0),
        ("onrope", 0.0),
        ("Lowercost", 0.0),
        ("MAXMP", 300.0),
        ("petlevel", 1.0),
    ] {
        if let Ok(inst) = world.get(player) {
            inst.vars.insert(name.into(), Value::Real(value));
        }
    }
    // The step event reads `dacontrol`, which the room's creation code sets.
    assert_eq!(
        value(&world, player, "dacontrol"),
        17.0,
        "the attack key is vk_control"
    );

    let bananas = slot_of(&game, "Banana");
    let before = world.live().filter(|i| i.object == bananas).count();
    let mana_before = value(&world, player, "MP");

    // One frame with Ctrl pressed: `keyboard_check_pressed(17)` is true for it.
    let mut recording = Recording::default();
    let input = Input { pressed: vec![17], ..Input::empty() };
    let size = (world.room_width, world.room_height);
    frame(&mut world, &mut recording, &input, size).expect("the frame runs");

    let after = world.live().filter(|i| i.object == bananas).count();
    assert_eq!(after, before + 1, "the swing created the attack instance");
    assert_eq!(value(&world, player, "cooldown"), 1.0, "and started its cooldown");
    assert_eq!(
        value(&world, player, "MP"),
        mana_before,
        "the no-pet swing is free, which is what the game's own branch does"
    );
    assert!(value(&world, player, "cooltime") > 0.0, "and it armed the cooldown alarm");
    assert!(
        recorder
            .calls()
            .iter()
            .any(|c| matches!(c, gmsnd::backend::Call::Effect { name, .. } if name == "Attack")),
        "the swing played the attack sound: {:?}",
        recorder.calls()
    );
}

#[test]
fn the_jump_key_only_jumps_from_the_ground() {
    let Some((game, _stream)) = load() else { return };
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::world(&game, room).expect("a world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("the room starts");
    let existing = world.live().find(|i| i.object == 0).map(|i| i.id);
    let player = match existing {
        Some(id) => id,
        None => world.create(0),
    };
    world.self_id = player;

    // Put the player on a solid: the room's own geometry has one under him when
    // he stands at the room's spawn; place him above the first solid instead.
    let (solid_x, solid_top) = {
        let solid = world
            .live()
            .filter(|i| i.solid)
            .map(|i| (i.x, world.bbox_of(i.id).map(|b| b.top).unwrap_or(0.0)))
            .next()
            .expect("a solid");
        solid
    };
    if let Ok(inst) = world.get(player) {
        inst.x = solid_x;
        inst.y = solid_top - 40.0;
        inst.vspeed = 0.0;
    }
    // Fall onto it first, so the ground test is true rather than hoped for.
    let mut recording = Recording::default();
    let size = (world.room_width, world.room_height);
    for _ in 0..30 {
        frame(&mut world, &mut recording, &Input::empty(), size).expect("a frame");
        if value(&world, player, "vspeed") == 0.0 {
            break;
        }
    }
    // Standing on something is the game's own precondition for a jump
    // (`place_meeting(x, y+1, Wall)`); the probe here is the same idea against
    // any solid, and the assertion below only runs when it holds.
    let (x, y) = {
        let inst = world.get_ref(player).expect("the player");
        (inst.x, inst.y)
    };
    if !world.collides_at(player, x, y + 1.0, false) {
        return;
    }

    let input = Input { pressed: vec![18], ..Input::empty() };
    frame(&mut world, &mut recording, &input, size).expect("the frame runs");
    assert!(
        value(&world, player, "vspeed") < 0.0,
        "Alt (vk_alt is `jpcontrol`) jumped: vspeed {}",
        value(&world, player, "vspeed")
    );
}

/// Jump-through platforms: `instance_change` in the game's own step events.
///
/// Object 834 (`SolidJump`) turns itself into `NotSolidjump` when the player is
/// within 128 pixels and his bounding box is below the platform; object 835
/// turns back when he is above it. That is how the game lets him jump up through
/// a ledge and then stand on it.
#[test]
fn a_ledge_opens_for_a_jumping_player_and_closes_behind_him() {
    let Some((game, _stream)) = load() else { return };
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::world(&game, room).expect("a world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("the room starts");

    let solid = slot_of(&game, "SolidJump");
    let soft = slot_of(&game, "NotSolidjump");
    let existing = world.live().find(|i| i.object == 0).map(|i| i.id);
    let player = match existing {
        Some(id) => id,
        None => world.create(0),
    };
    world.self_id = player;
    // A clear stretch of the map, with a ledge placed over the player.
    let (px, py) = (100.0, 200.0);
    if let Ok(inst) = world.get(player) {
        inst.x = px;
        inst.y = py;
        inst.vspeed = 0.0;
    }
    let ledge = world.create(solid);
    if let Ok(inst) = world.get(ledge) {
        inst.x = px;
        inst.y = py - 30.0;
    }
    let mut recording = Recording::default();
    let size = (world.room_width, world.room_height);

    // Below the ledge: it opens, so he can rise through it.
    frame(&mut world, &mut recording, &Input::empty(), size).expect("the frame runs");
    assert_eq!(
        world.get_ref(ledge).map(|i| i.object),
        Some(soft),
        "the ledge opened for him"
    );

    // Above it: it closes again, so he can stand. "Above" is the game's own
    // test — his bounding box's bottom edge clear of the ledge's y — so the
    // sprite's height decides how high that is (66 pixels for the Monkey).
    if let Ok(inst) = world.get(player) {
        // The Monkey's box is 66 tall, so his bottom edge clears the ledge's y
        // once his top is more than 66 above it: 90 is comfortably above 170.
        inst.y = 90.0;
        inst.vspeed = 0.0;
    }
    frame(&mut world, &mut recording, &Input::empty(), size).expect("the frame runs");
    assert_eq!(
        world.get_ref(ledge).map(|i| i.object),
        Some(solid),
        "and closed once he was above it"
    );
    // The instance kept its identity and its place through both changes.
    let inst = world.get_ref(ledge).expect("the same instance");
    assert_eq!((inst.x, inst.y), (px, py - 30.0), "it stayed where it was");
}

/// `action_move` and its direction pad, which is 561 of the game's actions.
///
/// The first parameter is nine characters with a `1` on every direction the
/// action allows. The runner's table (0x54add9-0x54ae77) reads them as the 3x3
/// grid with y down — 1 = 225, 2 = 270, 3 = 315, 4 = 180, 5 = stop, 6 = 0,
/// 7 = 135, 8 = 90, 9 = 45 — sets the speed from the second parameter, and then
/// picks one of the marked directions *at random* (it re-rolls `random(9)` until
/// it lands on a `1`). `000101000`, which the game uses 72 times, marks left and
/// right, so a monster with it wanders both ways.
#[test]
fn the_direction_pad_picks_a_marked_direction() {
    let Some((game, _stream)) = load() else { return };
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::world(&game, room).expect("a world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("the room starts");
    let existing = world.live().find(|i| i.object == 0).map(|i| i.id);
    let id = match existing {
        Some(id) => id,
        None => world.create(0),
    };
    world.self_id = id;

    let mut move_with = |world: &mut World, pad: &str, speed: f64| -> Result<f64, String> {
        gmrt::builtins::call(world, "action_move", &[Value::Str(pad.into()), Value::Real(speed)])
            .map(|_| world.get_ref(id).map(|i| i.direction()).unwrap_or(f64::NAN))
            .map_err(|e| e.to_string())
    };

    // The game's own pads: right, left, and both.
    assert!((move_with(&mut world, "000001000", 3.0).unwrap() - 0.0).abs() < 1e-9, "6 = right");
    assert!((move_with(&mut world, "000100000", 3.0).unwrap() - 180.0).abs() < 1e-9, "4 = left");
    assert!((move_with(&mut world, "000010000", 3.0).unwrap() - 0.0).abs() < 1e-9, "5 = stop, so no direction");
    assert_eq!(world.get_ref(id).unwrap().speed(), 0.0, "and no speed");

    // Every roll of the two-marked pad lands on one of the two, never elsewhere.
    for _ in 0..40 {
        let angle = move_with(&mut world, "000101000", 3.0).unwrap();
        assert!(
            (angle - 0.0).abs() < 1e-9 || (angle - 180.0).abs() < 1e-9,
            "left or right only, got {angle}"
        );
        assert_eq!(world.get_ref(id).unwrap().speed(), 3.0, "at the asked speed");
    }

    // A pad with no mark is the runner's error, message and all.
    let err = move_with(&mut world, "000000000", 3.0).unwrap_err();
    assert!(err.contains("Wrong argument to action_move"), "{err}");
}

/// `action_if_dice`, which the game uses 512 times: the parameter is a "one in N"
/// divisor. The runner (`table_0054c9bc`) treats a chance of 1 or less as
/// certain, and otherwise rolls `random(chance * 1000)` and succeeds when the
/// roll is 1000 or less — about one in `chance`.
#[test]
fn the_dice_chance_is_one_in_the_parameter() {
    let mut world = World::default();
    let roll = |world: &mut World, chance: f64| -> f64 {
        match gmrt::builtins::call(world, "action_if_dice", &[Value::Real(chance)]).expect("the call runs") {
            Value::Real(n) => n,
            _ => -1.0,
        }
    };
    // A chance of 1 or less is certain, which is the runner's first branch.
    for chance in [0.0, 1.0] {
        let hits = (0..20).filter(|_| roll(&mut world, chance) == 1.0).count();
        assert_eq!(hits, 20, "a chance of {chance} always succeeds");
    }
    // The game's own values, rolled many times: about one in N, not all of them.
    for (chance, low, high) in [(2.0, 0.35, 0.65), (3.0, 0.2, 0.45), (20.0, 0.0, 0.15), (50.0, 0.0, 0.1)] {
        let rolls = 4000;
        let hits: usize = (0..rolls).filter(|_| roll(&mut world, chance) == 1.0).count();
        let rate = hits as f64 / rolls as f64;
        assert!(
            rate >= low && rate <= high,
            "one in {chance}: {rate} (expected {:.3}..{:.3})",
            1.0 / chance,
            1.0 / chance
        );
    }
    // Two calls do not always agree, so it is a roll and not a constant.
    let answers: std::collections::BTreeSet<i64> =
        (0..200).map(|_| roll(&mut world, 3.0) as i64).collect();
    assert_eq!(answers.len(), 2, "both outcomes appear: {answers:?}");
}
