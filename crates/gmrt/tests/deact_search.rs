//! Throwaway: every action mentioning object 680 (Antihackr), full params.
#[test]
fn find_680() {
    let exe = std::env::var("MONKEYSTORY_EXE").unwrap();
    let (game, _) = mkboot::load(std::path::Path::new(&exe)).expect("loads");
    for (oi, o) in game.objects.iter().enumerate() {
        let Some(o) = o else { continue };
        for e in &o.events {
            for a in &e.actions {
                if a.code.contains("680") || a.str_params.iter().any(|s| s.contains("680")) {
                    println!("=== obj {} ({}) event {}/{} f04={} f0c={} name={}", oi, o.name, e.group, e.kind, a.f04, a.f0c, a.name);
                    for (i, sp) in a.str_params.iter().enumerate() {
                        println!("  str[{}]: {:?}", i, sp);
                    }
                    if !a.code.is_empty() {
                        println!("  code: {:?}", a.code);
                    }
                }
            }
        }
    }
}
