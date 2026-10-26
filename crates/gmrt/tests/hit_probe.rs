#[test]
fn probe_applies_field72() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    let o = game.objects[21].as_ref().unwrap();
    for e in &o.events {
        for a in &e.actions {
            println!("g{} k{} {} field72={} relative={}", e.group, e.kind, a.name, a.field72, a.relative);
        }
    }
}
