#[test]
fn boot_room_probe() {
    use gmgfx::renderer::{FrameRenderer, ViewRect};
    use gmrt::frame::{frame, Input};
    let exe = std::env::var("MONKEYSTORY_EXE")
        .or_else(|_| std::env::var("MONKEY_STORY_EXE"))
        .unwrap_or_else(|_| "/Users/jia/Downloads/MonkeyStoryv400.exe".into());
    let (game, _) = mkboot::load(std::path::Path::new(&exe)).expect("load");
    let slot = game.room_order[0];
    let room = game.rooms[slot as usize].as_ref().unwrap();
    println!("boot room: slot {} name {:?}", slot, room.name);
    println!("size {}x{} colour {:08x}", room.width, room.height, room.colour);
    for (i, b) in room.backgrounds.iter().enumerate() {
        println!("  bg[{}] enabled {} fg {} index {}", i, b.enabled, b.foreground, b.background);
    }
    println!("instances: {}", room.instances.len());
    let mut w = mkboot::world(&game, room).expect("a world");
    mkboot::start(&mut w, room).expect("the boot room starts");
    mkboot::game_start(&mut w).expect("game start runs");
    let views = gmrt::view::Views::from_room(room);
    let (sw, sh) = views.surface(room.width, room.height);
    let mut r = FrameRenderer::capture(&w, sw, sh);
    r.textures = boot_textures(&game);
    r.view = views.draw_rect().map(|_| ViewRect::of(&views.list[0]));
    let backgrounds = boot_backgrounds(&game);
    println!("backgrounds loaded: {}", backgrounds.len());
    for idx in [5u32, 91] {
        match backgrounds.get(&idx) {
            Some(t) => println!("  bg slot {idx}: {}x{}", t.width, t.height),
            None => println!("  bg slot {idx}: MISSING"),
        }
    }
    r.room(room.colour, &mkboot::tiles(room), &backgrounds);
    r.layers(true, &room.backgrounds, &backgrounds, (room.width, room.height));
    let c = &r.canvas;
    let nonclear = count_clear(c);
    println!("after layers: non-clear {nonclear} of {}", c.pixels.len() / 4);
    frame(&mut w, &mut r, &Input::empty(), (room.width, room.height)).expect("frame");
    let c2 = &r.canvas;
    println!("after 1 frame: non-clear {}", count_clear(c2));
    c2.save_ppm("/tmp/probe_final.ppm").expect("ppm");
    println!("written /tmp/probe_final.ppm");
}

fn boot_textures(g: &mkboot::Game) -> std::collections::BTreeMap<i32, Vec<gmgfx::texture::Texture>> {
    mkboot::textures(g)
}

fn boot_backgrounds(g: &mkboot::Game) -> std::collections::BTreeMap<u32, gmgfx::texture::Texture> {
    mkboot::backgrounds(g)
}

fn count_clear(c: &gmgfx::canvas::Canvas) -> usize {
    c.pixels
        .chunks_exact(4)
        .filter(|p| [p[0], p[1], p[2], p[3]] != [0xc0, 0xc0, 0xc0, 0xff])
        .count()
}
