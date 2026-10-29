// Probe: what does the boot room's world draw per frame, and when?
// (Instrumented copy of the replay loop from oracle_frame.rs.)
use gmgfx::canvas::Canvas;
use gmgfx::renderer::{FrameRenderer, ViewRect};
use gmrt::frame::{frame, Input};
use gmrt::world::World;

fn main() {
    let exe = std::env::var("MONKEYSTORY_EXE").unwrap_or_else(|_| "/Users/jia/Downloads/MonkeyStoryv400.exe".into());
    let (game, _) = mkboot::load(std::path::Path::new(&exe)).expect("load");
    // The boot room: the room-order array's first entry.
    let slot = game.room_order[0];
    let room = game.rooms[slot as usize].as_ref().expect("room");
    println!("boot room: slot {slot} name {:?}", room.name);
    let mut w = mkboot::world(&game, room).expect("world");
    mkboot::start(&mut w, room).expect("start");
    println!("instances after start: {}", w.live().count());
    for id in w.live() { if let Some(r) = w.get_ref(id) { println!("  inst id {id} obj {} at {},{} visible {}", r.object, r.x, r.y, r.visible); } }
    let views = gmrt::view::Views::from_room(room);
    let (sw, sh) = views.surface(room.width, room.height);
    let mut r = FrameRenderer::capture(&w, sw, sh);
    r.textures = mkboot::textures(&game);
    r.view = views.draw_rect().map(|_| ViewRect::of(&views.list[0]));
    let bgs = mkboot::backgrounds(&game);
    // Paint the room's own layers once, as the shell does at boot.
    r.layers(true, &room.backgrounds, &bgs, (room.width, room.height));
    let canvas = &r.canvas;
    println!("canvas after layers: {}x{} px[0]={:?}", canvas.width, canvas.height, {let p = &canvas.pixels; [p[0], p[1], p[2], p[3]]});
    frame(&mut w, &mut r, &Input::empty(), (room.width, room.height)).expect("frame");
    println!("canvas after 1 frame: px[0]={:?}", {let p = &r.canvas.pixels; [p[0], p[1], p[2], p[3]]});
    println!("live after 1 frame: {}", w.live().count());
    // What draw ops did frame 1 record? (draw record is per-frame)
    println!("draw ops after 1 frame: {}", w.draw.ops.len());
    let p = &r.canvas.pixels;
    let mut grey = 0usize; let mut other = 0usize;
    for px in p.chunks_exact(4) { if px[0]==0xc0 && px[1]==0xc0 && px[2]==0xc0 { grey += 1 } else { other += 1 } }
    println!("canvas after 1 frame: grey {grey} other {other} of {}", grey+other);
}
