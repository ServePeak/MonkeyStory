//! The fresh-game initialization chain, end to end (G1/G4 of
//! docs/parity-plan.md): boot the way the app's first boot does — Create
//! events, the room's creation code, Game Start — then walk the player's own
//! path (title PLAY button → Inputname → Playbutton → Monkey Cage) and assert
//! the stat chain the player sees:
//!
//!   Prep's Game Start (7/2):       lives = 1, health = 100
//!   Monkey's Room Start (7/4):     if lives == 1 { maxhp = 100; health = maxhp }
//!   the Monkey's End Step chase:   fakehp -> health, fakemp -> MP
//!   the XP zero point:             score = 314 (the expbar subtracts it)
//!
//! Every step panics when MONKEYSTORY_EXE is absent: a skipped test here
//! would hide exactly the class of bug this file exists to catch.

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;

fn load_game() -> mkboot::Game {
    let path =
        gmdata::fixtures::executable().expect("MONKEYSTORY_EXE must be set (G1: no vacuous skips)");
    mkboot::load(std::path::Path::new(&path))
        .expect("the game loads")
        .0
}

/// Enter a room the way the app's room change does: Create events, the room's
/// creation code, Room Start — with the runner's own state carried across
/// (the runner keeps score/lives/health/globals; only instances rebuild).
fn enter_room(game: &mkboot::Game, world: &gmrt::world::World, index: i32) -> gmrt::world::World {
    enter_room_opt(game, world, index, false)
}

/// `first_boot` mirrors the app: Game Start runs only when the first room's
/// instances are created fresh (no carried instances), per `FUN_0053dcf8`.
fn enter_room_opt(
    game: &mkboot::Game,
    world: &gmrt::world::World,
    index: i32,
    first_boot: bool,
) -> gmrt::world::World {
    let room = game.rooms[index as usize]
        .as_ref()
        .expect("the room")
        .clone();
    let mut w = mkboot::world(game, &room).expect("the world builds");
    w.current_room = Some(index);
    w.score = world.score;
    w.lives = world.lives;
    w.health = world.health;
    w.globals = world.globals.clone();
    mkboot::start_with(&mut w, &room, first_boot).expect("the room starts");
    w
}

fn click_button(world: &mut gmrt::world::World, name: &str) -> bool {
    let hit = world.instances.iter().find(|i| {
        world
            .objects
            .get(i.object)
            .map(|o| o.name.eq_ignore_ascii_case(name))
            .unwrap_or(false)
    });
    let Some(btn) = hit else { return false };
    let (x, y) = (btn.x, btn.y);
    let input = Input {
        mouse_x: x + 2.0,
        mouse_y: y + 2.0,
        mouse: vec![0],
        mouse_pressed: vec![0],
        ..Input::empty()
    };
    let mut r = Recording::default();
    frame(world, &mut r, &input, (640, 480)).expect("the click frame runs");
    true
}

fn drain(world: &mut gmrt::world::World, frames: u32) -> Option<i32> {
    let mut target = None;
    for _ in 0..frames {
        let input = Input::empty();
        let mut r = Recording::default();
        frame(world, &mut r, &input, (640, 480)).expect("the frame runs");
        if let Some(next) = world.room_change.take() {
            target = Some(next);
            break;
        }
    }
    target
}

fn var(world: &gmrt::world::World, id: i32, name: &str) -> f64 {
    world
        .get_ref(id)
        .and_then(|i| i.vars.get(name))
        .and_then(|v| match v {
            gmvm::value::Value::Real(x) => Some(*x),
            _ => None,
        })
        .unwrap_or(f64::NAN)
}

fn monkey_id(world: &gmrt::world::World) -> Option<i32> {
    world
        .live()
        .find(|i| {
            world
                .objects
                .get(i.object)
                .map(|o| o.name == "Monkey")
                .unwrap_or(false)
        })
        .map(|i| i.id)
}

