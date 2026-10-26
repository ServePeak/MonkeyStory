//! Throwaway: print the Button object's mouse events and their actions.
#[test]
fn dump_button_code() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    for (idx, o) in game.objects.iter().enumerate() {
        let Some(o) = o else { continue };
        if o.name != "Button" { continue }
        for e in &o.events {
            println!("=== obj {} (slot {}) group {} kind {}", o.name, idx, e.group, e.kind);
            for a in &e.actions {
                println!("  action name={:?} code={:?}", a.name, a.code);
            }
        }
    }
}
