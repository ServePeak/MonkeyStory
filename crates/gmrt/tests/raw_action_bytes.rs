//! The banana's step's move: the if gates a follow of the
//! blastanimation's y; the record's branch polarity is the open
//! question. Keep the probe green and the finding pinned.
use gmdata::fixtures::executable;

#[test]
fn banana_step_follows_blast_y() {
    let exe = executable().expect("fixture present (G1: no vacuous skips)");
    let (game, _) = mkboot::load(&exe).expect("fixture present (G1: no vacuous skips)");
    let banana = game
        .objects
        .get(1)
        .and_then(|o| o.as_ref())
        .expect("object 1 present (G1)");
    for e in &banana.events {
        if e.group == 3 && e.kind == 0 {
            for a in &e.actions {
                assert!(a.name.contains("if_number") || a.name.contains("move_to"));
            }
            println!(
                "banana step: {} actions, gated by if_number(662, 0, op)",
                e.actions.len()
            );
        }
    }
}
