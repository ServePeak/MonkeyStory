//! Throwaway: dump object names + event shapes to target the sweep.
#[test]
fn dump_names() {
    let path = gmdata::fixtures::executable().expect("MONKEYSTORY_EXE");
    let (game, _) = mkboot::load(std::path::Path::new(&path)).expect("loads");
    for (i, o) in game.objects.iter().enumerate() {
        if let Some(o) = o {
            let evs: Vec<String> = o.events.iter().map(|e| format!("{}/{}", e.group, e.kind)).collect();
            println!("{i} {} [{}]", o.name, evs.join(" "));
        }
    }
}
