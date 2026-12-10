#[test]
fn boot_room_probe() {
    use gmgfx::renderer::{FrameRenderer, ViewRect};
    use gmrt::frame::{frame, Input};
    let exe = std::env::var("MONKEYSTORY_EXE")
        .or_else(|_| std::env::var("MONKEY_STORY_EXE"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| gmdata::fixtures::executable().expect("MONKEYSTORY_EXE (or the repo-local exe)"));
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
    let views = gmrt::view::Views::from_room(room);
    let (sw, sh) = views.surface(room.width, room.height);
    let mut r = FrameRenderer::capture(&w, sw, sh);
    r.textures = std::sync::Arc::new(mkboot::textures(&game).into());
    for inst in w.live() {
        let spr = w.sprite_of(inst);
        let has_draw = w
            .objects
            .get(inst.object as usize)
            .map(|d| !d.actions_for(8, 0).is_empty())
            .unwrap_or(false);
        let tex_ok = r.textures.get(&spr).map(|f| !f.is_empty()).unwrap_or(false);
        println!("live inst id={} obj={} spr={} draw={} tex={}", inst.id, inst.object, spr, has_draw, tex_ok);
    }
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
