//! The anticheat gate must stay closed for a legit player: `draw.bars`' Begin
//! Step spawns Antihackr only when `lives < 1`. This is the regression the
//! 9x-splash symptom belonged to.
use gmrt::frame::{frame, Input};
use gmrt::render::Recording;

#[test]
fn the_anticheat_gate_stays_closed_over_many_frames() {
    let path = gmdata::fixtures::executable().expect("MONKEYSTORY_EXE must be set (G1: no vacuous skips)");
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).expect("load");
    let cage = game.rooms.iter().flatten().find(|r| r.name == "Monkey Cage").expect("cage");
    let mut w = mkboot::booted_world(&game, cage).expect("booted");
    mkboot::start(&mut w, cage).expect("start");
    assert_eq!(w.lives, 1.0, "the booted world starts a legit player");
    let mut r = Recording::default();
    let mut max_splashes = 0;
    for n in 0..120 {
        frame(&mut w, &mut r, &Input::empty(), (640, 480)).expect("frame runs");
        let splashes = w
            .live()
            .filter(|i| w.objects.get(i.object).map(|o| o.name.contains("Antihack")).unwrap_or(false))
            .count();
        max_splashes = max_splashes.max(splashes);
        assert_eq!(w.lives, 1.0, "frame {n}: lives stay at 1");
    }
    assert_eq!(max_splashes, 0, "the anticheat never spawned a splash");
    // And the score is not the -9999999 the anticheat writes.
    assert_eq!(w.score, 314.0, "the score is the XP zero point, not the penalty");
}
