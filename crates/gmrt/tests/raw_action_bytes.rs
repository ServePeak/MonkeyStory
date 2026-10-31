//! Dump the raw bytes around the Monkey's alarm-6 question action.
use gmdata::fixtures::executable;

#[test]
fn raw_bytes() {
    let Some(exe) = executable() else { return };
    let Ok((game, _)) = mkboot::load(&exe) else { return };
    if let Some(Some(monkey)) = game.objects.get(0) {
        for e in &monkey.events {
            if e.group == 2 && e.kind == 6 {
                for a in &e.actions {
                    println!("name={:?} f04={} f08={} f0c={} bool16={} bool20={} bool24={} field28={} code_len={}",
                        a.name, a.f04, a.f08, a.f0c, a.bool16, a.bool20, a.bool24, a.field28, a.code.len());
                }
            }
        }
    }
}
