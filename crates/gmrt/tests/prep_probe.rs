#[test]
fn probe_prep_events() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    for (i, o) in game.objects.iter().enumerate() {
        let Some(o) = o else { continue };
        if o.name == "Prep" {
            for e in &o.events {
                println!("group {} kind {} actions {}", e.group, e.kind, e.actions.len());
                for a in &e.actions {
                    println!("   {} {:?}", a.name, a.str_params.iter().take(2).collect::<Vec<_>>());
                }
            }
        }
    }
}
