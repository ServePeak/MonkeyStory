//! Which room's creation code (or instances) references object 57 (MPUp)?
use gmdata::fixtures::executable;

#[test]
fn mpup_rooms() {
    let Some(exe) = executable() else { return };
    let Ok((game, _)) = mkboot::load(&exe) else { return };
    for (idx, r) in game.rooms.iter().enumerate() {
        if let Some(r) = r {
            let static_n = r.instances.iter().filter(|i| i.fields[2] == 57).count();
            let in_code = r.creation_code.contains("57");
            if static_n > 0 || in_code {
                println!(
                    "room {} '{}' static={} code57={} code[:120]={:?}",
                    idx, r.name, static_n, in_code,
                    r.creation_code.chars().take(120).collect::<String>()
                );
            }
        }
    }
}
