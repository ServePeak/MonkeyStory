//! Throwaway: every draw_rectangle record (GML + DnD) with flags and args.
#[test]
fn dump_rect_records() {
    let exe = std::env::var("MONKEYSTORY_EXE").unwrap();
    let (game, _) = mkboot::load(std::path::Path::new(&exe)).expect("loads");
    for (oi, o) in game.objects.iter().enumerate() {
        let Some(o) = o else { continue };
        for e in &o.events {
            for a in &e.actions {
                if a.name == "action_draw_rectangle" {
                    println!(
                        "obj {} ({}) {}/{} f04={} f0c={} b16={} b20={} b24={} rel={} str={:?}",
                        oi, o.name, e.group, e.kind, a.f04, a.f0c,
                        a.bool16, a.bool20, a.bool24, a.relative, a.str_params
                    );
                }
            }
        }
    }
}
