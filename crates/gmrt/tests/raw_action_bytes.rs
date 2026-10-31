//! The stat buttons' allocate handlers (6/7): the formulas verbatim.
use gmdata::fixtures::executable;

#[test]
fn stat_button_formulas() {
    let Some(exe) = executable() else { return };
    let Ok((game, _)) = mkboot::load(&exe) else { return };
    for (slot, o) in game.objects.iter().enumerate() {
        let Some(o) = o.as_ref() else { continue };
        let names = ["MPUp", "HP Up", "attkup", "defup", "magicup", "mdefup", "accup", "avoidup"];
        if !names.contains(&o.name.as_str()) { continue }
        for e in &o.events {
            if e.group == 6 && e.kind == 7 {
                for a in &e.actions {
                    println!("{} ({}) {}/{} {} f0c={} applies={} rel={} strs={:?} ints={:?}",
                        o.name, slot, e.group, e.kind, a.name, a.f0c, a.field72, a.relative,
                        a.str_params.iter().take(4).collect::<Vec<_>>(),
                        a.int_params.iter().take(4).collect::<Vec<_>>());
                }
            }
        }
    }
}
