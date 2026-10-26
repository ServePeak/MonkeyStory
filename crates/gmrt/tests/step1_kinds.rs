#[test]
fn probe_step1_kinds() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    let o = game.objects[69].as_ref().unwrap();
    for e in &o.events {
        if e.group == 3 && e.kind == 1 {
            for (j, a) in e.actions.iter().enumerate().take(20) {
                println!("step1[{}] f0c={} name={}", j, a.f0c, a.name);
            }
        }
    }
}
