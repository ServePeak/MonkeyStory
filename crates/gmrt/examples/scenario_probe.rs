//! Drive a late-game scenario through a real MSAV save and compare it with
//! a direct boot of the same room.
//!
//!   MONKEYSTORY_EXE=... cargo run --release -p gmrt --example scenario_probe -- \
//!       --room=SuperBossMD8 --frames=120 --keys=RIGHT,UP
//!
//! The harness writes the save with the game's own `game_save` builtin, boots
//! the title fresh, loads it with `game_load`, follows the room change exactly
//! as the front end does, applies the dump, and then runs both worlds one
//! frame at a time. Any divergence in room, globals, instance state or frames
//! is printed with the frame that first saw it.
//!
//! Two differences are expected and are not port bugs: the runner's LCG is
//! process-global and absent from the MSAV (equalised here), and `game_load`
//! deliberately annotates the cursor's `name` with the loaded filename so the
//! game's autosave keeps working. After-load drift can also come from hidden
//! state a fresh process cannot restore (next instance id, event cursors).

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
use gmrt::world::World;
use gmvm::value::Value;

fn arg(name: &str) -> Option<String> {
    std::env::args()
        .find(|a| a.starts_with(&format!("--{name}=")))
        .map(|a| a[name.len() + 3..].to_string())
}

fn snapshot(w: &World) -> String {
    // The runner's MSAV carries no RNG state: a fresh process that loads a
    // save starts its LCG where it started, so comparing `rng` here would
    // report a difference the runner has too.
    let mut lines = vec![format!(
        "room={:?} clock={} lives={} score={} hp={} count={}",
        w.current_room,
        w.clock,
        w.lives,
        w.score,
        w.health,
        w.count()
    )];
    let mut globals: Vec<_> = w.globals.iter().collect();
    globals.sort_by_key(|(k, _)| *k);
    lines.push(format!("globals={globals:?}"));
    let mut objects: Vec<_> = w
        .instances
        .iter()
        .filter(|i| i.alive)
        .map(|i| {
            format!(
                "{}@{:.2},{:.2} hs={:.2} vs={:.2} img={:.2} spr={} alarms={:?} vars={:?}",
                i.object,
                i.x,
                i.y,
                i.hspeed,
                i.vspeed,
                i.image_index,
                i.sprite_index,
                i.alarms,
                i.vars
            )
        })
        .collect();
    objects.sort();
    lines.extend(objects);
    lines.join("\n")
}

fn follow_warp(
    w: &mut World,
    game: &mkboot::Game,
    target: i32,
) -> Result<std::sync::Arc<gmdata::room::Room>, String> {
    let slot = target.max(0) as usize;
    let next = game
        .rooms
        .get(slot)
        .and_then(|r| r.as_ref())
        .ok_or_else(|| format!("room change to empty slot {slot}"))?
        .clone();
    let pending = w.pending_load.take();
    let _ = mkboot::end_room(w, false);
    let carried = w.take_persistent();
    let (lives, score, health, globals, rng, clock) = (
        w.lives,
        w.score,
        w.health,
        w.globals.clone(),
        w.rng,
        w.clock,
    );
    let mut rebuilt =
        mkboot::world_with(game, &next, carried).map_err(|e| format!("world for {slot}: {e}"))?;
    rebuilt.current_room = Some(slot as i32);
    rebuilt.lives = lives;
    rebuilt.score = score;
    rebuilt.health = health;
    rebuilt.globals = globals;
    rebuilt.rng = rng;
    // The runner's frame counter is global; rebuilding a room must not reset
    // it (the MSAV saves it, and alarms count against it).
    rebuilt.clock = clock;
    rebuilt.audio_dir = w.audio_dir.clone();
    mkboot::start_with(&mut rebuilt, &next, false).map_err(|e| format!("start {slot}: {e}"))?;
    rebuilt.pending_load = pending;
    *w = rebuilt;
    Ok(next)
}

