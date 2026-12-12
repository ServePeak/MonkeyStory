//! What do the title screen's buttons do? Print the Left Pressed
//! actions of the title room's clickable objects, from the game's
//! own records.

use gmdata::fixtures::executable;

#[test]
fn title_button_actions() {
    let exe = executable().expect("fixture present (G1: no vacuous skips)");
    let (game, _stream) = mkboot::load(&exe).expect("fixture present (G1: no vacuous skips)");
    // The title room's clickable objects: Button (21), Load (94),
    // Creditsbutton (210), Quitgammm (641).
    for slot in [21usize, 94, 210, 641] {
        let Some(o) = game.objects.get(slot).and_then(|o| o.as_ref()) else {
            continue;
        };
        println!("=== {} (slot {slot}) ===", o.name);
        for e in &o.events {
            for a in &e.actions {
                println!(
                    "  event {}/{} action {:?} rel={} ints {:?} strs {:?} code {}b",
                    e.group,
                    e.kind,
                    a.name,
                    a.relative,
                    a.int_params,
                    a.str_params,
                    a.code.len()
                );
                for line in a.code.lines().take(8) {
                    println!("    {}", line);
                }
            }
        }
    }
}
