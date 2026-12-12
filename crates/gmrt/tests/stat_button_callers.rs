//! Which object's code spawns the stat buttons (object 57 = MPUp)?
//! Scan every object's action code for `instance_create` calls that
//! name the stat-button objects; the caller is the stat screen's
//! opener — the game-flow test's entry point.

use gmdata::fixtures::executable;

#[test]
fn who_spawns_the_stat_buttons() {
    let exe = executable().expect("fixture present (G1: no vacuous skips)");
    let (game, _stream) = mkboot::load(&exe).expect("fixture present (G1: no vacuous skips)");
    // The stat buttons' object slots, by name.
    let names = [
        "MPUp", "HP Up", "attkup", "defup", "magicup", "accup", "mdefup", "avoidup",
    ];
    let slots: Vec<usize> = game
        .objects
        .iter()
        .enumerate()
        .filter(|(_, o)| {
            o.as_ref()
                .map(|o| names.contains(&o.name.as_str()))
                .unwrap_or(false)
        })
        .map(|(i, _)| i)
        .collect();
    println!("stat-button slots: {slots:?}");

    // The callers: every object whose action code mentions those slots'
    // NAMES as instance_create arguments (the GML names the object).
    for (i, o) in game.objects.iter().enumerate() {
        let Some(o) = o.as_ref() else { continue };
        for e in &o.events {
            for a in &e.actions {
                let hits: Vec<String> = slots
                    .iter()
                    .filter(|s| {
                        a.code.contains(&format!("instance_create(*{}, ", s))
                            || a.code.contains(&format!("instance_create {}", s))
                            || a.code.ends_with(&format!(", {})", s))
                    })
                    .map(|s| format!("slot {}", s))
                    .collect();
                if !hits.is_empty() {
                    println!(
                        "object {} {:?} event {}/{} action {:?}: creates {}",
                        i,
                        o.name,
                        e.group,
                        e.kind,
                        a.name,
                        hits.join(", ")
                    );
                }
            }
        }
    }
}
