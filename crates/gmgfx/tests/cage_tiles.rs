use gmgfx::renderer::{FrameRenderer, ViewRect};
#[test]
fn render_cage_tiles_with_view() {
    let path = std::env::var("MONKEYSTORY_EXE").expect("fixture present (G1: no vacuous skips)");
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).unwrap();
    let room = game.rooms[0].as_ref().unwrap();
    let backgrounds = std::sync::Arc::new(mkboot::backgrounds(&game).into());
    let mut r = FrameRenderer::new(640, 550);
    // The game's view at frame ~80: probe the runtime's view.
    r.view = Some(ViewRect {
        x: 146,
        y: 0,
        w: 640,
        h: 550,
        px: 0.0,
        py: 0.0,
        sx: 1.0,
        sy: 1.0,
    });
    r.room(room.colour, &backgrounds);
    // Tiles ride in the draw pass now: replay them as the ops they become.
    for (x, y, bg, sx, sy, w, h, _) in mkboot::tiles(room) {
        r.op(&gmrt::draw::Op::Tile {
            bg,
            sx,
            sy,
            w,
            h,
            x: x as f64,
            y: y as f64,
        });
    }
    r.canvas.save_png("/tmp/cage_tiles_view.png", 1).unwrap();
    println!("wrote /tmp/cage_tiles_view.png");
}
