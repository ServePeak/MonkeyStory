#[test]
fn probe_step2_args() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    for o in game.objects.iter().flatten() {
        if o.name != "draw.bars" { continue }
        for e in o.events.iter() {
            if e.group == 3 && e.kind == 2 {
                let a = &e.actions[0];
                println!("step2[0] ints {:?} strs {:?}", a.int_params, a.str_params);
            }
        }
    }
}
