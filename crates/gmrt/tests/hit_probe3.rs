#[test]
fn probe_click_transition() {
    let path = std::env::var("MONKEYSTORY_EXE").expect("fixture present (G1: no vacuous skips)");
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    let slot = *game.room_order.first().unwrap_or(&0) as usize;
    let room = game.rooms[slot].as_ref().unwrap();
    let mut world = mkboot::world(&game, room).unwrap();
    mkboot::start(&mut world, room).unwrap();
    let mut renderer = gmrt::render::Recording::default();
    let mut click = gmrt::frame::Input::empty();
    click.mouse_x = 208.0; click.mouse_y = 300.0;
    click.mouse.push(0);
    click.mouse_pressed.push(0);
    gmrt::frame::frame(&mut world, &mut renderer, &click, (room.width, room.height)).unwrap();
    for i in 0..25 {
        gmrt::frame::frame(&mut world, &mut renderer, &gmrt::frame::Input::empty(), (room.width, room.height)).unwrap();
        if let Some(t) = world.room_change {
            println!("frame {}: room_change -> {}", i, t);
            return;
        }
    }
    println!("no room change in 25 frames");
}
