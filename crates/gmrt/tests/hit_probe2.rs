#[test]
fn probe_sprite_after_events() {
    let Ok(path) = std::env::var("MONKEYSTORY_EXE") else { return };
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    let slot = *game.room_order.first().unwrap_or(&0) as usize;
    let room = game.rooms[slot].as_ref().unwrap();
    let mut world = mkboot::world(&game, room).unwrap();
    mkboot::start(&mut world, room).unwrap();
    let mut renderer = gmrt::render::Recording::default();
    // Simulate the pointer entering and leaving the button, as a real
    // player's pointer does on the way to clicking: hover (208,300), then
    // away (400,100), then click at (208,300).
    let mut input = gmrt::frame::Input::empty();
    input.mouse_x = 208.0; input.mouse_y = 300.0;
    gmrt::frame::frame(&mut world, &mut renderer, &input, (room.width, room.height)).unwrap();
    input.mouse_x = 400.0; input.mouse_y = 100.0;
    gmrt::frame::frame(&mut world, &mut renderer, &input, (room.width, room.height)).unwrap();
    for i in world.live() {
        if i.id == 100001 {
            println!("Button after hover+leave: sprite {} bbox {:?}", world.sprite_of(i), world.bbox_of(i.id));
        }
    }
    // Click.
    let mut click = gmrt::frame::Input::empty();
    click.mouse_x = 208.0; click.mouse_y = 300.0;
    click.mouse.push(0);
    click.mouse_pressed.push(0);
    gmrt::frame::frame(&mut world, &mut renderer, &click, (room.width, room.height)).unwrap();
    gmrt::frame::frame(&mut world, &mut renderer, &gmrt::frame::Input::empty(), (room.width, room.height)).unwrap();
    let btn = world.live().find(|i| i.id == 100001);
    if let Some(i) = btn {
        println!("Button after click: sprite {} bbox {:?}", world.sprite_of(i), world.bbox_of(i.id));
    } else {
        println!("Button after click: GONE (destroyed)");
    }
    println!("room_change pending: {:?}", world.room_change);
}
