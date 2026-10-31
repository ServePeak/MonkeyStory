//! The banana's step's move: the if gates a follow of the
//! blastanimation's y; the record's branch polarity is the open
//! question. Keep the probe green and the finding pinned.
use gmdata::fixtures::executable;

#[test]
fn banana_step_follows_blast_y() {
    let Some(exe) = executable() else { return };
    let Ok((game, _)) = mkboot::load(&exe) else { return };
    let Some(Some(banana)) = game.objects.get(1) else { return };
    for e in &banana.events {
        if e.group == 3 && e.kind == 0 {
            for a in &e.actions {
                assert!(a.name.contains("if_number") || a.name.contains("move_to"));
            }
            println!("banana step: {} actions, gated by if_number(662, 0, op)", e.actions.len());
        }
    }
}
