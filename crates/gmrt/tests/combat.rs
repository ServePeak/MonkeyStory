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
//! The key event itself only gates the swing on `MP`; the charge is a
//! `Set Variable` in the created `Banana`'s Create event, with its "applies
//! to" target set to Monkey (not self). The runner therefore takes the cost
//! off the player, while a port that ignored the target wrote it onto the
//! Banana and left the visible MP unchanged.
//!
//! `dacontrol` is `vk_control` by default (the room's creation code sets it),
//! so the attack is Ctrl. The test drives that key through the frame loop and
//! asserts the outcome the game's own code produces: the attack instance, the
//! sound, the mana charge and the cooldown. It uses the real starting pool
//! (30/30) so SCOREKEEP's `if MP > MAXMP` clamp cannot hide a missing charge.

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
    *game
        .resources
        .get(name)
        .unwrap_or_else(|| panic!("the {name} resource")) as usize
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
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("a world");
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
        // The character's real starting pool: at the maximum, so SCOREKEEP's
        // own `if MP > MAXMP` clamp cannot hide a missing charge.
        ("MP", 30.0),
        ("cooldown", 0.0),
        ("onrope", 0.0),
        ("Lowercost", 0.0),
        ("MAXMP", 30.0),
        ("petlevel", 1.0),
    ] {
        if let Ok(mut inst) = world.get(player) {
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
    let input = Input {
        pressed: vec![17],
        ..Input::empty()
    };
    let size = (world.room_width, world.room_height);
    frame(&mut world, &mut recording, &input, size).expect("the frame runs");

    let after = world.live().filter(|i| i.object == bananas).count();
    assert_eq!(after, before + 1, "the swing created the attack instance");
    // `instance_create(x,y+9,Banana)` is the data's spawn. The old spawn
    // settlement saw the banana's bbox overlap the platform under the player
    // and lifted it 35px, which is the reported "thrown above the head".
    let banana = world
        .live()
        .find(|i| i.object == bananas)
        .expect("the new Banana");
    let player_inst = world.get_ref(player).expect("the player");
    assert!(
        banana.y <= player_inst.y + 15.0,
        "banana spawned at y={} while the player is at y={}; it must stay at the front of the body",
        banana.y,
        player_inst.y
    );
    assert!(
        banana.y >= player_inst.y - 5.0,
        "banana spawned above the player's head at y={} (player y={})",
        banana.y,
        player_inst.y
    );
    assert_eq!(
        value(&world, player, "cooldown"),
        1.0,
        "and started its cooldown"
    );
    // The swing itself is gated, not charged (`if MP > round(3-...)-1`), but
    // the full cage runs the game's own MP upkeep through applies-to-Monkey
    // writes (`MP = MP + (-round(3-...))` in a created instance's create
    // event), which the runner also delivers. Before the applies-to fix the
    // upkeep landed on the wrong instance and MP looked frozen — the test
    // then pinned the bug. MP must move by exactly the upkeep the GML
    // computes here: Lowercost 0 → round(3) = 3.
    assert_eq!(
        value(&world, player, "MP"),
        mana_before - 3.0,
        "the swing is gated but the cage's own MP upkeep (round(3)) lands on the Monkey"
    );
    assert!(
        value(&world, player, "cooltime") > 0.0,
        "and it armed the cooldown alarm"
    );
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
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("a world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("the room starts");
    let existing = world.live().find(|i| i.object == 0).map(|i| i.id);
    let player = match existing {
        Some(id) => id,
        None => world.create(0),
    };
    world.self_id = player;

    // Put the player in the air above a solid and let him fall: the room's
    // own geometry has one under his spawn. He must land naturally (the
    // collision phase reverts a solid overlap and zeroes speed, so an
    // embedded start would cancel the jump the same frame it is set).
    let (solid_x, solid_top) = {
        let solid = world
            .live()
            .filter(|i| i.solid)
            .map(|i| (i.x, world.bbox_of(i.id).map(|b| b.top).unwrap_or(0.0)))
            .next()
            .expect("a solid");
        solid
    };
    if let Ok(mut inst) = world.get(player) {
        inst.x = solid_x;
        inst.y = solid_top - 100.0;
    }
    // Fall until he rests: the position stops changing (the collision phase
    // has moved him back onto the surface and zeroed his speed).
    let mut recording = Recording::default();
    let size = (world.room_width, world.room_height);
    let mut stable = 0;
    let mut last_y = f64::NAN;
    for _ in 0..30 {
        frame(&mut world, &mut recording, &Input::empty(), size).expect("a frame");
        let y = world.get_ref(player).expect("the player").y;
        if (y - last_y).abs() < 1e-9 {
            stable += 1;
        } else {
            stable = 0;
        }
        last_y = y;
        if stable >= 3 {
            break;
        }
    }
    // Standing on something is the game's own precondition for a jump
    // (`place_meeting(x, y+1, Wall)`); the probe here is the same idea against
    // any solid. The fall above has to end on a surface, or the jump branch
    // could not be exercised at all.
    let (x, y) = {
        let inst = world.get_ref(player).expect("the player");
        (inst.x, inst.y)
    };
    if !world.collides_at(player, x, y + 1.0, false) {
        panic!("the player never landed on a solid at ({x}, {y}); the jump precondition cannot be tested");
    }

    let input = Input {
        pressed: vec![18],
        ..Input::empty()
    };
    frame(&mut world, &mut recording, &input, size).expect("the frame runs");
    // vspeed is a builtin field (the GML writes it through the runtime), not
    // an entry in the instance's own variable map.
    let vspeed = world.get_ref(player).map(|i| i.vspeed).unwrap_or(f64::NAN);
    assert!(vspeed < 0.0, "Alt (vk 18 is jp) jumped: vspeed {}", vspeed);
}

/// Jump-through platforms: `instance_change` in the game's own step events.
///
/// Object 834 (`SolidJump`) turns itself into `NotSolidjump` when the player is
/// within 128 pixels and his bounding box is below the platform; object 835
/// turns back when he is above it. That is how the game lets him jump up through
/// a ledge and then stand on it.
#[test]
fn a_ledge_opens_for_a_jumping_player_and_closes_behind_him() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("a world");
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
    if let Ok(mut inst) = world.get(player) {
        inst.x = px;
        inst.y = py;
        inst.vspeed = 0.0;
    }
    let ledge = world.create(solid);
    if let Ok(mut inst) = world.get(ledge) {
        inst.x = px;
        inst.y = py - 30.0;
    }
    let mut recording = Recording::default();
    let size = (world.room_width, world.room_height);

    // Below the ledge: it opens, so he can rise through it.
    frame(&mut world, &mut recording, &Input::empty(), size).expect("the frame runs");
    // instance_change (FUN_004e532c) fires Destroy on the old instance and
    // creates a NEW instance (new id) of the new object with the old state,
    // so the ledge is found again by object and place, not by the stale id.
    let opened = world
        .live()
        .find(|i| i.object == soft && (i.x - px).abs() < 1e-9 && (i.y - (py - 30.0)).abs() < 1e-9);
    assert!(opened.is_some(), "the ledge opened for him");

    // Above it: it closes again, so he can stand. "Above" is the game's own
    // test — his bounding box's bottom edge clear of the ledge's y — so the
    // sprite's height decides how high that is (66 pixels for the Monkey).
    if let Ok(mut inst) = world.get(player) {
        // The Monkey's box is 66 tall, so his bottom edge clears the ledge's y
        // once his top is more than 66 above it: 90 is comfortably above 170.
        inst.y = 90.0;
        inst.vspeed = 0.0;
    }
    frame(&mut world, &mut recording, &Input::empty(), size).expect("the frame runs");
    let closed = world
        .live()
        .find(|i| i.object == solid && (i.x - px).abs() < 1e-9 && (i.y - (py - 30.0)).abs() < 1e-9);
    assert!(closed.is_some(), "and closed once he was above it");
    // The changed instance kept its place through both changes (the state the
    // runner copies across the destroy/create).
    let inst = closed.expect("the closed ledge");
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
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("a world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("the room starts");
    let existing = world.live().find(|i| i.object == 0).map(|i| i.id);
    let id = match existing {
        Some(id) => id,
        None => world.create(0),
    };
    world.self_id = id;

    let move_with = |world: &mut World, pad: &str, speed: f64| -> Result<f64, String> {
        gmrt::builtins::call(
            world,
            "action_move",
            &[Value::Str(pad.into()), Value::Real(speed)],
        )
        .map(|_| world.get_ref(id).map(|i| i.direction()).unwrap_or(f64::NAN))
        .map_err(|e| e.to_string())
    };

    // The game's own pads: right, left, and both.
    assert!(
        (move_with(&mut world, "000001000", 3.0).unwrap() - 0.0).abs() < 1e-9,
        "6 = right"
    );
    assert!(
        (move_with(&mut world, "000100000", 3.0).unwrap() - 180.0).abs() < 1e-9,
        "4 = left"
    );
    assert!(
        (move_with(&mut world, "000010000", 3.0).unwrap() - 0.0).abs() < 1e-9,
        "5 = stop, so no direction"
    );
    assert_eq!(world.get_ref(id).unwrap().speed(), 0.0, "and no speed");

    // Every roll of the two-marked pad lands on one of the two, never elsewhere.
    for _ in 0..40 {
        let angle = move_with(&mut world, "000101000", 3.0).unwrap();
        assert!(
            (angle - 0.0).abs() < 1e-9 || (angle - 180.0).abs() < 1e-9,
            "left or right only, got {angle}"
        );
        assert_eq!(
            world.get_ref(id).unwrap().speed(),
            3.0,
            "at the asked speed"
        );
    }

    // A pad with no mark is a no-op: after the length check, the runner finds
    // no '1' and jumps to the epilogue before it writes the speed.
    if let Ok(mut inst) = world.get(id) {
        inst.set_speed_direction(2.0, 33.0);
    }
    let angle = move_with(&mut world, "000000000", 9.0).expect("an unmarked pad is accepted");
    let inst = world.get_ref(id).unwrap();
    assert!(
        (angle - 33.0).abs() < 1e-9,
        "the direction is unchanged: {angle}"
    );
    assert!(
        (inst.speed() - 2.0).abs() < 1e-9,
        "the speed is unchanged: {}",
        inst.speed()
    );
}

/// `action_if_dice`, which the game uses 512 times: the parameter is a "one in N"
/// divisor. The runner (`table_0054c9bc`) treats a chance of 1 or less as
/// certain, and otherwise rolls `random(chance * 1000)` and succeeds when the
/// roll is 1000 or less — about one in `chance`.
#[test]
fn the_dice_chance_is_one_in_the_parameter() {
    let mut world = World::default();
    let roll = |world: &mut World, chance: f64| -> f64 {
        match gmrt::builtins::call(world, "action_if_dice", &[Value::Real(chance)])
            .expect("the call runs")
        {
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
    for (chance, low, high) in [
        (2.0, 0.35, 0.65),
        (3.0, 0.2, 0.45),
        (20.0, 0.0, 0.15),
        (50.0, 0.0, 0.1),
    ] {
        let rolls = 4000;
        let hits: usize = (0..rolls)
            .filter(|_| roll(&mut world, chance) == 1.0)
            .count();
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

/// Damage and score are world state, and the setters are adds when the record
/// says so.
///
/// A monster does not touch the player: `NUB!!!!!`'s step event runs
/// `action_set_health("-Monkey.damagetaken", relative)`, and the *global* health
/// is what changes. The port kept health in the caller's own variables, so the
/// monster's damage went to the monster. `action_set_score` is relative in 78 of
/// its 82 uses, which is how the score accumulates at all.
#[test]
fn a_monsters_damage_reaches_the_players_health() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("a world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("the room starts");

    // The monster, which is not the player and has no health of its own here.
    let monster_slot = *game.resources.get("NUB!!!!!").expect("the monster") as usize;
    let monster = world.create(monster_slot);
    world.self_id = monster;
    world.health = 100.0;
    world.score = 0.0;
    // `Monkey.damagetaken` is the player's variable, set by the game when he is
    // hit; the monster's action subtracts it from the global health.
    let player_slot = *game.resources.get("Monkey").expect("the player") as usize;
    let existing = world.live().find(|i| i.object == player_slot).map(|i| i.id);
    let player = match existing {
        Some(id) => id,
        None => world.create(player_slot),
    };
    if let Ok(mut inst) = world.get(player) {
        inst.vars.insert("damagetaken".into(), Value::Real(37.0));
    }

    // The monster's own record: its parameter text and its relative flag.
    let damage = game
        .objects
        .iter()
        .flatten()
        .filter(|o| o.name == "NUB!!!!!")
        .flat_map(|o| o.events.iter())
        .flat_map(|e| e.actions.iter())
        .find(|a| a.name == "action_set_health")
        .expect("the monster damages with action_set_health")
        .clone();
    assert!(damage.relative, "its record is relative");
    assert!(
        damage.str_params[0].contains("damagetaken"),
        "and it subtracts the player's damage taken: {:?}",
        damage.str_params[0]
    );
    // The argument is an expression, exactly as the runtime evaluates it.
    let argument = world
        .eval_expression(damage.str_params[0].trim())
        .expect("the parameter evaluates");
    assert_eq!(argument, Value::Real(-37.0));
    world.action_relative = damage.relative;
    gmrt::builtins::call(&mut world, "action_set_health", &[argument]).expect("the action runs");
    assert_eq!(
        world.health, 63.0,
        "100 minus the 37 the game's record subtracts"
    );

    world.action_relative = true;
    gmrt::builtins::call(&mut world, "action_set_score", &[Value::Real(5.0)])
        .expect("the action runs");
    gmrt::builtins::call(&mut world, "action_set_score", &[Value::Real(5.0)])
        .expect("the action runs");
    assert_eq!(
        world.score, 10.0,
        "score adds up rather than being overwritten"
    );
    world.action_relative = false;
    gmrt::builtins::call(&mut world, "action_set_score", &[Value::Real(3.0)])
        .expect("the action runs");
    assert_eq!(world.score, 3.0, "and sets when the record is absolute");

    // Reading it back through another instance sees the same global.
    use gmvm::host::Host;
    let seen = world
        .object_get("Monkey", "health", None)
        .expect("the read runs");
    assert_eq!(seen, Value::Real(63.0), "Monkey.health is the global");
}

/// A bounce reverses the axis that hit something, and backs the instance out of
/// the wall first — it does not turn both components around and shove it
/// further in. The runner's own core is `004e4ec0`: the first parameter is
/// "precise" (the back-out branch) and the second is "against all".
#[test]
fn a_bounce_reverses_the_axis_that_hit() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("a world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("the room starts");

    // A clear runway, with a wall at the end, and a mover heading right into it.
    let mover = world.live().next().expect("an instance").id;
    world.self_id = mover;
    let (w, h) = (world.room_width as i32, world.room_height as i32);
    let mut runway = None;
    'search: for y in (0..h).step_by(4) {
        for x in (0..w - 80).step_by(4) {
            let clear =
                (0..60).all(|d| !world.collides_at(mover, x as f64 + d as f64, y as f64, false));
            if clear {
                runway = Some((x as f64, y as f64));
                break 'search;
            }
        }
    }
    let (x, y) = runway.expect("fixture present (G1: no vacuous skips)");
    let wall = world.create(3);
    if let Ok(mut inst) = world.get(wall) {
        inst.x = x + 60.0;
        inst.y = y;
        inst.solid = true;
    }
    if let Ok(mut inst) = world.get(mover) {
        inst.x = x + 30.0;
        inst.y = y;
        inst.hspeed = 4.0;
        inst.vspeed = 0.0;
    }
    // Put it inside the wall, which is where a bounce finds it. The instance
    // was placed by hand, so the previous-position field that a real step
    // would have written has to be carried too: the runner backs up to it.
    let wall_left = world.bbox_of(wall).expect("a box").left;
    if let Ok(mut inst) = world.get(mover) {
        inst.x = x + 58.0;
        inst.xprevious = x + 30.0;
        inst.yprevious = y;
    }
    // precise=1 (back out), against_all=0 (solid instances only) — the
    // parameter order every `action_bounce(1,0)` record in this game uses.
    gmrt::builtins::call(
        &mut world,
        "action_bounce",
        &[Value::Real(1.0), Value::Real(0.0)],
    )
    .expect("the bounce runs");
    let inst = world.get_ref(mover).expect("the mover");
    assert!(inst.hspeed < 0.0, "it turned around: {}", inst.hspeed);
    assert_eq!(inst.vspeed, 0.0, "and left the vertical alone");
    let after = world.bbox_of(mover).expect("a box");
    assert!(
        after.left < wall_left,
        "and it is out of the wall: {} vs {wall_left}",
        after.left
    );
}

/// Kills: a Banana that flies at y=0, a hit that leaves the NUB alive, a
/// damage calculation that reads zero because the creation stats were never
/// supplied when entering the cage directly, and an action interpreter that
/// stops when the actor destroys itself. NUB!!!!!'s collision handler kills
/// itself and THEN creates Nubhit, whose Alarm 9 adds the 3 experience; stopping
/// the list at the kill is why the port gained no XP.
#[test]
fn a_thrown_banana_kills_a_nub_and_scores() {
    // The full combat loop through the runtime: the player swings, the
    // banana flies, the NUB's own collision handler kills it, and the
    // game's own death chain scores.
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("a world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("the room starts");

    let recorder = gmsnd::backend::NullBackend::new();
    world.audio = Box::new(recorder.clone());

    // This test enters the cage directly, so supply the stat globals the
    // creation room's Dicerr sets in the real flow; REPRESSION1ST's alarm
    // copies them onto the Monkey on the first frame.
    for (name, value) in [
        ("atkrand", 200.0),
        ("magicrand", 400.0),
        ("hprand", 100.0),
        ("mprand", 100.0),
    ] {
        world.globals.insert(name.into(), Value::Real(value));
    }
    let nub_slot = slot_of(&game, "NUB!!!!!");
    let banana_slot = slot_of(&game, "Banana");
    let player = world.live().find(|i| i.object == 0).map(|i| i.id);
    let player = player.unwrap_or_else(|| world.create(0));
    if let Ok(mut inst) = world.get(player) {
        for (name, value) in [
            ("MP", 300.0),
            ("cooldown", 0.0),
            ("dacontrol", 17.0),
            ("onrope", 0.0),
            ("Lowercost", 0.0),
        ] {
            inst.vars.insert(name.into(), Value::Real(value));
        }
    }
    let direction = world
        .live()
        .find(|i| world.objects[i.object].name == "Monkeydirection")
        .map(|i| i.id);
    if let Some(d) = direction {
        world
            .get(d)
            .unwrap()
            .vars
            .insert("direction".into(), Value::Real(0.0));
    }

    // A NUB right in front of the banana's flight path.
    let (nx, ny) = world
        .get(player)
        .map(|p| (p.x + 60.0, p.y + 9.0))
        .unwrap_or((0.0, 0.0));
    let nub = {
        let nub = world.create(nub_slot);
        if let Ok(mut n) = world.get(nub) {
            n.x = nx;
            n.y = ny;
            n.vars.insert("hp".into(), Value::Real(10.0));
            n.vars.insert("maxhp".into(), Value::Real(10.0));
            n.vars.insert("Invincible".into(), Value::Real(0.0));
        }
        nub
    };

    // Let the game's own Step run once first: it seeds the score baseline
    // (314) on a fresh world, exactly as it does before the player can reach
    // a monster. Without this the fixture starts at 0 and the baseline reset
    // hides the +3 below.
    let mut recording = Recording::default();
    let size = (world.room_width, world.room_height);
    frame(&mut world, &mut recording, &Input::empty(), size).expect("the first step");
    let score_before = world.score;
    assert_eq!(
        score_before, 314.0,
        "the cage's first Step seeds the score baseline"
    );
    let input = Input {
        pressed: vec![17],
        ..Input::empty()
    };
    frame(&mut world, &mut recording, &input, size).expect("the swing");
    for _ in 0..40 {
        frame(&mut world, &mut recording, &Input::empty(), size).expect("the flight");
    }
    assert!(
        !world.get_ref(nub).map(|i| i.alive).unwrap_or(false),
        "the Banana reached the NUB and its damage killed it"
    );
    assert_eq!(
        world.score,
        score_before + 3.0,
        "the NUB's death chain adds its record's 3 experience: {} -> {}",
        score_before,
        world.score
    );
    let _ = banana_slot;
}

/// `action_bounce`'s second parameter is "against all". With `0` the runner
/// uses place_free: only SOLID instances count. The old port took the first
/// parameter as against-all, so every `action_bounce(1,0)` in the game also
/// bounced off non-solid objects. This pins the distinction with the same
/// overlapping instance made solid and non-solid.
#[test]
fn a_bounce_against_solid_only_ignores_a_non_solid_instance() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("a world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("the room starts");

    let mover = world.live().next().expect("an instance").id;
    world.self_id = mover;
    // A spot clear of every solid, so only the deliberately non-solid wall
    // is in question (the cage's spawn point itself stands on a platform).
    let (rw, rh) = (world.room_width as i32, world.room_height as i32);
    let mut spot = None;
    'search: for y in (0..rh).step_by(8) {
        for x in (0..rw).step_by(8) {
            if world.place_free_at(mover, x as f64, y as f64) {
                spot = Some((x as f64, y as f64));
                break 'search;
            }
        }
    }
    let (x, y) = spot.expect("the cage has a clear spot");
    let wall = world.create(3);
    if let Ok(mut inst) = world.get(wall) {
        inst.x = x;
        inst.y = y;
        inst.solid = false;
    }
    if let Ok(mut inst) = world.get(mover) {
        inst.x = x;
        inst.y = y;
        inst.hspeed = 4.0;
        inst.vspeed = 0.0;
    }

    // precise=1, against_all=0: the non-solid wall is not an obstacle.
    gmrt::builtins::call(
        &mut world,
        "action_bounce",
        &[Value::Real(1.0), Value::Real(0.0)],
    )
    .expect("the bounce runs");
    assert_eq!(
        world.get_ref(mover).unwrap().hspeed,
        4.0,
        "non-solid ignored"
    );

    // precise=1, against_all=1: now it is, and the bounce reverses hspeed.
    if let Ok(mut inst) = world.get(mover) {
        inst.x = x;
        inst.y = y;
        inst.hspeed = 4.0;
        inst.vspeed = 0.0;
    }
    world.get(wall).unwrap().solid = true;
    // The collision event sees the position the instance had before this
    // step; the hand-placed mover needs that field carried explicitly.
    let (px, py) = if world.place_free_at(mover, x + 20.0, y) {
        (x + 20.0, y)
    } else if world.place_free_at(mover, x - 20.0, y) {
        (x - 20.0, y)
    } else {
        (x, y)
    };
    if let Ok(mut inst) = world.get(mover) {
        inst.xprevious = px;
        inst.yprevious = py;
    }
    gmrt::builtins::call(
        &mut world,
        "action_bounce",
        &[Value::Real(1.0), Value::Real(1.0)],
    )
    .expect("the bounce runs");
    assert!(world.get_ref(mover).unwrap().hspeed < 0.0, "solid counted");
}

/// `FUN_004e4ec0`'s non-precise branch probes at the caller's full
/// `hspeed`/`vspeed`, not one pixel along their sign. A wall a few pixels
/// ahead is invisible to a one-pixel probe, so a Banana that was about to
/// enter it never reversed.
///
/// Kills: `x + hspeed.signum()` probes in `action_bounce`.
#[test]
fn a_bounce_probes_the_full_motion_vector() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("a world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("the room starts");

    let mover = world.live().next().expect("an instance").id;
    world.self_id = mover;
    let (w, h) = (world.room_width as i32, world.room_height as i32);
    let mut runway = None;
    'search: for y in (0..h).step_by(4) {
        for x in (0..w - 80).step_by(4) {
            let clear =
                (0..60).all(|d| !world.collides_at(mover, x as f64 + d as f64, y as f64, false));
            if clear {
                runway = Some((x as f64, y as f64));
                break 'search;
            }
        }
    }
    let (x, y) = runway.expect("fixture present (G1: no vacuous skips)");
    let wall = world.create(3);
    if let Ok(mut inst) = world.get(wall) {
        inst.x = x + 60.0;
        inst.y = y;
        inst.solid = true;
    }
    let wall_left = world.bbox_of(wall).expect("a box").left;
    if let Ok(mut inst) = world.get(mover) {
        inst.x = x + 20.0;
        inst.y = y;
        inst.xprevious = inst.x;
        inst.yprevious = inst.y;
    }
    let right = world.bbox_of(mover).expect("a box").right;
    let gap = wall_left - right;
    assert!(
        gap >= 2.0,
        "the mover needs a gap before the wall, got {gap}"
    );
    let speed = gap + 4.0;
    if let Ok(mut inst) = world.get(mover) {
        inst.hspeed = speed;
        inst.vspeed = 0.0;
    }

    // precise=0, against_all=0: the next full step ends four pixels inside
    // the wall, so the horizontal probe alone must find it.
    gmrt::builtins::call(
        &mut world,
        "action_bounce",
        &[Value::Real(0.0), Value::Real(0.0)],
    )
    .expect("the bounce runs");
    let inst = world.get_ref(mover).expect("the mover");
    assert_eq!(inst.hspeed, -speed, "the full-vector probe hits the wall");
    assert_eq!(inst.vspeed, 0.0, "and the vertical is untouched");
}

/// `FUN_004e4ec0` restores xprevious/yprevious when the caller is still
/// inside the wall, and a precise bounce writes the heading even when the
/// sweep is entirely free: the result is the reverse of the blocked arc. With
/// speed 0 every candidate is the restored position, so the first probe each
/// way is free and the heading is exactly the old one plus 180.
///
/// Kills: backing out one pixel along the sign of the motion, which never
/// restores the previous position or turns a stationary instance.
#[test]
fn a_precise_bounce_restores_the_previous_position_and_reverses_the_heading() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("a world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("the room starts");

    let mover = world.live().next().expect("an instance").id;
    world.self_id = mover;
    let (w, h) = (world.room_width as i32, world.room_height as i32);
    let mut runway = None;
    'search: for y in (0..h).step_by(4) {
        for x in (0..w - 80).step_by(4) {
            let clear =
                (0..60).all(|d| !world.collides_at(mover, x as f64 + d as f64, y as f64, false));
            if clear {
                runway = Some((x as f64, y as f64));
                break 'search;
            }
        }
    }
    let (x, y) = runway.expect("fixture present (G1: no vacuous skips)");
    let wall = world.create(3);
    if let Ok(mut inst) = world.get(wall) {
        inst.x = x + 60.0;
        inst.y = y;
        inst.solid = true;
    }
    if let Ok(mut inst) = world.get(mover) {
        // Inside the wall now, with a free previous position 28 pixels back.
        inst.x = x + 58.0;
        inst.y = y;
        inst.xprevious = x + 30.0;
        inst.yprevious = y;
        inst.set_speed_direction(0.0, 0.0);
    }

    gmrt::builtins::call(
        &mut world,
        "action_bounce",
        &[Value::Real(1.0), Value::Real(0.0)],
    )
    .expect("the bounce runs");
    let inst = world.get_ref(mover).expect("the mover");
    assert_eq!(
        (inst.x, inst.y),
        (x + 30.0, y),
        "the collision backs up to the last free position"
    );
    assert_eq!(
        inst.direction(),
        180.0,
        "the blocked arc reverses the heading"
    );
    assert_eq!((inst.hspeed, inst.vspeed), (0.0, 0.0), "speed is unchanged");
}

/// Contact damage, through NUB's own Step event rather than by calling
/// `action_set_health` directly.
///
/// The monster's record guards the hit with `if Invincible=1`, but that is the
/// *hit-stun* flag its damage branch sets afterwards: the vulnerable branch is
/// the one that rolls the dodge and subtracts `Monkey.damagetaken`. Running the
/// real event catches both the event-tree bug (a false condition skipped the
/// whole nested begin/else, so no damage branch ever ran) and the guard's
/// polarity. The second half proves the buff suppresses the same contact.
#[test]
fn a_monsters_contact_step_damages_a_vulnerable_player_once() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("a world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("the room starts");

    let player = world
        .live()
        .find(|i| i.object == slot_of(&game, "Monkey"))
        .map(|i| i.id)
        .expect("the monkey");
    let monster = world
        .live()
        .find(|i| i.object == slot_of(&game, "NUB!!!!!"))
        .map(|i| i.id)
        .expect("the monster starts in the cage");
    let (mx, my) = {
        let m = world.get_ref(monster).unwrap();
        (m.x, m.y)
    };
    {
        let mut p = world.get(player).unwrap();
        p.x = mx;
        p.y = my;
        p.vars.insert("Invincible".into(), Value::Real(0.0));
        // Make the dodge roll effectively never succeed; the branch under test
        // is the damage else, not the random source.
        p.vars.insert("avoid".into(), Value::Real(1.0));
    }
    world.health = 100.0;
    world.self_id = monster;
    world
        .dispatch_event(monster, 3, 0)
        .expect("the monster's step runs");
    assert!(
        world.health < 100.0,
        "contact with a vulnerable player subtracts Monkey.damagetaken (health {})",
        world.health
    );
    assert_eq!(
        value(&world, player, "Invincible"),
        1.0,
        "the hit sets hit-stun"
    );

    // The same contact with the invulnerability buff active does not damage:
    // the guard's vulnerable branch is skipped, and no second hit lands.
    {
        let mut p = world.get(player).unwrap();
        p.x = mx;
        p.y = my;
        p.vars.insert("Invincible".into(), Value::Real(1.0));
    }
    world.health = 100.0;
    world.self_id = monster;
    world
        .dispatch_event(monster, 3, 0)
        .expect("the monster's step runs");
    assert_eq!(
        world.health, 100.0,
        "invincibility suppresses the contact hit"
    );
}

/// Kills: reading `action_if`'s first parameter as a bare truthiness test.
/// A monster that reverses at a `Monsterblock` has hspeed = -3, so
/// `if hspeed = 0` is false and the game's collision handler selects the
/// left-facing sprite. The old nonzero reading took the other branch and left
/// the monster walking left while still facing right.
#[test]
fn a_monster_that_reverses_at_a_block_faces_its_new_direction() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("a world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("the room starts");

    let block = world
        .live()
        .find(|i| {
            world
                .objects
                .get(i.object)
                .map(|o| o.name == "Monsterblock")
                .unwrap_or(false)
                && i.x > 1200.0
                && i.y > 280.0
        })
        .expect("the right-hand Monsterblock");
    let (bx, by) = (block.x, block.y);
    let nub_slot = slot_of(&game, "NUB!!!!!");
    let nub = world.create(nub_slot);
    {
        let mut inst = world.get(nub).unwrap();
        // Its mask's right edge is just inside the block, and it is walking
        // into it.
        inst.x = bx - 39.0;
        inst.y = by + 4.5;
        inst.hspeed = 3.0;
        inst.sprite_index = 19; // EnemywalkR
    }

    let mut r = Recording::default();
    frame(&mut world, &mut r, &Input::empty(), (640, 550)).unwrap();
    let inst = world.get(nub).unwrap();
    assert!(
        inst.hspeed < 0.0,
        "the block reversed the monster: hspeed={}",
        inst.hspeed
    );
    assert_eq!(
        inst.sprite_index, 16,
        "the left-facing EnemyStand after reversing, not the right-facing sprite"
    );
}

/// The runner's collision handler (event 4/8) only tests `hspeed = 0`: after a
/// left-wall bounce its nonzero branch leaves the left-facing sprite even when
/// the bounce turned the monster to face right. That looks like a monster
/// walking backwards, so the port deliberately restores the head/facing pass
/// that the player previously had: any paired directional sprite follows the
/// sign of hspeed at the end of the frame. This test pins that deviation.
#[test]
fn a_monster_that_bounces_off_the_left_wall_turns_to_face_right() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("a world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("the room starts");

    let block = world
        .live()
        .find(|i| {
            world
                .objects
                .get(i.object)
                .map(|o| o.name == "Monsterblock")
                .unwrap_or(false)
                && i.x < 100.0
                && i.y > 280.0
        })
        .expect("the left-hand Monsterblock");
    let (bx, by) = (block.x, block.y);
    let nub_slot = slot_of(&game, "NUB!!!!!");
    let nub = world.create(nub_slot);
    {
        let mut inst = world.get(nub).unwrap();
        // Walking left, left-facing, just inside the block.
        inst.x = bx + 17.0;
        inst.y = by;
        inst.hspeed = -3.0;
        inst.sprite_index = 16; // Enemywalk (left)
    }

    let mut r = Recording::default();
    frame(&mut world, &mut r, &Input::empty(), (640, 550)).unwrap();
    let inst = world.get(nub).unwrap();
    assert!(
        inst.hspeed > 0.0,
        "the block reversed the monster: hspeed={}",
        inst.hspeed
    );
    assert_eq!(
        inst.sprite_index, 19,
        "the deliberate facing pass turns the monster to match its new hspeed"
    );
}

/// Kills: building the facing table only from sprite names containing "walk".
/// NPCs and idle animations use their own stems (`MonkeyStandL`/`MonkeyStandR`,
/// `MoopL`/`MoopR`), so an enemy-only/walk-only table left them facing the
/// direction they spawned in.
#[test]
fn every_directional_sprite_pair_is_indexed_not_only_walk_names() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let world = mkboot::booted_world(&game, room).expect("a world");
    let left = slot_of(&game, "MonkeyStandL") as i32;
    let right = slot_of(&game, "MonkeyStandR") as i32;
    assert_ne!(left, right, "the two standing sprites are distinct");
    assert_eq!(world.facing_pairs.get(&left), Some(&(left, right)));
    assert_eq!(world.facing_pairs.get(&right), Some(&(left, right)));
}

/// The runner has no spawn settling: its constructor keeps the room record's
/// coordinates verbatim. The cage's NUB records sit at `platform_top - 64`
/// while their mask is 68px tall, so the bottom four rows start inside the
/// solid — an overlap the game itself leaves alone. An earlier port heuristic
/// lifted them on room entry and invented a runner behaviour. Room entry must
/// preserve the authored y, yprevious and ystart of every enemy.
#[test]
fn enemies_keep_their_authored_coordinates_on_room_entry() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("the cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("a world");
    let nub_rows: Vec<(i32, f64, f64, f64)> = world
        .live()
        .filter(|i| world.objects[i.object].name.starts_with("NUB"))
        .map(|i| (i.id, i.y, i.yprevious, i.ystart))
        .collect();
    assert!(!nub_rows.is_empty(), "the cage has NUB enemies");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("the room starts");
    for (id, y, yprevious, ystart) in nub_rows {
        let inst = world.get_ref(id).expect("the NUB is alive");
        assert_eq!(inst.y, y, "NUB {id} was lifted off its authored row");
        assert_eq!(inst.yprevious, yprevious, "NUB {id}'s yprevious changed");
        assert_eq!(inst.ystart, ystart, "NUB {id}'s ystart changed");
    }
}

/// Kills: pairing directional sprites by name alone. The data has several
/// different resources called `WalkL`/`WalkR` (Warrior is 49x64, the slime is
/// 41x34). A global name map paired Warrior's 60 with the slime's 500, so
/// turning left/right swapped its collision mask to a different size and let
/// the enemy sink into the platform. Opposite sprites must agree in size.
#[test]
fn duplicate_directional_sprite_names_do_not_cross_pair_different_masks() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let room = game
        .rooms
        .iter()
        .flatten()
        .find(|r| !r.instances.is_empty())
        .expect("a room");
    let world = mkboot::booted_world(&game, room).expect("a world");
    for (slot, &(left, right)) in world.facing_pairs.iter() {
        let size = |s: i32| world.sprites.get(&s).map(|info| (info.width, info.height));
        assert_eq!(
            size(*slot),
            size(left),
            "facing pair {slot}->{left} changed the mask size"
        );
        assert_eq!(
            size(*slot),
            size(right),
            "facing pair {slot}->{right} changed the mask size"
        );
    }
    // The specific collision: 60 is WalkR 49x64 and must pair with 59, not
    // with the 41x34 WalkR at 500.
    if let (Some(&(left, right)), Some(info)) =
        (world.facing_pairs.get(&60), world.sprites.get(&60))
    {
        assert_eq!((info.width, info.height), (49.0, 64.0));
        assert_eq!(left, 59);
        assert_eq!(right, 60);
    }
}

/// Kills: pairing only sprites whose names end in L/R. The town's blue mushroom
/// animates with `WalkLMu` (495) and `WalkRmush` (496); the mismatch left its
/// sprite fixed while its hspeed reversed, so it walked backwards. The object's
/// own `action_sprite_set` events name both sides and must build the pair.
#[test]
fn an_npc_with_irregular_direction_names_still_gets_a_facing_pair() {
    let (game, _stream) = load().expect("fixture present (G1: no vacuous skips)");
    let city = game
        .rooms
        .iter()
        .position(|r| {
            r.as_ref()
                .map(|r| r.name == "MonkeyCageCity")
                .unwrap_or(false)
        })
        .expect("the town");
    let room = game.rooms[city].as_ref().unwrap();
    let world = mkboot::booted_world(&game, room).expect("a world");
    let left = slot_of(&game, "WalkLMu") as i32;
    let right = slot_of(&game, "WalkRmush") as i32;
    assert_eq!(
        world.facing_pairs.get(&left),
        Some(&(left, right)),
        "the blue mushroom's left sprite follows the pair"
    );
    assert_eq!(world.facing_pairs.get(&right), Some(&(left, right)));
}
