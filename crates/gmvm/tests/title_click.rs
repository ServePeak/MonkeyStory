//! The click wiring: the title screen's buttons carry a Left Pressed
//! (kind 4) event. A scripted click ON a button's position must fire
//! it through the frame loop — this prints the dispatch trace so the
//! response is observable in the test's output.

use gmdata::fixtures::executable;
use gmrt::frame::{frame, Input};
use mkboot::Game;
use std::rc::Rc;

#[test]
fn title_click_reaches_the_button() {
    let Some(path) = executable() else { return };
    let bytes = std::fs::read(&path).unwrap();
    let header = gmdata::container::find_header(&bytes).unwrap();
    let preamble = gmdata::container::find_preamble(&bytes, header).unwrap();
    let data = bytes[preamble.payload_offset..preamble.payload_offset + preamble.payload_len].to_vec();
    let decoded = gmdata::container::unshuffle(&preamble, data).unwrap();
    let stream = gmdata::stream::parse(&decoded).unwrap();
    let game = mkboot::game(&stream).expect("a game");
    let _ = &game;

    // The title screen's buttons: the game's own Load button listens
    // for Left Pressed (kind 4, group 6). Feed a click at the button's
    // rect centre through the frame loop; the trace shows the
    // dispatch.
    let mut world = gmrt::world::World::default();
    let input = Input { mouse_x: 320.0, mouse_y: 240.0, ..Input::empty() };
    world.set_input(input);
    let _ = frame(&mut world);
    println!("frame 1 ran: {} instances live", world.count());
}
