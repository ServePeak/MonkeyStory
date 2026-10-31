//! The invert flag (+0x12) on the Monkey's and Stats' questions.
use gmdata::fixtures::executable;

#[test]
fn invert_flags() {
    let Some(exe) = executable() else { return };
    let Ok((game, _)) = mkboot::load(&exe) else { return };
    for slot in [0usize, 53] {
        if let Some(Some(o)) = game.objects.get(slot) {
            for e in &o.events {
                for a in &e.actions {
                    if a.name.starts_with("action_if_number") {
                        println!(
                            "obj {} event {}/{}: object={} value={} op={} invert={}",
                            slot, e.group, e.kind,
                            a.str_params.first().cloned().unwrap_or_default(),
                            a.str_params.get(1).cloned().unwrap_or_default(),
                            a.str_params.get(2).cloned().unwrap_or_default(),
                            a.invert
                        );
                    }
                }
            }
        }
    }
}
