//! Print one object's decoded event actions, e.g.
//! `dump_object_event MPUp 3 0` — used to check what an event actually does.
fn main() {
    let mut args = std::env::args().skip(1);
    let name = args.next().expect("object name");
    let group: u32 = args.next().expect("group").parse().expect("group");
    let kind: i32 = args.next().expect("kind").parse().expect("kind");
    let path = std::env::var("MONKEYSTORY_EXE").expect("MONKEYSTORY_EXE");
    let (game, _) = mkboot::load(std::path::Path::new(&path)).unwrap();
    let slot = game
        .objects
        .iter()
        .position(|o| o.as_ref().map(|d| d.name.as_str()) == Some(name.as_str()))
        .expect("object");
    let def = game.objects[slot].as_ref().unwrap();
    println!("{} slot {slot}", def.name);
    for e in def.events.iter() {
        println!("event {}/{}: {} actions", e.group, e.kind, e.actions.len());
        if e.group == group && e.kind == kind {
            for a in e.actions.iter() {
                println!("  [{}] code={:?}", a.name, a.code);
                println!(
                    "      ints {:?} strs {:?} target {} rel {} bool16 {} bool20 {} bool24 {} negate {} invert {}",
                    a.int_params, a.str_params, a.field72, a.relative,
                    a.bool16, a.bool20, a.bool24, a.negate, a.invert
                );
            }
        }
    }
}
