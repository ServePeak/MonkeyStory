#[test]
fn find_random_calls() {
    let exe = std::env::var("MONKEYSTORY_EXE").unwrap();
    let (game, _) = mkboot::load(std::path::Path::new(&exe)).unwrap();
    for s in game.scripts.iter().flatten() {
        for n in ["randomize()", "random_set_seed", "random_get_seed", "random_range", "irandom_range", "random(", "irandom("] {
            if s.source.contains(n) {
                println!("script {} calls {}", s.name, n);
            }
        }
    }
    for (oi, o) in game.objects.iter().enumerate() {
        let Some(o) = o else { continue };
        for e in &o.events {
            for a in &e.actions {
                for n in ["randomize()", "random_set_seed", "random_range", "irandom_range", "irandom("] {
                    if a.code.contains(n) {
                        println!("obj {} ({}) ev {}/{} calls {}", oi, o.name, e.group, e.kind, n);
                    }
                }
            }
        }
    }
}
