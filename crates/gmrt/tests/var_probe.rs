//! Throwaway: what do the chase's operands resolve to inside draw.bars,
//! after walking the real fresh path (title → Inputname → cage)?

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;

fn click(world: &mut gmrt::world::World, name: &str) -> bool {
    let hit = world.instances.iter().find(|i| {
        world
            .objects
            .get(i.object)
            .map(|o| o.name.eq_ignore_ascii_case(name))
            .unwrap_or(false)
    });
    let Some(btn) = hit else { return false };
    let (x, y) = (btn.x, btn.y);
    let input = Input {
        mouse_x: x + 2.0,
        mouse_y: y + 2.0,
        mouse: vec![0],
        mouse_pressed: vec![0],
        ..Input::empty()
    };
    let mut r = Recording::default();
    frame(world, &mut r, &input, (640, 480)).ok();
    true
}

fn drain(world: &mut gmrt::world::World, frames: u32) -> Option<i32> {
    for _ in 0..frames {
        let input = Input::empty();
        let mut r = Recording::default();
        frame(world, &mut r, &input, (640, 480)).expect("frame");
        if let Some(next) = world.room_change.take() {
            return Some(next);
        }
    }
    None
}

/// Enter a room carrying the runner state, as the app does.
fn enter(game: &mkboot::Game, world: &gmrt::world::World, index: i32) -> gmrt::world::World {
    let room = game.rooms[index as usize].as_ref().unwrap().clone();
    let mut w = mkboot::world(game, &room).expect("world");
    w.current_room = Some(index);
    w.score = world.score;
    w.lives = world.lives;
    w.health = world.health;
    w.globals = world.globals.clone();
    mkboot::start(&mut w, &room).expect("start");
    w
}

#[test]
fn probe_draw_bars_resolution() {
    let path = gmdata::fixtures::executable().expect("exe present");
    let (game, _s) = mkboot::load(std::path::Path::new(&path)).expect("loads");
    let title = game.room_order[0] as usize;
    let room = game.rooms[title].as_ref().unwrap().clone();
    let mut world = mkboot::world(&game, &room).expect("world");
    world.current_room = Some(title as i32);
    mkboot::start(&mut world, &room).expect("start");
    mkboot::game_start(&mut world).expect("game start");

    click(&mut world, "Button");
    let next = drain(&mut world, 60).expect("to Inputname");
    world = enter(&game, &world, next);

    click(&mut world, "Playbutton");
    let next = drain(&mut world, 120).expect("to cage");
    world = enter(&game, &world, next);

    for _ in 0..10u32 {
        let input = Input::empty();
        let mut r = Recording::default();
        frame(&mut world, &mut r, &input, (1300, 550)).expect("frame");
    }

    let bars = world
        .live()
        .find(|i| world.objects.get(i.object).map(|o| o.name == "draw.bars").unwrap_or(false))
        .map(|i| i.id);
    eprintln!("draw.bars present: {bars:?}");
    if let Some(bars) = bars {
        for expr in ["health", "Monkey.health", "Monkey.fakehp", "Monkey.MP"] {
            let src = format!("return {}", expr);
            match world.run_instance_code(&src) {
                Ok(v) => eprintln!("resolve [{}] = {:?}", expr, v),
                Err(e) => eprintln!("resolve [{}] ERR {}", expr, e),
            }
        }
        // The write side: does a qualified assignment from another instance's
        // context land on the Monkey?
        for stmt in ["Monkey.fakehp += 5", "Monkey.testwrite = 42"] {
            let before = world
                .run_instance_code(&format!("return {}", stmt.split_once(' ').unwrap().0))
                .ok();
            let r = world.run_instance_code(stmt);
            let after = world
                .run_instance_code(&format!("return {}", stmt.split_once(' ').unwrap().0))
                .ok();
            eprintln!("write [{}] {:?} -> {:?} (res {:?})", stmt, before, after, r);
        }
    }
    eprintln!("world.health={} lives={}", world.health, world.lives);
    // What does the record say the applies-to is for REPRESSION's create?
    for ev in &game.objects[25].as_ref().expect("object 25").events {
        if ev.group == 0 {
            for a in &ev.actions {
                eprintln!(
                    "REPRESSION create action {:?} field72={} rel={:?} strs={:?}",
                    a.name, a.field72, a.relative, a.str_params
                );
            }
        }
    }
    for inst in world.live() {
        if let Some(name) = world.objects.get(inst.object).map(|o| o.name.clone()) {
            if name.contains("REPRESSION") {
                let keys: Vec<_> = inst.vars.keys().cloned().collect();
                eprintln!(
                    "REPRESSION vars: keys={keys:?} MP={:?} MAX={:?} maxhp={:?}",
                    inst.vars.get("MP"),
                    inst.vars.get("MAXMP"),
                    inst.vars.get("maxhp")
                );
            }
        }
    }
}
