//! Throwaway: render the cage HUD after the PROPER boot (Game Start included),
//! so the stats are initialized — the state the user actually plays in.
use gmgfx::renderer::FrameRenderer;
use gmrt::frame::{frame, Input};

#[test]
fn render_hud_after_game_start() {
    let exe = std::env::var("MONKEYSTORY_EXE")
        .unwrap_or("/Users/jia/Downloads/MonkeyStoryv400.exe".into());
    let (game, _s) = mkboot::load(std::path::Path::new(&exe)).unwrap();
    let cage = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Cage")
        .unwrap()
        .clone();
    let mut w = mkboot::world(&game, &cage).unwrap();
    mkboot::start(&mut w, &cage).unwrap();
    mkboot::game_start(&mut w).unwrap();
    for f in 0..120u32 {
        let mut r = FrameRenderer::capture(&w, 640, 550);
        r.textures = mkboot::textures(&game);
        frame(&mut w, &mut r, &Input::empty(), (1300, 550)).unwrap();
        if f == 119 {
            r.canvas.save_png("/tmp/hud_started.png", 1).unwrap();
            println!("saved /tmp/hud_started.png");
            let m = w.instances.iter().find(|i| i.object == 0).unwrap();
            for k in ["health", "maxhp", "fakehp", "MP", "MAXMP", "fakemp"] {
                println!("{k} = {:?}", m.vars.get(k));
            }
        }
    }
}
