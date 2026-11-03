//! Throwaway diagnostic sweep (user-reported: fall-through, enemy teleport,
//! HUD bars, lag). Drives the REAL flow with REAL gameplay input (held right,
//! periodic jumps) and records everything in one pass.

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
use std::time::Instant;

fn load_game() -> mkboot::Game {
    let path = gmdata::fixtures::executable().expect("MONKEYSTORY_EXE");
    mkboot::load(std::path::Path::new(&path)).expect("loads").0
}

fn click_button(world: &mut gmrt::world::World, name: &str) -> bool {
    let hit = world.instances.iter().find(|i| {
        world.objects.get(i.object).map(|o| o.name.eq_ignore_ascii_case(name)).unwrap_or(false)
    });
    let Some(btn) = hit else { return false };
    let (x, y) = (btn.x, btn.y);
    let input = Input { mouse_x: x + 2.0, mouse_y: y + 2.0, mouse: vec![0], mouse_pressed: vec![0], ..Input::empty() };
    let mut r = Recording::default();
    frame(world, &mut r, &input, (640, 480)).expect("click frame");
    true
}

fn drain(world: &mut gmrt::world::World, frames: u32) -> Option<i32> {
    for _ in 0..frames {
        let input = Input::empty();
        let mut r = Recording::default();
        frame(world, &mut r, &input, (640, 480)).expect("frame");
        if let Some(next) = world.room_change.take() { return Some(next); }
    }
    None
}

fn enter_room(game: &mkboot::Game, world: &gmrt::world::World, index: i32) -> gmrt::world::World {
    let room = game.rooms[index as usize].as_ref().expect("room").clone();
    let mut w = mkboot::world(game, &room).expect("world");
    w.current_room = Some(index);
    w.score = world.score; w.lives = world.lives; w.health = world.health;
    w.globals = world.globals.clone();
    mkboot::start(&mut w, &room).expect("start");
    w
}

fn var(world: &gmrt::world::World, id: i32, name: &str) -> f64 {
    world.get_ref(id).and_then(|i| i.vars.get(name))
        .and_then(|v| match v { gmvm::value::Value::Real(x) => Some(*x), _ => None })
        .unwrap_or(f64::NAN)
}

#[test]
fn sweep_gameplay() {
    let game = load_game();
    let mut world = {
        let room0 = game.rooms[game.room_order[0] as usize].as_ref().unwrap().clone();
        let mut w = mkboot::world(&game, &room0).unwrap();
        w.current_room = Some(game.room_order[0] as i32);
        mkboot::start(&mut w, &room0).unwrap();
        mkboot::game_start(&mut w).unwrap();
        w
    };
    assert!(click_button(&mut world, "Button"), "title play button");
    let next = drain(&mut world, 60).expect("to Inputname");
    let mut world = enter_room(&game, &world, next);
    assert!(click_button(&mut world, "Playbutton"), "Inputname play button");
    let next = drain(&mut world, 120).expect("to cage");
    eprintln!("entered room {} ({})", next, game.rooms[next as usize].as_ref().unwrap().name);
    let mut world = enter_room(&game, &world, next);

    let monkey = world.instances.iter().find(|i| i.object == 0).map(|i| i.id).expect("monkey");
    let mut player: Vec<(u32, f64, f64, f64, f64, f64, f64)> = Vec::new(); // f,x,y,vspeed,fakehp,fakemp,gravity
    let mut enemies: Vec<(u32, i32, u32, f64, f64)> = Vec::new(); // f, id, obj, x, y
    let mut frame_ms: Vec<(u32, f64)> = Vec::new();
    let mut spawns: Vec<(u32, u32, f64, f64)> = Vec::new(); // f, obj, x, y (new ids only)
    let mut seen: std::collections::HashSet<i32> = world.instances.iter().map(|i| i.id).collect();
    let mut room_changes: Vec<(u32, i32)> = Vec::new();
    let mut deaths: Vec<u32> = Vec::new();

    // REAL gameplay: hold right, jump every 45 frames, attack every 60.
    for f in 0..500u32 {
        let mut input = Input::empty();
        input.keys.push(39); // right arrow (vk_right=39 per GM)
        if f % 45 == 10 { input.keys.push(32); input.pressed.push(32); } // space jump?
        if f % 60 == 20 { input.keys.push(65); input.pressed.push(65); } // 'A' attack?
        let t0 = Instant::now();
        let mut r = Recording::default();
        frame(&mut world, &mut r, &input, (640, 480)).expect("frame");
        let dt = t0.elapsed().as_secs_f64() * 1000.0;
        if dt > 8.0 { frame_ms.push((f, dt)); }

        for i in &world.instances {
            if !seen.contains(&i.id) {
                seen.insert(i.id);
                spawns.push((f, i.object as u32, i.x, i.y));
            }
            if matches!(i.object, 7 | 35 | 39 | 29 | 36) {
                enemies.push((f, i.id, i.object as u32, i.x, i.y));
            }
        }
        if let Some(p) = world.get_ref(monkey) {
            player.push((f, p.x, p.y, p.vspeed,
                var(&world, monkey, "fakehp"), var(&world, monkey, "fakemp"), p.gravity));
        } else {
            deaths.push(f);
            break;
        }
        if let Some(t) = world.room_change.take() {
            room_changes.push((f, t));
            eprintln!("room change -> {t} at frame {f}");
            world = enter_room(&game, &world, t);
        }
    }

    eprintln!("=== RESULTS ===");
    eprintln!("player (every 25f): {:?}", player.iter().step_by(25)
        .map(|(f,x,y,vs,fhp,fmp,g)| format!("f{f} x{x:.0} y{y:.0} vs{vs:.1} fakehp{fhp:.1} fakemp{fmp:.1} g{g}")).collect::<Vec<_>>());
    eprintln!("deaths/monkey-gone at: {deaths:?}");
    eprintln!("enemy rows: {}; teleport-ish (x<50 or y<50 after f>100): {}",
        enemies.len(), enemies.iter().filter(|(f,_,_,x,y)| *f > 100 && (*x < 50.0 || *y < 50.0)).count());
    eprintln!("enemy sample: {:?}", enemies.iter().step_by(enemies.len().max(1)/12).take(12)
        .map(|(f,id,o,x,y)| format!("f{f} id{id} obj{o} x{x:.0} y{y:.0}")).collect::<Vec<_>>());
    eprintln!("spawns: {} total; first 15: {:?}", spawns.len(), &spawns[..spawns.len().min(15)]);
    eprintln!("slow frames >8ms: {} of 500; worst {:.1}ms; p50 {:.2}ms",
        frame_ms.len(),
        frame_ms.iter().map(|m| m.1).fold(0.0f64, f64::max),
        { let mut v: Vec<f64> = frame_ms.iter().map(|m| m.1).collect(); v.sort_by(|a,b| a.partial_cmp(b).unwrap()); v.get(v.len()/2).copied().unwrap_or(0.0) });
    eprintln!("room changes: {room_changes:?}");
}
