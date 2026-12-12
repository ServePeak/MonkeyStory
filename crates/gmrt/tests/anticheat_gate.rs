//! The anticheat gate must stay closed for a legit player: `draw.bars`' Begin
//! Step spawns Antihackr only when `lives < 1`. This is the regression the
//! 9x-splash symptom belonged to.
use gmrt::frame::{frame, Input};
use gmrt::render::Recording;

#[test]
fn the_anticheat_gate_stays_closed_over_many_frames() {
    let path =
        gmdata::fixtures::executable().expect("MONKEYSTORY_EXE must be set (G1: no vacuous skips)");
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).expect("load");
    let cage = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Cage")
        .expect("cage");
    let mut w = mkboot::booted_world(&game, cage).expect("booted");
    mkboot::start(&mut w, cage).expect("start");
    assert_eq!(w.lives, 1.0, "the booted world starts a legit player");
    let mut r = Recording::default();
    let mut max_splashes = 0;
    for n in 0..120 {
        frame(&mut w, &mut r, &Input::empty(), (640, 480)).expect("frame runs");
        let splashes = w
            .live()
            .filter(|i| {
                w.objects
                    .get(i.object)
                    .map(|o| o.name.contains("Antihack"))
                    .unwrap_or(false)
            })
            .count();
        max_splashes = max_splashes.max(splashes);
        assert_eq!(w.lives, 1.0, "frame {n}: lives stay at 1");
    }
    assert_eq!(max_splashes, 0, "the anticheat never spawned a splash");
    // And the score is not the -9999999 the anticheat writes.
    assert_eq!(
        w.score, 314.0,
        "the score is the XP zero point, not the penalty"
    );
}

/// A debug launch that names a play room directly must still get the game's
/// Game Start globals from the room order's head. Building the named room alone
/// and dispatching Game Start to *its* instances missed `Prep`, so `lives` was
/// 0 and `draw.bars` spawned two Antihackr splashes every step (the -9999999
/// score and the 9x-splash lag). The front end now copies `game_globals` from
/// the title room first; this test builds the world the same way.
#[test]
fn a_direct_room_launch_starts_with_the_games_game_start_globals() {
    let path =
        gmdata::fixtures::executable().expect("MONKEYSTORY_EXE must be set (G1: no vacuous skips)");
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).expect("load");
    let cage = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Cage")
        .expect("cage");
    let (lives, score, health, globals) =
        mkboot::game_globals(&game).expect("Game Start runs in the title");
    assert_eq!(lives, 1.0, "Prep sets one life");
    let mut w = mkboot::world(&game, cage).expect("a world");
    w.lives = lives;
    w.score = score;
    w.health = health;
    w.globals = globals;
    mkboot::start_with(&mut w, cage, false)
        .expect("the named room starts without a second Game Start");
    assert_eq!(w.lives, 1.0, "and the room starts with that life");
    let mut r = Recording::default();
    for n in 0..60 {
        frame(&mut w, &mut r, &Input::empty(), (640, 480)).expect("frame runs");
        assert_eq!(w.lives, 1.0, "frame {n}: lives stay at 1");
        assert_eq!(w.score, 314.0, "frame {n}: no anticheat penalty");
        assert_eq!(
            w.live()
                .filter(|i| w
                    .objects
                    .get(i.object)
                    .map(|o| o.name.contains("Antihack"))
                    .unwrap_or(false))
                .count(),
            0,
            "frame {n}: no splash"
        );
    }
}
