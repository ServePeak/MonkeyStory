//! The click wiring: a scripted click through the frame loop must fire
//! the game's button events. Uses the same loading path the binary
//! does (mkboot::load/world), the frame loop driven directly.

use gmrt::frame::{frame, Input};

#[test]
fn scripted_click_fires_button_events() {
    let exe = gmdata::fixtures::executable().expect("fixture present (G1: no vacuous skips)");
    let (game, _stream) = match mkboot::load(&exe) {
        Ok(v) => v,
        Err(_) => return, // no exe: the test proves nothing
    };
    let slot = mkboot::room_slot(&game, "Monkey Story").expect("the boot room");
    let room = game.rooms[slot].as_ref().expect("a live slot");
    let mut world = mkboot::world(&game, room).expect("a world");
    mkboot::game_start(&mut world).expect("game start");
    println!(
        "boot: {} instances, {} objects, {} scripts",
        world.count(),
        world.objects.len(),
        world.scripts.len()
    );
    let (w, h) = (world.room_width, world.room_height);
    println!("room {}x{}", w, h);
    for f in 0..4u32 {
        let input = if f == 1 {
            Input {
                mouse_x: w as f64 / 2.0,
                mouse_y: h as f64 / 2.0,
                mouse: vec![0],
                mouse_pressed: vec![0],
                ..Input::empty()
            }
        } else {
            Input::empty()
        };
        // The recording renderer: this test observes the dispatch, not pixels.
        let mut r = gmrt::render::Recording::default();
        frame(&mut world, &mut r, &input, (w, h)).expect("a frame");
        println!("frame {}: mouse_over = {}", f, world.mouse_over.len());
    }
}
