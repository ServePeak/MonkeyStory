//! Who creates the Banana? Search the DnD creates AND the scripts.
use gmdata::fixtures::executable;

#[test]
fn banana_creator() {
    let Some(exe) = executable() else { return };
    let Ok((game, _)) = mkboot::load(&exe) else { return };
    for (i, o) in game.objects.iter().enumerate() {
        let Some(o) = o.as_ref() else { continue };
        for e in &o.events {
            for a in &e.actions {
                if a.name == "action_create_object" {
                    let target = a.str_params.first().cloned().unwrap_or_default();
                    if target == "1" || target == "Banana" {
                        println!("object {} '{}' event {}/{} DnD creates Banana", i, o.name, e.group, e.kind);
                    }
                }
                if a.code.contains("Banana") && a.code.contains("create") {
                    println!("object {} '{}' event {}/{} GML mention: {:?}", i, o.name, e.group, e.kind,
                        a.code.lines().filter(|l| l.contains("Banana")).take(2).collect::<Vec<_>>());
                }
            }
        }
    }
    for (i, s) in game.scripts.iter().enumerate() {
        let Some(s) = s.as_ref() else { continue };
        if s.source.contains("Banana") {
            println!("script {} mentions Banana: {:?}", i,
                s.source.lines().filter(|l| l.contains("Banana")).take(3).collect::<Vec<_>>());
        }
    }
    println!("done");
}
