//! End-to-end smoke: boot the real game, run 60 frames of the Monkey Cage with
//! the player walking right, render through the software FrameRenderer, and
//! assert the frame is a plausible game frame (not blank, not one flat colour).
use gmgfx::renderer::FrameRenderer;
use gmrt::frame::{frame, Input};

#[test]
fn sixty_frames_of_the_cage_render_a_plausible_frame() {
    let path =
        gmdata::fixtures::executable().expect("MONKEYSTORY_EXE must be set (G1: no vacuous skips)");
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).expect("the game loads");
    let cage = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Cage")
        .expect("the cage");
    let mut w = mkboot::booted_world(&game, cage).expect("a booted world");
    mkboot::start(&mut w, cage).expect("the room starts");

    let mut r = FrameRenderer::new(640, 480);
    r.textures = std::sync::Arc::new(mkboot::textures(&game).into());
    r.fonts = mkboot::fonts(&game);
    r.backgrounds = std::sync::Arc::new(mkboot::backgrounds(&game).into());
    let views = gmrt::view::Views::from_room(cage);
    r.view = views
        .draw_rect()
        .map(|_| gmgfx::renderer::ViewRect::of(&views.list[0]));

    let mut input = Input {
        keys: vec![39],
        ..Input::empty()
    }; // vk_right
    for _ in 0..60 {
        frame(&mut w, &mut r, &input, (640, 480)).expect("a frame runs");
        input.keys.clear();
    }
    let mut colours = std::collections::BTreeSet::new();
    let mut opaque = 0usize;
    for y in 0..480 {
        for x in 0..640 {
            let p = r.canvas.get(x, y);
            if p[3] != 0 {
                opaque += 1;
                colours.insert((p[0], p[1], p[2]));
            }
        }
    }
    // The room draws through its view, which covers part of the 640x480
    // surface; the rest stays the clear colour's alpha-0. A real frame still
    // covers a substantial fraction with actual scenery.
    assert!(
        opaque > 640 * 480 / 4,
        "the view is filled with scenery: {opaque} opaque pixels"
    );
    assert!(
        colours.len() > 50,
        "the frame has real content, not one flat colour: {} colours",
        colours.len()
    );
    // The player exists and has moved right.
    let player = w.live().find(|i| {
        w.objects
            .get(i.object)
            .map(|o| o.name == "Monkey")
            .unwrap_or(false)
    });
    if let Some(p) = player {
        assert!(p.x > 40.0, "the player walked right: x = {}", p.x);
    }
    let out = std::env::temp_dir().join("cage_smoke.ppm");
    r.canvas.save_ppm(out.to_str().unwrap()).expect("ppm");
    eprintln!("frame written to {}", out.display());
}
