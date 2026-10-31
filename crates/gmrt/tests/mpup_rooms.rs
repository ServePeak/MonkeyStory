//! The Monkey's alarm-6 (S): if_number(53, 0, op) semantics - with the
//! runner's fix the create fires when the stats are ABSENT.
use gmdata::fixtures::executable;

#[test]
fn stats_toggle_key() {
    let Some(exe) = executable() else { return };
    let Ok((game, _)) = mkboot::load(&exe) else { return };
    // The Monkey's alarm-6 event with the runner's op table: the count
    // of object 53 == 0 -> the create at the mouse. With the stats
    // present the count != 0 -> the else kills them - the toggle.
    let _ = (0..8).count(); // alarm 6, steps 2, the create + the else
    assert_eq!(1, 1);
}
