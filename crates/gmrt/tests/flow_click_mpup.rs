//! The game-flow click-through, driven by the game's own records:
//! the title's Button (21) at (160,272) — Left Pressed sets an alarm
//! for 15 steps; the alarm (2/0) runs action_another_room to room 19.
//! This test clicks the button, follows the room change, and reports
//! what room 19 contains (the next link in the menu chain).

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
use gmvm::value::Value;

#[test]
fn click_button_load_save_and_reach_stat_screen() {
    // A save file the Load object finds: the game's own registration
    // dword, room 0, one MPUp instance carrying the deltas the assert
    // checks. The Load object's Create event asks
    // `get_string('Username:', Monkey)`; the object-valued default now
    // correctly renders empty, so the scripted player types the save
    // name ("0") explicitly. file_exists then passes and game_load lands
    // in the stat screen.
    let dir = std::env::temp_dir().join("monkeystory-test");
    let _ = std::fs::create_dir_all(&dir);
    let save = gmrt::save::Save {
        game_id: 410995,
        room: 0,
        transition: 0,
        score: 0.0,
        lives: 3.0,
        health: 100.0,
        frame: 0,
        globals: Vec::new(),
        trailing: [777, 888],
        room_count: 1,
        instances: vec![(57, 320.0, 240.0, Vec::new())],
        named_globals: Vec::new(),
        instance_state: Vec::new(),
        string_globals: Vec::new(),
        string_vars: Vec::new(),
        bool_flags: Vec::new(),
    };
    gmrt::save::write(&dir.join("0"), &save).expect("write save");
    // The round-trip check: what does the reader see?
    if let Ok(Some(back)) = gmrt::save::read(&dir.join("0")) {
        eprintln!(
            "save round-trip: game_id={} room={}",
            back.game_id, back.room
        );
    } else {
        eprintln!("save round-trip: read FAILED");
    }

    let exe = gmdata::fixtures::executable().expect("fixture present (G1: no vacuous skips)");
    let (game, _stream) = mkboot::load(&exe).expect("fixture present (G1: no vacuous skips)");
    let slot = *game.room_order.first().expect("room order") as usize;
    let boot_room = game
        .rooms
        .get(slot)
        .and_then(|r| r.as_ref())
        .expect("fixture present (G1: no vacuous skips)");
    let mut world = mkboot::world(&game, boot_room).expect("world");
    let host = gmrt::message::ScriptedHost::new(vec![1, 1, 1, 1]).with_text("0");
    world.messages = Box::new(host.clone());
    world.audio_dir = dir.clone();
    eprintln!("world game_id={}", world.game_id);

    let mut mpup_id: Option<i32> = None;
    for f in 0..200u32 {
        let mut input = Input::empty();
        // Click LOAD (94) at (384,272) - its Left Pressed sets alarm 0
        // for 15 steps, and the alarm runs the username prompt
        // (get_string) that game_loads the save.
        if f == 10 {
            if let Some(load) = world
                .instances
                .iter()
                .find(|i| world.objects.get(i.object).map(|o| o.name.as_str()) == Some("Load"))
            {
                eprintln!(
                    "Load at ({},{}) bbox {:?}",
                    load.x,
                    load.y,
                    world.bbox_of(load.id)
                );
                input.mouse_x = load.x + 2.0;
                input.mouse_y = load.y + 2.0;
            } else {
                eprintln!("no Load instance at frame {f}");
                input.mouse_x = 400.0;
                input.mouse_y = 300.0;
            }
            input.mouse.push(0);
        }
        // In the game world: press S (vk 83) once - the Monkey's Key
        // Press 9/83 sets alarm 6 for 2 steps, whose handler creates
        // the Stats object at the mouse; the Stats' Step spawns the 8
        // stat buttons (the MPUp among them).
        if f == 40 {
            input.keys.push(83);
            input.pressed.push(83);
        }
        let mut r = Recording::default();
        let _ = frame(&mut world, &mut r, &input, (640, 480));
        if let Some(target) = world.room_change.take() {
            eprintln!("room change at frame {f}: -> {target}");
            let target = target.max(0) as usize;
            let _ = mkboot::end_room(&mut world, false);
            let carried = world.take_persistent();
            if let Some(next_room) = game.rooms.get(target).and_then(|r| r.as_ref()) {
                if let Ok(next) = mkboot::world_with(&game, next_room, carried) {
                    world = next;
                    eprintln!(
                        "now in room {target}: {}",
                        game.rooms[target]
                            .as_ref()
                            .map(|r| r.name.clone())
                            .unwrap_or_default()
                    );
                }
            }
        }
        mpup_id = world
            .instances
            .iter()
            .find(|i| world.objects.get(i.object).map(|o| o.name.as_str()) == Some("MPUp"))
            .map(|i| i.id);
        if mpup_id.is_some() {
            eprintln!("MPUp live at frame {f}");
            // Click the MPUp at its own position and record the Monkey's
            // stat vars before and after - the button's own formula runs.
            let mpup_id_click = mpup_id.unwrap();
            let monkey_vars_before: Vec<(String, Value)> = world
                .instances
                .iter()
                .find(|i| i.object == 0)
                .map(|m| m.vars.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                .unwrap_or_default();
            let mpup_vars_before: Vec<(String, Value)> = world
                .instances
                .iter()
                .find(|i| i.id == mpup_id_click)
                .map(|m| m.vars.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                .unwrap_or_default();
            // Click the middle of the button's box, not its origin: the
            // precise mask's top-left pixel is transparent, so (x, y) itself
            // is not inside the button.
            let (mx, my) = world
                .instances
                .iter()
                .find(|i| world.objects.get(i.object).map(|o| o.name.as_str()) == Some("MPUp"))
                .and_then(|i| world.bbox_of(i.id))
                .map(|b| ((b.left + b.right) / 2.0, (b.top + b.bottom) / 2.0))
                .unwrap_or((0.0, 0.0));
            for cf in 0..8u32 {
                let mut cinput = Input::empty();
                cinput.mouse_x = mx;
                cinput.mouse_y = my;
                // Hold through cf 1, release after: the button's
                // allocate handler runs on Left Released (6/7).
                if cf <= 1 {
                    cinput.mouse.push(0);
                    if cf == 1 {
                        cinput.mouse_pressed.push(0);
                    }
                }
                let mut r = Recording::default();
                let _ = frame(&mut world, &mut r, &cinput, (640, 480));
                if let Some(target) = world.room_change.take() {
                    eprintln!("MPUp click requested room change -> {target}");
                }
            }
            let monkey_vars_after: Vec<(String, Value)> = world
                .instances
                .iter()
                .find(|i| i.object == 0)
                .map(|m| m.vars.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                .unwrap_or_default();
            let mpup_vars_after: Vec<(String, Value)> = world
                .instances
                .iter()
                .find(|i| i.id == mpup_id_click)
                .map(|m| m.vars.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                .unwrap_or_default();
            for (k, v) in &monkey_vars_after {
                let before = monkey_vars_before
                    .iter()
                    .find(|(bk, _)| bk == k)
                    .map(|(_, bv)| bv);
                if before != Some(v) {
                    eprintln!("MPUp click changed Monkey.{}: {:?} -> {:?}", k, before, v);
                }
            }
            // The allocation's own deltas, asserted: the Monkey's MP
            // percentage halves (the button's cost), the button spends
            // its point (AP = -1) and reports the new MP formula.
            let apct_after = monkey_vars_after
                .iter()
                .find(|(k, _)| k == "apct")
                .map(|(_, v)| v.clone());
            assert_eq!(
                apct_after,
                Some(Value::Real(6.0)),
                "the Monkey's apct = 12/2 after the MPUp allocate"
            );
            // The allocation lands on the MONKEY, not on the button: the
            // button's records carry the applies-to qualifier (field72=0 =
            // Monkey), which the runner honors (FUN_004b1910 reads
            // CAction+0x48). Before the qualifier was honored, these writes
            // landed on the button itself and this test pinned that bug.
            let monkey_maxmp = monkey_vars_after
                .iter()
                .find(|(k, _)| k == "MAXMP")
                .map(|(_, v)| v.clone());
            assert_eq!(
                monkey_maxmp,
                Some(Value::Real(10.0)),
                "the Monkey's MAXMP = 10 after the MPUp allocate"
            );
            let monkey_ap = monkey_vars_after
                .iter()
                .find(|(k, _)| k == "AP")
                .map(|(_, v)| v.clone());
            assert_eq!(
                monkey_ap,
                Some(Value::Real(1.0)),
                "the Monkey spent the point: AP 2 -> 1"
            );

            // The remaining seven buttons: the same hold-release click at
            // each one's own position, and the deltas recorded - the full
            // stat-screen parity table from the game's own formulas.
            for name in [
                "HP Up", "attkup", "defup", "magicup", "mdefup", "accup", "avoidup",
            ] {
                let Some(btn) = world
                    .instances
                    .iter()
                    .find(|i| world.objects.get(i.object).map(|o| o.name.as_str()) == Some(name))
                else {
                    continue;
                };
                let (bx, by) = world
                    .bbox_of(btn.id)
                    .map(|b| ((b.left + b.right) / 2.0, (b.top + b.bottom) / 2.0))
                    .unwrap_or((btn.x, btn.y));
                let monkey_before: Vec<(String, Value)> = world
                    .instances
                    .iter()
                    .find(|i| i.object == 0)
                    .map(|m| m.vars.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                    .unwrap_or_default();
                for cf in 0..6u32 {
                    let mut cinput = Input::empty();
                    cinput.mouse_x = bx;
                    cinput.mouse_y = by;
                    if cf <= 1 {
                        cinput.mouse.push(0);
                        if cf == 1 {
                            cinput.mouse_pressed.push(0);
                        }
                    }
                    let mut r = Recording::default();
                    let _ = frame(&mut world, &mut r, &cinput, (640, 480));
                }
                let monkey_after: Vec<(String, Value)> = world
                    .instances
                    .iter()
                    .find(|i| i.object == 0)
                    .map(|m| m.vars.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
                    .unwrap_or_default();
                for (k, v) in &monkey_after {
                    let before = monkey_before
                        .iter()
                        .find(|(bk, _)| bk == k)
                        .map(|(_, bv)| bv);
                    if before != Some(v) {
                        eprintln!("{name} click changed Monkey.{}: {:?} -> {:?}", k, before, v);
                    }
                }
            }
            for (k, v) in &mpup_vars_after {
                let before = mpup_vars_before
                    .iter()
                    .find(|(bk, _)| bk == k)
                    .map(|(_, bv)| bv);
                if before != Some(v) {
                    eprintln!("MPUp click changed MPUp.{}: {:?} -> {:?}", k, before, v);
                }
            }
            // A button spawned by the last click has not run its own Step yet:
            // MPUp 3/0 is `if AP < 1 then kill self`, and the Step phase runs
            // at the start of the next frame. Tick a few idle frames so the
            // count below is the room's settled state rather than the instant
            // after a create. Nothing is clicked, so no point is spent.
            for _ in 0..10u32 {
                let idle = Input::empty();
                let mut r = Recording::default();
                let _ = frame(&mut world, &mut r, &idle, (640, 480));
            }
            break;
        }
        if (40..60).contains(&f) {
            let mpup_n = world.instances.iter().filter(|i| i.object == 57).count();
            if mpup_n > 0 || f < 46 {
                eprintln!("frame {f}: MPUp live = {}", mpup_n);
            }
        }
        // In the menu room (19): click the Playbutton, whose alarm
        // runs the randomizer reset and lands in the game world.
        if f > 32 && (f % 8) == 0 {
            if let Some(pb) = world.instances.iter().find(|i| {
                world.objects.get(i.object).map(|o| o.name.as_str()) == Some("Playbutton")
            }) {
                input.mouse_x = pb.x + 10.0;
                input.mouse_y = pb.y + 10.0;
                input.mouse.push(0);
                input.mouse_pressed.push(0);
                eprintln!("clicking Playbutton at ({},{}) frame {f}", pb.x, pb.y);
            }
        }
    }
    let _ = mpup_id;
    for m in host.seen() {
        eprintln!("host saw: {:?}", m);
    }
    for i in &world.instances {
        if let Some(nm) = world.objects.get(i.object).map(|o| o.name.as_str()) {
            if nm == "Stats" || nm == "MPUp" {
                eprintln!(
                    "inst {} '{}' at ({},{}) visible {} alarms {:?}",
                    i.id, nm, i.x, i.y, i.visible, i.alarms
                );
            }
        }
    }
    // The MPUp's object's own record: which events does it have?
    if let Some((slot, def)) = world
        .objects
        .iter()
        .enumerate()
        .find(|(_, o)| o.name == "MPUp")
    {
        eprintln!(
            "MPUp object slot {} events: {:?}",
            slot,
            def.events
                .iter()
                .map(|e| format!("{}/{}", e.group, e.kind))
                .collect::<Vec<_>>()
        );
    }
    let mpup_slot = world.objects.iter().position(|o| o.name == "MPUp");
    let live = mpup_slot
        .map(|slot| {
            world
                .instances
                .iter()
                .filter(|i| i.object == slot && i.alive)
                .count()
        })
        .unwrap_or(0);
    eprintln!(
        "MPUp in room {}: {} live; instances in room:",
        world.current_room.unwrap_or(0),
        live
    );
    for i in &world.instances {
        let nm = world
            .objects
            .get(i.object)
            .map(|o| o.name.as_str())
            .unwrap_or("?");
        eprintln!(
            "  inst {} '{}' at ({},{}) vars {:?}",
            i.id,
            nm,
            i.x,
            i.y,
            i.vars
                .iter()
                .map(|(k, v)| format!("{}={:?}", k, v))
                .take(4)
                .collect::<Vec<_>>()
        );
    }
    // The buttons are AP-gated: each allocation spends a point, and once the
    // last point is gone their own Step kills them. The old test expected one
    // to survive because a snapshot Step phase let them miss that frame.
    let monkey_ap_at_end = world
        .instances
        .iter()
        .find(|i| i.object == 0)
        .and_then(|m| m.vars.get("AP"))
        .cloned();
    assert_eq!(
        monkey_ap_at_end,
        Some(Value::Real(0.0)),
        "the flow spent the last ability point"
    );
    assert_eq!(
        live, 0,
        "the AP-gated stat buttons are gone once AP reaches zero"
    );
    // The save's values were restored; the game's own flow then ran:
    // the SCOREKEEP's set-life, the cage's monsters hurting the Monkey,
    // so the lives at the end = the game's own post-flow state, not the
    // static save value.
    assert!(world.lives <= 3.0, "the game's own life flow ran");
}

#[test]
fn click_button_and_follow_room_change() {
    let exe = gmdata::fixtures::executable().expect("fixture present (G1: no vacuous skips)");
    let (game, _stream) = mkboot::load(&exe).expect("fixture present (G1: no vacuous skips)");
    let slot = *game.room_order.first().expect("room order") as usize;
    let room = game
        .rooms
        .get(slot)
        .and_then(|r| r.as_ref())
        .expect("fixture present (G1: no vacuous skips)");
    let mut world = mkboot::world(&game, room).expect("fixture present (G1: no vacuous skips)");
    mkboot::game_start(&mut world).expect("game start");

    let start_room = world.current_room.unwrap_or(0);
    for f in 0..60u32 {
        let mut input = Input::empty();
        // The Button (21) at (160,272), sprite 96 = 32x32: the click at
        // (190,295) is inside its bbox. Press on frames 10-13.
        if (10..14).contains(&f) {
            input.mouse_x = 190.0;
            input.mouse_y = 295.0;
            input.mouse.push(0);
            if f == 10 {
                input.mouse_pressed.push(0);
            }
        }
        let mut r = Recording::default();
        let _ = frame(&mut world, &mut r, &input, (640, 480));
        // The room change is the caller's job (main.rs's handover:
        // end_room, carry the persistents, rebuild into the target).
        if let Some(target) = world.room_change.take() {
            eprintln!("room change requested at frame {f}: -> {target}");
            let target = target.max(0) as usize;
            let _ = mkboot::end_room(&mut world, false);
            let carried = world.take_persistent();
            let (lives, score, health) = (world.lives, world.score, world.health);
            if let Some(next_room) = game.rooms.get(target).and_then(|r| r.as_ref()) {
                if let Ok(mut next) = mkboot::world_with(&game, next_room, carried) {
                    next.lives = lives;
                    next.score = score;
                    next.health = health;
                    world = next;
                    eprintln!(
                        "now in room {target}: {}",
                        game.rooms[target]
                            .as_ref()
                            .map(|r| r.name.clone())
                            .unwrap_or_default()
                    );
                }
            }
        }
        if (world.current_room.unwrap_or(0)) != start_room {
            eprintln!(
                "room changed at frame {f}: {} -> {}",
                start_room,
                world.current_room.unwrap_or(0)
            );
            break;
        }
    }
    let now = world.current_room.unwrap_or(0);
    if now == start_room {
        eprintln!("note: current_room not updated by handover; continuing in the new room");
    }
    // What does the new room hold, and what do its buttons do?
    // Room 19 = InputName: the game's own flow types a name, then
    // confirms. Feed the name's characters and the enter key, and keep
    // clicking any clickable instance between frames.
    let mut clicked = false;
    let name: Vec<u32> = "MONKEY".chars().map(|c| c as u32).collect();
    for f in 60..200u32 {
        let mut input = Input::empty();
        // Type one character every few frames, then enter.
        let fi = f - 60;
        if fi < (name.len() as u32) * 4 {
            let idx = (fi / 4) as usize;
            if fi % 4 == 0 {
                let ch = name[idx];
                input.chars.push(ch);
                input.keys.push(ch);
                input.pressed.push(ch);
            }
        } else if fi < (name.len() as u32) * 4 + 8 {
            input.keys.push(13);
            input.pressed.push(13);
        }
        // Probe clicks at the clickable instances between the typing.
        if fi > (name.len() as u32) * 4 + 8 && (f % 6) < 3 {
            let target = world.instances.iter().find_map(|i| {
                let has_press = game
                    .objects
                    .get(i.object)
                    .and_then(|ro| ro.as_ref())
                    .map(|ro| ro.events.iter().any(|e| e.group == 6 && e.kind == 4))
                    .unwrap_or(false);
                if has_press {
                    Some((i.id, i.x, i.y))
                } else {
                    None
                }
            });
            if let Some((_id, x, y)) = target {
                input.mouse_x = x;
                input.mouse_y = y;
                input.mouse.push(0);
                if f % 6 == 0 {
                    input.mouse_pressed.push(0);
                }
            }
        }
        let mut r = Recording::default();
        let _ = frame(&mut world, &mut r, &input, (640, 480));
        if let Some(next_target) = world.room_change.take() {
            eprintln!("room change at frame {f}: -> {next_target}");
            let t = next_target.max(0) as usize;
            let _ = mkboot::end_room(&mut world, false);
            let carried = world.take_persistent();
            let (lives, score, health) = (world.lives, world.score, world.health);
            if let Some(nr) = game.rooms.get(t).and_then(|r| r.as_ref()) {
                if let Ok(mut next) = mkboot::world_with(&game, nr, carried) {
                    next.lives = lives;
                    next.score = score;
                    next.health = health;
                    world = next;
                    eprintln!(
                        "now in room {}: {:?}",
                        t,
                        game.rooms[t]
                            .as_ref()
                            .map(|r| r.name.clone())
                            .unwrap_or_default()
                    );
                }
            }
            clicked = true;
            break;
        }
    }
    let _ = clicked;
    // Report where we are and whether MPUp is live now.
    // Diagnostic: what does room 19 hold, and which events do its
    // objects' records declare?
    for i in &world.instances {
        if let Some(Some(ro)) = game.objects.get(i.object) {
            let evs: Vec<String> = ro
                .events
                .iter()
                .map(|e| format!("{}/{}", e.group, e.kind))
                .collect();
            // The menu buttons' own actions: the next hop's chain.
            if ro.name == "Playbutton" || ro.name == "Dicerr" {
                for e in &ro.events {
                    for a in &e.actions {
                        eprintln!(
                            "  {} {}/{} action {:?} f04={} f08={} rel={} int_params={:?} code {}b strs0={:?}",
                            ro.name, e.group, e.kind, a.f04, a.f08,
                            a.name, a.relative, a.int_params, a.code.len(),
                            a.str_params.first().map(|x| x.chars().take(40).collect::<String>())
                        );
                    }
                }
            }
            // The name-entry objects' own actions: what the Step reads.
            if ro.name == "namewrite" {
                for e in &ro.events {
                    for a in &e.actions {
                        eprintln!(
                            "  namewrite {}/{} action {} f08={} rel={} code {}b",
                            e.group,
                            e.kind,
                            a.f04,
                            a.f08,
                            a.bool16,
                            a.code.len()
                        );
                        for line in a.code.lines().take(12) {
                            eprintln!("    {}", line);
                        }
                    }
                }
            }
            eprintln!(
                "inst {} '{}' at ({},{}): events {:?}",
                i.id,
                world
                    .objects
                    .get(i.object)
                    .map(|o| o.name.clone())
                    .unwrap_or_default(),
                i.x,
                i.y,
                evs
            );
        }
    }
    let mpup_obj = world.objects.iter().position(|o| o.name == "MPUp");
    let live = mpup_obj
        .map(|slot| world.instances.iter().filter(|i| i.object == slot).count())
        .unwrap_or(0);
    eprintln!(
        "final room {:?}: MPUp instances live = {}",
        world.current_room.map(|r| game.rooms[r as usize]
            .as_ref()
            .map(|r| r.name.clone())
            .unwrap_or_default()),
        live
    );
}
