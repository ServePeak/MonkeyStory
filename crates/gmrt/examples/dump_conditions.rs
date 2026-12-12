//! Every `action_if_variable` / `action_if_number` record in the game, to
//! settle what the comparison codes mean from the data itself.
use std::collections::BTreeMap;

fn main() {
    let path = std::env::var("MONKEYSTORY_EXE").expect("MONKEYSTORY_EXE");
    let (game, _) = mkboot::load(std::path::Path::new(&path)).unwrap();
    let mut seen: BTreeMap<(String, u32, String, String, bool), usize> = BTreeMap::new();
    for (slot, object) in game.objects.iter().enumerate() {
        let Some(def) = object else { continue };
        for event in def.events.iter() {
            for a in event.actions.iter() {
                if a.name != "action_if_variable" && a.name != "action_if_number" {
                    continue;
                }
                let key = (
                    format!("{}:{slot}", a.name),
                    *a.int_params.get(2).unwrap_or(&99),
                    a.str_params.first().cloned().unwrap_or_default(),
                    format!(
                        "{:?} op3={:?}",
                        a.str_params.get(1).cloned().unwrap_or_default(),
                        a.str_params.get(2)
                    ),
                    a.negate,
                );
                *seen.entry(key).or_default() += 1;
            }
        }
    }
    for ((name, op, var, value, negate), count) in &seen {
        println!("{name:<22} op={op} {var:?} ? {value:?} negate={negate}  ×{count}");
    }
}
