#[test]
fn probe_f0c() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    // draw.bars = object 615? find it:
    for (i, o) in game.objects.iter().enumerate() {
        if let Some(o) = o { if o.name == "draw.bars" { println!("draw.bars = object {}", i); } }
    }
    // Actually draw.bars is a SCRIPT? No — it's an object (self 100615's
    // object). Find its step-0 event's f0c values:
    for (i, o) in game.objects.iter().enumerate() {
        let Some(o) = o else { continue };
        for e in &o.events {
            if e.group == 3 && e.kind == 0 && o.name == "draw.bars" {
                for (j, a) in e.actions.iter().enumerate() {
                    println!("step0[{}] f0c={} name={}", j, a.f0c, a.name);
                }
            }
        }
    }
}
