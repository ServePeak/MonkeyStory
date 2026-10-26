#[test]
fn probe_inputname_objects() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    for (slot, o) in game.objects.iter().enumerate() {
        let Some(o) = o else { continue };
        if !matches!(o.name.as_str(), "Playbutton" | "namewrite" | "namemonkey" | "Dicerr") { continue }
        for e in &o.events {
            for a in &e.actions {
                println!("obj {} g{} k{} {} f72={} params={:?}",
                    o.name, e.group, e.kind, a.name, a.field72,
                    a.str_params.iter().take(3).collect::<Vec<_>>());
            }
        }
    }
}