// The room record is shared now (E3), so the probe holds an `Arc` of it
// instead of taking a copy of the record per scenario.
fn drive(
    w: &mut World,
    game: &mkboot::Game,
    mut room: std::sync::Arc<gmdata::room::Room>,
    frames: u32,
    keys: &[u32],
    verbose: bool,
) -> Result<(), String> {
    for f in 0..frames {
        let mut input = Input::empty();
        if !keys.is_empty() {
            // Hold the scripted keys for the whole probe, with a fresh press
            // edge on frame 2 (the way the front end's --hold works).
            input.keys.extend_from_slice(keys);
            if f == 2 {
                input.pressed.extend_from_slice(keys);
            }
            // A jump/pulse every 30 frames gives idle actors something to do.
            if f % 30 == 5 {
                input.pressed.push(keys[0]);
            }
        }
        if let Err(e) = frame(
            w,
            &mut Recording::default(),
            &input,
            (room.width, room.height),
        ) {
            return Err(format!("frame {f}: {e}"));
        }
        if let Some(target) = w.room_change.take() {
            if verbose {
                println!("  frame {f}: room change -> {target}");
            }
            room = follow_warp(w, game, target).map_err(|e| format!("frame {f}: {e}"))?;
        }
        for i in w.live() {
            if !i.x.is_finite()
                || !i.y.is_finite()
                || !i.hspeed.is_finite()
                || !i.vspeed.is_finite()
            {
                return Err(format!(
                    "frame {f}: instance {} object {} has non-finite transform {:?} {:?} {} {}",
                    i.id, i.object, i.x, i.y, i.hspeed, i.vspeed
                ));
            }
        }
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let exe = std::env::var("MONKEYSTORY_EXE")?;
    let room_name = arg("room").unwrap_or_else(|| "Monkey Cage".into());
    let frames: u32 = arg("frames").as_deref().unwrap_or("90").parse()?;
    let keys: Vec<u32> = arg("keys")
        .unwrap_or_default()
        .split(',')
        .filter(|s| !s.is_empty())
        .filter_map(|s| s.parse::<u32>().ok())
        .collect();
    let name = arg("save-name").unwrap_or_else(|| "scenario_probe".into());
    let dir = std::env::temp_dir().join("monkeystory-scenario-probe");
    std::fs::create_dir_all(&dir)?;
    let save_path = dir.join(&name);

    let (game, _stream) = mkboot::load(std::path::Path::new(&exe))?;
    if let Some(list) = arg("sprites") {
        for s in list.split(',').filter_map(|v| v.parse::<usize>().ok()) {
            let name = game
                .sprites
                .get(s)
                .and_then(|o| o.as_ref())
                .map(|sp| sp.name.as_str())
                .unwrap_or("<none>");
            println!("sprite {s}: {name}");
        }
        return Ok(());
    }
    let room = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == room_name)
        .ok_or_else(|| format!("no room named {room_name}"))?
        .clone();
    // The room table is sparse: room_order's *position* is not the room slot.
    // The front end resolves the name with `room_slot`; do the same here or a
    // save names a different room than the one that was booted.
    let slot = mkboot::room_slot(&game, &room_name)
        .ok_or_else(|| format!("room {room_name} is not in room_order"))?;

    // ---- Direct scenario: boot the room with a real game start. ----
    let mut direct = mkboot::booted_world(&game, &room)?;
    mkboot::start(&mut direct, &room)?;
    direct.current_room = Some(slot as i32);
    direct.audio_dir = dir.clone();
    // A late-game loadout: a surviving player with high stats, so guards that
    // gate on lives/health do not turn the probe into the anticheat screen.
    direct.lives = 40.0;
    direct.score = 314.0;
    direct.health = 100.0;
    for (k, v) in [
        ("hprand", 40.0),
        ("mprand", 30.0),
        ("atkrand", 40.0),
        ("magicrand", 40.0),
        ("defencerand", 40.0),
        ("avoid", 40.0),
        ("accuracy", 40.0),
        ("nimble", 40.0),
        ("luck", 40.0),
    ] {
        direct.globals.insert(k.into(), Value::Real(v));
    }
    // A direct room launch has no persistent player carried in from the
    // previous map. Plant one so the scenario is a real play state rather than
    // an empty boss arena.
    if let Some(at) = arg("player") {
        let mut xy = at.split(',');
        let x: f64 = xy.next().unwrap_or("320").parse()?;
        let y: f64 = xy.next().unwrap_or("240").parse()?;
        if !direct.live().any(|i| i.object == 0) {
            let monkey = direct.create(0);
            direct.get(monkey)?.x = x;
            direct.get(monkey)?.y = y;
            direct.get(monkey)?.xprevious = x;
            direct.get(monkey)?.yprevious = y;
            // The player's own variables drive the game's damage checks; a
            // bare object-0 with hp=0 dies on its first Step in any late room.
            for (k, v) in [
                ("hp", 1000.0),
                ("maxhp", 1000.0),
                ("basemaxhp", 1000.0),
                ("mp", 1000.0),
                ("MAXMP", 1000.0),
                ("baseMAXMP", 1000.0),
                ("LEVEL", 40.0),
                ("EXP", 0.0),
                ("EXPLVL", 314.0),
                ("baseatt", 100.0),
                ("basedef", 100.0),
                ("basemagic", 100.0),
            ] {
                direct.get(monkey)?.vars.insert(k.into(), Value::Real(v));
            }
            direct.invalidate_boxes();
        }
    }
    drive(&mut direct, &game, room.clone(), frames, &keys, true)?;
    let rng_at_save = direct.rng;
    let written = gmrt::builtins::call(
        &mut direct,
        "game_save",
        &[Value::Str(name.as_str().into())],
    )?;
    println!(
        "{room_name}: saved scenario as {} -> {written:?}",
        save_path.display()
    );
    let direct_snapshot = snapshot(&direct);
    if std::env::args().any(|a| a == "--draw") {
        println!("{room_name}: layers {:?}", room.backgrounds);
        println!("{room_name}: views {:?}", room.views);
        let mut counts: std::collections::BTreeMap<String, usize> =
            std::collections::BTreeMap::new();
        for op in direct.draw.ops.iter() {
            let name = format!("{op:?}");
            let name = name.split(['(', '{']).next().unwrap_or("?").to_string();
            *counts.entry(name).or_insert(0usize) += 1;
        }
        println!(
            "{room_name}: draw ops {:?}, overlay {}",
            counts,
            direct.draw.overlay.len()
        );
        for op in direct.draw.ops.iter().take(12) {
            println!("  op {op:?}");
        }
        let mut by_object: std::collections::BTreeMap<usize, usize> =
            std::collections::BTreeMap::new();
        for i in direct.live() {
            *by_object.entry(i.object).or_insert(0) += 1;
        }
        println!("  objects: {by_object:?}");
        for i in direct.live().take(6) {
            println!(
                "  instance {} object {} at {:.1},{:.1} sprite={}",
                i.id, i.object, i.x, i.y, i.sprite_index
            );
        }
        println!(
            "  views enabled={} first={:?}",
            direct.views.enabled,
            direct.views.list.first()
        );
    }

    // ---- Load scenario: boot the title, load the save, follow the warp. ----
    let title = game
        .rooms
        .get(game.room_order[0] as usize)
        .and_then(|r| r.as_ref())
        .ok_or("missing title room")?;
    let mut loaded = mkboot::booted_world(&game, title)?;
    mkboot::start(&mut loaded, title)?;
    loaded.current_room = Some(game.room_order[0] as i32);
    loaded.audio_dir = dir.clone();
    gmrt::builtins::call(
        &mut loaded,
        "game_load",
        &[Value::Str(name.as_str().into())],
    )?;
    let target = loaded
        .pending_load
        .as_ref()
        .ok_or("game_load did not schedule a load")?
        .room;
    let next_room = game
        .rooms
        .get(target.max(0) as usize)
        .and_then(|r| r.as_ref())
        .ok_or("save names a missing room")?
        .clone();
    follow_warp(&mut loaded, &game, target)?;
    // `follow_warp` starts the room with Game Start suppressed; a real load
    // also suppresses it, so apply the dump now.
    if !loaded.apply_pending_load() {
        return Err("the pending save did not apply to its room".into());
    }
    // The runner's LCG is process-global and absent from the MSAV. Give the
    // loaded world the same seed the direct one had at the save point so the
    // two runs are deterministic and any difference is a port inconsistency.
    loaded.rng = rng_at_save;
    let loaded_snapshot = snapshot(&loaded);

    let report = |label: &str, a: &str, b: &str| {
        if a == b {
            println!("{room_name}: {label} matches ({frames} frames, keys={keys:?})");
            return true;
        }
        println!("{room_name}: {label} DIVERGENCE");
        let a: Vec<&str> = a.lines().collect();
        let b: Vec<&str> = b.lines().collect();
        let mut shown = 0;
        for i in 0..a.len().max(b.len()) {
            if a.get(i) != b.get(i) && shown < 12 {
                println!(
                    "  line {i}:\n    direct: {:?}\n    loaded: {:?}",
                    a.get(i),
                    b.get(i)
                );
                shown += 1;
            }
        }
        false
    };
    if !report("save/load", &direct_snapshot, &loaded_snapshot) {
        return Ok(());
    }

    // Now drive both worlds forward from the same state and seed; a divergence
    // here is a runtime inconsistency that only appears after the load.
    let more: u32 = arg("after").as_deref().unwrap_or("60").parse()?;
    let mut direct2 = direct;
    let mut loaded2 = loaded;
    drive(&mut direct2, &game, room.clone(), more, &keys, false)?;
    drive(&mut loaded2, &game, next_room, more, &keys, false)?;
    report("after-load run", &snapshot(&direct2), &snapshot(&loaded2));
    Ok(())
}
