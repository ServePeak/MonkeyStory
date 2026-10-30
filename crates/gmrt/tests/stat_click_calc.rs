//! The stat-alloc buttons' calc parity: click "MPUp" and assert the
//! game's own formula (`MAXMP += 10+2*(MPIncrease)`) ran through the
//! port's VM, along with the AP and apct decrements.

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;

#[test]
fn mpup_click_runs_the_game_formula() {
    let Some(exe) = gmdata::fixtures::executable() else { return };
    let (game, _stream) = match mkboot::load(std::path::Path::new(&exe)) {
        Ok(v) => v,
        Err(_) => return,
    };
    let slot = mkboot::room_slot(&game, "Monkey Story").expect("the boot room");
    let room = game.rooms[slot].as_ref().expect("a live slot");
    let mut world = mkboot::world(&game, room).expect("a world");

    // Object slots by name.
    let monkey_obj = world.objects.iter().position(|o| o.name == "Monkey").expect("Monkey");
    let mpup_obj = world.objects.iter().position(|o| o.name == "MPUp").expect("MPUp");
    let monkey = *world.of_object(monkey_obj).first().expect("a Monkey instance");
    let mpup = *world.of_object(mpup_obj).first().expect("an MPUp instance");

    // Seed the formula's inputs on Monkey.
    let m = world.get(monkey).unwrap();
    m.vars.insert("MPIncrease".into(), gmvm::value::Value::Real(5.0));
    m.vars.insert("MAXMP".into(), gmvm::value::Value::Real(100.0));
    m.vars.insert("baseMAXMP".into(), gmvm::value::Value::Real(100.0));
    m.vars.insert("AP".into(), gmvm::value::Value::Real(10.0));
    m.vars.insert("apct".into(), gmvm::value::Value::Real(60.0));

    // Position the MPUp button under the cursor; fire a Left Pressed.
    world.get(mpup).unwrap().x = 0.0;
    world.get(mpup).unwrap().y = 0.0;
    let input = Input {
        mouse_x: 0.0,
        mouse_y: 0.0,
        mouse: vec![0],
        mouse_pressed: vec![0],
        ..Input::empty()
    };
    let mut r = Recording::default();
    frame(&mut world, &mut r, &input, (640, 480)).expect("a frame");

    // The game's own formulas: MAXMP += 10+2*(MPIncrease) = +20;
    // baseMAXMP += 10; AP -= 1; apct -= 6.
    let m = world.get(monkey).unwrap();
    let maxmp = m.vars.get("MAXMP");
    let basemaxmp = m.vars.get("baseMAXMP");
    let ap = m.vars.get("AP");
    let apct = m.vars.get("apct");
    println!(
        "after the click: MAXMP {maxmp:?} baseMAXMP {basemaxmp:?} AP {ap:?} apct {apct:?}"
    );
    assert_eq!(maxmp, Some(&gmvm::value::Value::Real(120.0)), "the game's formula must run");
    assert_eq!(basemaxmp, Some(&gmvm::value::Value::Real(110.0)));
    assert_eq!(ap, Some(&gmvm::value::Value::Real(9.0)));
    assert_eq!(apct, Some(&gmvm::value::Value::Real(54.0)));
}
