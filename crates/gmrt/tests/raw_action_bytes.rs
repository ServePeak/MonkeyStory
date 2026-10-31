//! The MPUp's (57) Step Begin (3/1) actions - the self-killer.
use gmdata::fixtures::executable;

#[test]
fn mpup_step_begin() {
    let Some(exe) = executable() else { return };
    let Ok((game, _)) = mkboot::load(&exe) else { return };
    if let Some(Some(mpup)) = game.objects.get(57) {
        for e in &mpup.events {
            println!("event {}/{}: {} actions", e.group, e.kind, e.actions.len());
            for a in &e.actions {
                println!(
                    "  {} f04={} f08={} f0c={} applies={} rel={} strs={:?} ints={:?} code={:?}",
                    a.name, a.f04, a.f08, a.f0c, a.field72, a.relative,
                    a.str_params.iter().take(4).collect::<Vec<_>>(),
                    a.int_params.iter().take(4).collect::<Vec<_>>(),
                    a.code.chars().take(80).collect::<String>()
                );
            }
        }
    }
}
