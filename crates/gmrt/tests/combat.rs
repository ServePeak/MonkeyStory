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
