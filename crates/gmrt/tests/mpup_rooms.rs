//! The Monkey's Key Press 9/83 (S): its full action chain - the
//! conditions guarding the stats toggle.
use gmdata::fixtures::executable;

#[test]
fn stats_toggle_key() {
    let Some(exe) = executable() else { return };
    let Ok((game, _)) = mkboot::load(&exe) else { return };
    let Some(Some(monkey)) = game.objects.get(0) else { return };
    for e in &monkey.events {
        if e.group == 9 && e.kind == 83 {
            for a in &e.actions {
                println!(
                    "9/83 {} f04={} rel={} code {}b strs={:?} ints={:?}",
                    a.name, a.f04, a.relative, a.code.len(), a.str_params, a.int_params
                );
                for line in a.code.lines().take(10) {
                    println!("  {}", line);
                }
            }
        }
    }
    println!("done");
}
