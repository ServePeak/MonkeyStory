//! Knockback is the NUB's Step event moving the MONKEY, not the NUB.
//!
//! Object 7 (NUB) 3/0, after its contact test, runs
//! `if hspeed { action_move_to(40, 0, relative) } else { action_move_to(-40, 0,
//! relative) }` with applies-to object 0 (Monkey). The port has to honour both
//! the action's `relative` flag and its applies-to target: applying it to the
//! NUB, or treating 40 as an absolute X, leaves the player in place or teleports
//! him to x=40. This test drives the real room and the real Step event and
//! checks the player is displaced by exactly the game's 40 pixels while losing
//! health.
//!
//! Kills: applying the action to the NUB (its own speed would change instead
//! of the player's x), or treating 40 as an absolute coordinate (it would
//! teleport the Monkey to x=40 rather than move him 40 pixels).

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
use gmvm::value::Value;

#[test]
fn a_nub_contact_hurts_and_knocks_the_monkey_back_forty_pixels() {
    let path = gmdata::fixtures::executable().expect("G1: set MONKEYSTORY_EXE");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("game data");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("Monkey Cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut w = mkboot::booted_world(&game, room).expect("world");
    w.current_room = Some(cage as i32);
    mkboot::start(&mut w, room).expect("start");
    w.audio = Box::new(gmsnd::backend::NullBackend::new());

    let player = w
        .live()
        .find(|i| i.object == 0)
        .map(|i| i.id)
        .expect("Monkey");
    let nub = w.create(7);
    {
        let mut p = w.get(player).unwrap();
        p.x = 100.0;
        p.y = 200.0;
        p.vars.insert("Invincible".into(), Value::Real(0.0));
        // A monster's dice roll divides 100 by `avoid`. The game's buff
        // objects keep it nonzero; a bare zero raises "Division by 0.".
        p.vars.insert("avoid".into(), Value::Real(2.0));
    }
    {
        let mut n = w.get(nub).unwrap();
        n.x = 100.0;
        n.y = 200.0;
        n.hspeed = 3.0;
        n.vars.insert("hp".into(), Value::Real(100.0));
        n.vars.insert("Invincible".into(), Value::Real(0.0));
    }
    let before = w.health;
    let mut rec = Recording::default();
    let size = (w.room_width, w.room_height);
    frame(&mut w, &mut rec, &Input::empty(), size).expect("frame");

    assert!(
        w.health < before,
        "the contact dealt damage: {} -> {}",
        before,
        w.health
    );
    let x = w.get_ref(player).expect("the Monkey survived").x;
    assert_eq!(
        (x - 100.0).abs(),
        40.0,
        "the Monkey moved by the game's relative 40 pixels (ended at {x})"
    );
}
