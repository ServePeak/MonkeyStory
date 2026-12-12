//! The title screen's own buttons: their object slots and their
//! recorded positions in the boot room — the input the flow needs.

use gmdata::fixtures::executable;

#[test]
fn title_screen_buttons() {
    let exe = executable().expect("fixture present (G1: no vacuous skips)");
    let (game, _stream) = mkboot::load(&exe).expect("fixture present (G1: no vacuous skips)");
    // The boot room = the room order's first entry.
    let slot = *game.room_order.first().expect("room order") as usize;
    let room = game
        .rooms
        .get(slot)
        .and_then(|r| r.as_ref())
        .expect("fixture present (G1: no vacuous skips)");
    println!(
        "boot room: {:?} ({} instances)",
        room.name,
        room.instances.len()
    );
    for inst in &room.instances {
        let obj_slot = inst.fields[2] as usize;
        let name = game
            .objects
            .get(obj_slot)
            .and_then(|o| o.as_ref().map(|o| o.name.clone()))
            .unwrap_or_else(|| format!("slot {obj_slot}"));
        println!(
            "  instance at ({}, {}) -> {} [{}]",
            inst.fields[0], inst.fields[1], name, obj_slot
        );
    }
}
