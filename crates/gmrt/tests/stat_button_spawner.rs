//! Which object's or script's GML spawns object slot 57 (MPUp)?
//! Search the game's own GML — every script's source and every
//! object's action code — for `instance_create(..., 57)`.

use gmdata::fixtures::executable;

#[test]
fn find_stat_button_spawner() {
    let exe = executable().expect("fixture present (G1: no vacuous skips)");
    let (game, _stream) = mkboot::load(&exe).expect("fixture present (G1: no vacuous skips)");
    let slots: Vec<usize> = (56..=63).collect();
    for (i, s) in game.scripts.iter().enumerate() {
        if let Some(s) = s.as_ref() {
            for slot in &slots {
                if s.source.contains(&format!("instance_create(*{},", slot))
                    || s.source.contains(&format!(
                        "

instance_create({},",
                        slot
                    ))
                {
                    println!("script {i} {:?} spawns slot {}", s.name, slot);
                }
            }
        }
    }
    for (i, o) in game.objects.iter().enumerate() {
        let Some(o) = o.as_ref() else { continue };
        for e in &o.events {
            for a in &e.actions {
                for slot in &slots {
                    if a.code.contains(&format!("instance_create(*{},", slot))
                        || a.code.contains(&format!("instance_create({},", slot))
                    {
                        println!(
                            "object 

{} {:?} event {}/{} spawns slot {}",
                            i, o.name, e.group, e.kind, slot
                        );
                    }
                }
            }
        }
    }
}