#[test]
fn the_fresh_game_initializes_lives_health_and_the_stat_chain() {
    let game = load_game();

    // ---- the title: first boot runs Game Start ----
    let mut world = enter_room_opt(
        &game,
        &gmrt::world::World::default(),
        game.room_order[0] as i32,
        true,
    );

    // Prep's Game Start ran: the runner's lives and health are set.
    assert_eq!(world.lives, 1.0, "Prep sets lives to 1 at game start");
    assert_eq!(world.health, 100.0, "Prep sets health to 100 at game start");

    // ---- click PLAY (Button 21), follow to Inputname ----
    assert!(
        click_button(&mut world, "Button"),
        "the title has a play button"
    );
    let next = drain(&mut world, 60).expect("PLAY leads to a room change");
    assert_eq!(
        game.rooms[next as usize].as_ref().unwrap().name,
        "Inputname",
        "PLAY goes to the name screen"
    );
    let mut world = enter_room(&game, &world, next);

    // ---- click the Playbutton, follow to the cage ----
    assert!(
        click_button(&mut world, "Playbutton"),
        "Inputname has the play button"
    );
    let next = drain(&mut world, 120).expect("the play button leads to a room change");
    let cage = game.rooms[next as usize].as_ref().unwrap().name.clone();
    assert_eq!(cage, "Monkey Cage", "the fresh game's first play room");
    let mut world = enter_room(&game, &world, next);

    // ---- the cage: the Monkey exists with the initialized stats ----
    let m = monkey_id(&world).expect("the cage has the Monkey");
    assert_eq!(
        var(&world, m, "maxhp"),
        100.0,
        "room start sets maxhp (lives == 1)"
    );
    assert_eq!(world.health, 100.0, "health carried as 100");

    // Run 150 frames idle: the fake stats chase the real ones and the score
    // sits at the XP zero point.
    for _ in 0..150 {
        let input = Input::empty();
        let mut r = Recording::default();
        frame(&mut world, &mut r, &input, (640, 480)).expect("the frame runs");
    }

    assert_eq!(
        world.score, 314.0,
        "the XP zero point (expbar subtracts 314)"
    );
    let m = monkey_id(&world).expect("the Monkey survives the frames");
    let (health, maxhp) = (world.health, var(&world, m, "maxhp"));
    let fakehp = var(&world, m, "fakehp");
    assert!(
        (fakehp - health).abs() < maxhp / 100.0 + 1.0,
        "the HP bar settled on the real health: fakehp {fakehp} vs health {health}"
    );
    let mp = var(&world, m, "MP");
    let fakemp = var(&world, m, "fakemp");
    assert!(
        (fakemp - mp).abs() < 2.0,
        "the MP bar settled on the real MP: fakemp {fakemp} vs MP {mp}"
    );
    assert!(
        mp > 0.0,
        "MP was initialized (the bar has something to show)"
    );
}

/// G4: the reported fall-through, verified through the player's own path —
/// walk the fresh flow into the cage, then let the Monkey fall from wherever
/// the game spawns it. The runner's landing is the solid-collision revert
/// (collision.rs): the position reverts and the Monkey ends up standing on
/// the floor's surface, stable, health intact — never falling through, never
/// NaN.
#[test]
fn the_monkey_lands_on_the_cage_floor_through_the_real_flow() {
    let game = load_game();
    let mut world = enter_room_opt(
        &game,
        &gmrt::world::World::default(),
        game.room_order[0] as i32,
        true,
    );
    assert!(
        click_button(&mut world, "Button"),
        "the title has a play button"
    );
    let next = drain(&mut world, 60).expect("PLAY leads to a room change");
    let mut world = enter_room(&game, &world, next);
    assert!(
        click_button(&mut world, "Playbutton"),
        "Inputname has the play button"
    );
    let next = drain(&mut world, 120).expect("the play button leads to the cage");
    let mut world = enter_room(&game, &world, next);

    let m = monkey_id(&world).expect("the cage has the Monkey");
    let mut last_y = f64::NAN;
    let mut stable = 0;
    for f in 0..400u32 {
        let input = Input::empty();
        let mut r = Recording::default();
        frame(&mut world, &mut r, &input, (1300, 550)).expect("the frame runs");
        let Some(inst) = world.get_ref(m) else {
            panic!("the Monkey died or vanished at frame {f}");
        };
        let y = inst.y;
        assert!(y.is_finite(), "y went NaN at frame {f}");
        let bottom = world.room_height as f64;
        assert!(
            y >= 0.0 && y <= bottom + 1.0,
            "the Monkey fell out of the room at frame {f}: y={y}"
        );
        if world.health <= 0.0 {
            panic!("the Monkey died falling at frame {f} (health 0)");
        }
        if (y - last_y).abs() < 0.5 {
            stable += 1;
            if stable >= 30 {
                // Landed: standing still on the floor for 30 frames, with the
                // room's floor under the feet.
                let box_me = world.bbox_of(m).expect("a box");
                assert!(
                    box_me.bottom <= bottom,
                    "landed inside the room: bottom {} vs room {}",
                    box_me.bottom,
                    bottom
                );
                return;
            }
        } else {
            stable = 0;
        }
        last_y = y;
    }
    panic!("the Monkey never landed in 400 frames (last y {last_y})");
}
