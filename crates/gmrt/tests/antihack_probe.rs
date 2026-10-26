#[test]
fn probe_object_numbers() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    for (i, o) in game.objects.iter().enumerate() {
        if let Some(o) = o {
            if o.name == "Antihackr" { println!("Antihackr is object {}", i); }
        }
    }
}
