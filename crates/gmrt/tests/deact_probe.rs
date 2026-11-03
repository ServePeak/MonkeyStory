#[test]
fn find_deactivate_usage() {
    let exe = std::env::var("MONKEYSTORY_EXE").unwrap();
    let (game, _) = mkboot::load(std::path::Path::new(&exe)).unwrap();
    for (oi, o) in game.objects.iter().enumerate() {
        let Some(o) = o else { continue };
        for e in &o.events {
            for a in &e.actions {
                if a.code.contains("deactivate") || a.code.contains("activate") {
                    println!("obj {} ({}) ev {}/{}: {}", oi, o.name, e.group, e.kind, a.code.lines().filter(|l| l.contains("activate")).take(2).collect::<Vec<_>>().join(" ; "));
                }
            }
        }
    }
    for s in game.scripts.iter().flatten() {
        if s.source.contains("deactivate") {
            println!("script {}: {}", s.name, s.source.lines().filter(|l| l.contains("activate")).take(2).collect::<Vec<_>>().join(" ; "));
        }
    }
}
