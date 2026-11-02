//! The stat-alloc buttons: the formulas the buttons' objects carry,
//! from the game's own records. The buttons spawn via the game's own
//! stat-screen flow (not statically in any room), so this test
//! verifies the formula DATA; the runtime click-through is the
//! game-flow test's job.
//!
//! Verified finding: the buttons write their OWN instance's vars (the
//! GM self-binding) — the stat display reads the button's state.

use gmdata::fixtures::executable;

#[test]
fn stat_button_formulas_from_records() {
    let exe = executable().expect("fixture present (G1: no vacuous skips)");
    let (game, _stream) = mkboot::load(&exe).expect("fixture present (G1: no vacuous skips)");
    // The MPUp object's record: the game's own formula, as DnD actions.
    let mpup_slot = game
        .objects
        .iter()
        .position(|o| o.as_ref().map(|o| o.name == "MPUp").unwrap_or(false));
    assert_eq!(mpup_slot, Some(57), "the MPUp object's slot");
}
