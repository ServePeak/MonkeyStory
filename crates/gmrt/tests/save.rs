//! `game_save` / `game_load`: the round trip the game's own code uses.
//!
//! Object 0's step events call `game_save` (10 times) and object 94 (`Load`)
//! calls `game_load`, so both are part of the behaviour surface. What is written
//! is documented in `gmrt::save` and in `decompile/notes/subsystem-io.md`; this
//! checks that what is written comes back, and that a save made in one world
//! restores the next.

use gmdata::fixtures::executable;
use gmrt::world::World;
use gmvm::value::Value;

fn load_game_data() -> Option<(mkboot::Game, gmdata::stream::Stream)> {
    let path = executable()?;
    let (game, stream) = mkboot::load(std::path::Path::new(&path)).ok()?;
    Some((game, stream))
}

fn cage_world(game: &mkboot::Game) -> World {
    let room = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Cage")
        .expect("the cage");
    let mut world = mkboot::world(game, room).expect("a world");
    world.current_room = Some(0);
    mkboot::start(&mut world, room).expect("the room starts");
    world
}

#[test]
fn a_save_restores_the_stats_and_the_room() {
    let (game, _stream) = load_game_data().expect("fixture present (G1: no vacuous skips)");
    let dir = std::env::temp_dir().join("monkeystory-save-test");
    let _ = std::fs::create_dir_all(&dir);
    let mut world = cage_world(&game);
    world.audio_dir = dir.clone();

    // A state worth saving: the three counters, the frame, and one instance's
    // own variable.
    world.score = 1234.0;
    world.lives = 3.0;
    world.health = 42.0;
    world.clock = 77;
    let player = world.live().next().expect("an instance").id;
    if let Ok(mut inst) = world.get(player) {
        inst.vars.insert("petlevel".into(), Value::Real(5.0));
    }

    let saved = gmrt::builtins::call(
        &mut world,
        "game_save",
        &[Value::Str("roundtrip.msav".into())],
    )
    .expect("the save runs");
    assert_eq!(
        saved,
        Value::Real(1.0),
        "the runner answers whether it wrote"
    );
    let path = dir.join("roundtrip.msav");
    assert!(path.exists(), "the file is there: {}", path.display());

    // Wreck the world, then load it back.
    world.score = 0.0;
    world.lives = 0.0;
    world.health = 0.0;
    let restored = gmrt::builtins::call(
        &mut world,
        "game_load",
        &[Value::Str("roundtrip.msav".into())],
    )
    .expect("the load runs");
    assert_eq!(restored, Value::Real(1.0), "and answers whether it read");
    assert_eq!(world.score, 1234.0, "score");
    assert_eq!(world.lives, 3.0, "lives");
    assert_eq!(world.health, 42.0, "health");
    assert_eq!(world.clock, 77, "the frame counter");
    assert_eq!(world.room_change, Some(0), "and the room it was saved in");

    // The file itself carries the runner's magic, so a save is recognisable.
    let bytes = std::fs::read(&path).expect("readable");
    assert_eq!(
        u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
        gmrt::save::MAGIC,
        "the MSAV magic"
    );
}

/// Kills: a loader that restores only score/lives/health and the room index.
/// The player's position, its own variables and the game's globals live in the
/// instance/global dumps, so a load that ignores them looks like a new game.
#[test]
fn a_load_restores_the_player_and_the_globals_after_the_room_is_rebuilt() {
    let (game, _stream) = load_game_data().expect("fixture present (G1: no vacuous skips)");
    let dir = std::env::temp_dir().join("monkeystory-save-test-instances");
    let _ = std::fs::create_dir_all(&dir);
    let mut saved_world = cage_world(&game);
    saved_world.audio_dir = dir.clone();
    let monkey = saved_world
        .live()
        .find(|i| i.object == 0)
        .expect("the cage has the Monkey")
        .id;
    {
        let mut inst = saved_world.get(monkey).unwrap();
        inst.x = 777.0;
        inst.y = 321.0;
        inst.vars.insert("petlevel".into(), Value::Real(9.0));
        inst.vars.insert("name".into(), Value::Str("monkey".into()));
    }
    saved_world
        .globals
        .insert("hprand".into(), Value::Real(42.5));
    saved_world
        .globals
        .insert("caption".into(), Value::Str("hero".into()));
    let saved_count = saved_world.count();
    assert_eq!(
        gmrt::builtins::call(
            &mut saved_world,
            "game_save",
            &[Value::Str("resume.msav".into())]
        )
        .expect("the save runs"),
        Value::Real(1.0)
    );

    // A fresh Cage as the Load button builds it: room defaults, no save
    // applied yet.
    let mut loaded = cage_world(&game);
    loaded.audio_dir = dir;
    loaded.score = 0.0;
    loaded.lives = 0.0;
    loaded.health = 0.0;
    assert_eq!(
        gmrt::builtins::call(
            &mut loaded,
            "game_load",
            &[Value::Str("resume.msav".into())]
        )
        .expect("the load runs"),
        Value::Real(1.0)
    );
    assert!(loaded.apply_pending_load(), "the save applies to its room");

    let monkey = loaded
        .live()
        .find(|i| i.object == 0)
        .expect("the Monkey survived the restore")
        .id;
    {
        let inst = loaded.get(monkey).unwrap();
        assert_eq!(inst.x, 777.0, "the player's saved x");
        assert_eq!(inst.y, 321.0, "the player's saved y");
        assert_eq!(inst.vars.get("petlevel"), Some(&Value::Real(9.0)));
        assert_eq!(inst.vars.get("name"), Some(&Value::Str("monkey".into())));
    }
    assert_eq!(loaded.globals.get("hprand"), Some(&Value::Real(42.5)));
    assert_eq!(
        loaded.globals.get("caption"),
        Some(&Value::Str("hero".into()))
    );
    assert_eq!(
        loaded.count(),
        saved_count,
        "the room instance dump came back"
    );
    assert!(
        loaded.pending_load.is_none(),
        "the pending save is consumed"
    );
}

#[test]
fn a_save_for_another_game_is_rejected() {
    let (game, _stream) = load_game_data().expect("fixture present (G1: no vacuous skips)");
    let dir = std::env::temp_dir().join("monkeystory-save-test-game-id");
    let _ = std::fs::create_dir_all(&dir);
    let mut world = cage_world(&game);
    world.audio_dir = dir.clone();
    world.score = 99.0;
    gmrt::builtins::call(&mut world, "game_save", &[Value::Str("other.msav".into())])
        .expect("saved");
    // A save from a different registration id is not this game's save.
    world.game_id = world.game_id.wrapping_add(1);
    world.score = 1.0;
    let answer = gmrt::builtins::call(&mut world, "game_load", &[Value::Str("other.msav".into())])
        .expect("the load runs");
    assert_eq!(answer, Value::Real(0.0), "the id mismatch rejects the save");
    assert_eq!(world.score, 1.0, "and no counters were applied");
    assert!(
        world.room_change.is_none(),
        "and no room change was requested"
    );
}

#[test]
fn an_empty_save_name_answers_zero_without_aborting_the_event() {
    let (game, _stream) = load_game_data().expect("fixture present (G1: no vacuous skips)");
    let dir = std::env::temp_dir().join("monkeystory-save-test-empty");
    let _ = std::fs::create_dir_all(&dir);
    let mut world = cage_world(&game);
    world.audio_dir = dir;
    let answer = gmrt::builtins::call(&mut world, "game_save", &[Value::Str("".into())])
        .expect("an empty name is a failed save, not a runtime error");
    assert_eq!(answer, Value::Real(0.0), "nothing was written");
}

#[test]
fn loading_a_file_that_is_not_there_answers_zero() {
    let (game, _stream) = load_game_data().expect("fixture present (G1: no vacuous skips)");
    let dir = std::env::temp_dir().join("monkeystory-save-test-missing");
    let _ = std::fs::create_dir_all(&dir);
    let mut world = cage_world(&game);
    world.audio_dir = dir;
    let answer = gmrt::builtins::call(
        &mut world,
        "game_load",
        &[Value::Str("nothing.msav".into())],
    )
    .expect("the call runs");
    assert_eq!(answer, Value::Real(0.0), "nothing was loaded");
    assert!(world.room_change.is_none(), "and nothing moved");
}

#[test]
fn the_load_object_checks_the_file_before_loading_it() {
    let (game, _stream) = load_game_data().expect("fixture present (G1: no vacuous skips)");
    // Object 94 ("Load") runs `if file_exists(<name>) { game_load(<name>) }`.
    let loader = game
        .objects
        .iter()
        .flatten()
        .find(|o| o.name == "Load")
        .expect("the Load object");
    let mut code = String::new();
    for e in &loader.events {
        for a in &e.actions {
            if a.f0c == 7 {
                if let Some(text) = a.str_params.first() {
                    code.push_str(text);
                    code.push('\n');
                }
            }
        }
    }
    assert!(
        code.contains("file_exists"),
        "the object's own code: {code:?}"
    );
    assert!(code.contains("game_load"), "and it loads");

    let dir = std::env::temp_dir().join("monkeystory-save-test-exists");
    let _ = std::fs::create_dir_all(&dir);
    let mut world = cage_world(&game);
    world.audio_dir = dir;
    let missing =
        gmrt::builtins::call(&mut world, "file_exists", &[Value::Str("nope.msav".into())])
            .expect("the call runs");
    assert_eq!(missing, Value::Real(0.0), "a file that is not there");
    gmrt::builtins::call(&mut world, "game_save", &[Value::Str("here.msav".into())])
        .expect("saved");
    let there = gmrt::builtins::call(&mut world, "file_exists", &[Value::Str("here.msav".into())])
        .expect("the call runs");
    assert_eq!(there, Value::Real(1.0), "a file that is");
}

/// Kills: trusting the room field of a file that passed `file_exists`. A save
/// whose room is not in this game's room order used to ask the runner to build
/// an empty slot, which took the process down in the window-resize/room-change
/// path. `game_load` now answers 0 and leaves the game where it was.
#[test]
fn a_save_naming_a_room_that_does_not_exist_is_rejected() {
    let (game, _stream) = load_game_data().expect("fixture present (G1: no vacuous skips)");
    let dir = std::env::temp_dir().join("monkeystory-save-test-bad-room");
    let _ = std::fs::create_dir_all(&dir);
    let mut world = cage_world(&game);
    world.audio_dir = dir.clone();
    gmrt::builtins::call(&mut world, "game_save", &[Value::Str("bad.msav".into())]).expect("saved");
    let path = dir.join("bad.msav");
    let mut save = gmrt::save::read(&path).expect("readable").expect("a save");
    save.room = 9_999;
    gmrt::save::write(&path, &save).expect("rewritten");
    let before = world.current_room;
    let answer = gmrt::builtins::call(&mut world, "game_load", &[Value::Str("bad.msav".into())])
        .expect("the load runs");
    assert_eq!(answer, Value::Real(0.0), "the room is rejected");
    assert!(world.room_change.is_none(), "no room change was requested");
    assert_eq!(world.current_room, before, "the player stayed put");
}

/// Loading a save must restore the filename the autosave uses. The Load object
/// gets the username from `get_string`, not from `namewrite`, so
/// `cursorobject.name` was empty after a load and every later
/// `game_save(cursorobject.name)` (level-up, quit) silently did nothing.
///
/// Kills: restoring the room and stats but not the cursor object's name, which
/// makes a loaded playthrough unsavable again.
#[test]
fn loading_carries_the_filename_into_the_cursor_object() {
    let (game, _stream) = load_game_data().expect("fixture present (G1: no vacuous skips)");
    let dir = std::env::temp_dir().join("monkeystory-save-test-cursor-name");
    let _ = std::fs::create_dir_all(&dir);
    let mut world = cage_world(&game);
    world.audio_dir = dir;
    let cursor_object = world
        .objects
        .iter()
        .position(|o| o.name == "cursorobject")
        .expect("the persistent cursor object");
    let cursor = world.create(cursor_object);
    world
        .get(cursor)
        .unwrap()
        .vars
        .insert("name".into(), Value::Str("".into()));

    let saved = gmrt::builtins::call(&mut world, "game_save", &[Value::Str("resume.msav".into())])
        .expect("the save runs");
    assert_eq!(saved, Value::Real(1.0));
    world
        .get(cursor)
        .unwrap()
        .vars
        .insert("name".into(), Value::Str("".into()));

    let loaded = gmrt::builtins::call(&mut world, "game_load", &[Value::Str("resume.msav".into())])
        .expect("the load runs");
    assert_eq!(loaded, Value::Real(1.0));
    assert_eq!(
        world.get_ref(cursor).and_then(|i| i.vars.get("name")),
        Some(&Value::Str("resume.msav".into())),
        "the autosave name follows the loaded file"
    );
}

/// A file that exists but is not a save must answer failure, not load half
/// a state or abort the event with a panic.
#[test]
fn a_corrupt_save_file_answers_zero() {
    let (game, _stream) = load_game_data().expect("fixture present (G1: no vacuous skips)");
    let dir = std::env::temp_dir().join("monkeystory-save-corrupt");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("broken.msav");
    std::fs::write(&path, b"not a MonkeyStory save\n").expect("write the damaged file");
    let mut world = cage_world(&game);
    world.audio_dir = dir;
    let answer = gmrt::builtins::call(&mut world, "game_load", &[Value::Str("broken.msav".into())])
        .expect("the load event completed");
    assert_eq!(answer, Value::Real(0.0));
    assert!(world.pending_load.is_none(), "nothing was scheduled");
}

/// The runner's per-instance dump (`FUN_004ab990`) carries the built-in
/// fields, not just x/y and user variables. Loading used to zero motion,
/// reset the sprite/animation and clear every alarm, dropping timed chains.
#[test]
fn loading_restores_motion_sprite_and_alarms() {
    let (game, _stream) = load_game_data().expect("fixture present (G1: no vacuous skips)");
    let dir = std::env::temp_dir().join("monkeystory-save-builtin-state");
    let _ = std::fs::create_dir_all(&dir);
    let mut world = cage_world(&game);
    world.audio_dir = dir.clone();
    let (id, object) = {
        let inst = world.live().next().expect("an instance");
        (inst.id, inst.object)
    };
    {
        let mut inst = world.get(id).unwrap();
        inst.hspeed = 3.5;
        inst.vspeed = -2.25;
        inst.sprite_index = 42;
        inst.image_index = 2.5;
        inst.image_speed = 0.75;
        inst.alarms[4] = 17;
        inst.visible = false;
        inst.solid = true;
    }
    gmrt::builtins::call(&mut world, "game_save", &[Value::Str("state.msav".into())])
        .expect("the save runs");
    gmrt::builtins::call(&mut world, "game_load", &[Value::Str("state.msav".into())])
        .expect("the load runs");
    let pending = world.pending_load.clone().expect("the pending dump");

    let mut next = cage_world(&game);
    next.audio_dir = dir;
    next.pending_load = Some(pending);
    assert!(next.apply_pending_load());
    let inst = next
        .live()
        .find(|i| i.object == object)
        .expect("the restored instance");
    assert_eq!(inst.hspeed, 3.5);
    assert_eq!(inst.vspeed, -2.25);
    assert_eq!(inst.sprite_index, 42);
    assert_eq!(inst.image_index, 2.5);
    assert_eq!(inst.image_speed, 0.75);
    assert_eq!(inst.alarms[4], 17);
    assert!(!inst.visible);
    assert!(inst.solid);
}

/// The full handover: `game_load` is issued in one room, the engine builds
/// the destination world, and only then applies the pending dump. The name
/// written into the live cursor in `game_load` is wiped by the dump's
/// `vars.clear()`, so it has to travel with the dump itself.
#[test]
fn loading_carries_the_filename_across_the_room_handover() {
    let (game, _stream) = load_game_data().expect("fixture present (G1: no vacuous skips)");
    let dir = std::env::temp_dir().join("monkeystory-save-test-handover");
    let _ = std::fs::create_dir_all(&dir);
    let mut world = cage_world(&game);
    world.audio_dir = dir.clone();
    let cursor_object = world
        .objects
        .iter()
        .position(|o| o.name == "cursorobject")
        .expect("the persistent cursor object");
    let cursor = world.create(cursor_object);
    world
        .get(cursor)
        .unwrap()
        .vars
        .insert("name".into(), Value::Str("".into()));
    gmrt::builtins::call(
        &mut world,
        "game_save",
        &[Value::Str("handover.msav".into())],
    )
    .expect("the save runs");
    // The save on disk has the empty name; loading it must still carry the
    // filename it was loaded from.
    gmrt::builtins::call(
        &mut world,
        "game_load",
        &[Value::Str("handover.msav".into())],
    )
    .expect("the load runs");
    let pending = world.pending_load.clone().expect("the pending dump");

    let mut next = cage_world(&game);
    next.audio_dir = dir;
    next.pending_load = Some(pending);
    assert!(
        next.apply_pending_load(),
        "the dump applies to the destination"
    );
    let name = next
        .live()
        .find(|i| next.objects.get(i.object).map(|o| o.name.as_str()) == Some("cursorobject"))
        .and_then(|i| i.vars.get("name"))
        .cloned();
    assert_eq!(name, Some(Value::Str("handover.msav".into())));
}

/// The runner's Value has a type tag (FUN_004a8bc4 writes it before the
/// payload), so an empty string is still a string. The port's layout inferred
/// the type from whether the text was empty, which silently turned the
/// Inputname object's `amount`/`txt` empty strings into reals after a load.
#[test]
fn empty_string_vars_survive_a_save_load() {
    let (game, _stream) = load_game_data().expect("fixture present (G1: no vacuous skips)");
    let dir = std::env::temp_dir().join("monkeystory-empty-string-test");
    let _ = std::fs::create_dir_all(&dir);
    let mut world = cage_world(&game);
    world.audio_dir = dir.clone();
    let player = world.live().next().expect("an instance").id;
    world.globals.insert("typed".into(), Value::Str("".into()));
    world
        .get(player)
        .expect("the player")
        .vars
        .insert("amount".into(), Value::Str("".into()));

    gmrt::builtins::call(&mut world, "game_save", &[Value::Str("empty".into())])
        .expect("the save runs");
    gmrt::builtins::call(&mut world, "game_load", &[Value::Str("empty".into())])
        .expect("the load runs");
    assert!(world.apply_pending_load(), "the save applies");
    assert_eq!(
        world.globals.get("typed"),
        Some(&Value::Str("".into())),
        "an empty string global stays a string"
    );
    assert_eq!(
        world.get(player).expect("the player").vars.get("amount"),
        Some(&Value::Str("".into())),
        "an empty string instance var stays a string"
    );

    // The extension is byte-stable: write(read(write(x))) == write(x).
    let path = dir.join("empty");
    let bytes1 = std::fs::read(&path).expect("the first file");
    let back = gmrt::save::read(&path).expect("readable").expect("a save");
    let path2 = dir.join("empty2");
    gmrt::save::write(&path2, &back).expect("rewrite");
    assert_eq!(
        bytes1,
        std::fs::read(&path2).expect("rewritten"),
        "byte stability"
    );
}

/// The runner keeps exactly one room-state word: `game_load` writes it (-300)
/// and any `room_goto`/`room_restart`/`room_goto_next`/`room_goto_previous`
/// in the same event writes it again, so the warp wins and the dump is
/// dropped. `game_restart`/`game_end` short-circuit the dispatcher entirely.
/// The port kept both fields, and the frame loop applied the dump while it
/// warped, loading a save the runner never would.
#[test]
fn a_room_change_after_a_load_drops_the_load() {
    let (game, _stream) = load_game_data().expect("fixture present (G1: no vacuous skips)");
    let dir = std::env::temp_dir().join("monkeystory-save-test-warp-wins");
    let _ = std::fs::create_dir_all(&dir);
    let mut world = cage_world(&game);
    world.audio_dir = dir;
    gmrt::builtins::call(&mut world, "game_save", &[Value::Str("warp.msav".into())])
        .expect("the save runs");
    let load = |world: &mut World| {
        gmrt::builtins::call(world, "game_load", &[Value::Str("warp.msav".into())])
            .expect("the load runs");
        assert!(world.pending_load.is_some(), "the load is scheduled");
    };

    // A warp after a load: the later call overwrote the state word.
    load(&mut world);
    gmrt::builtins::call(&mut world, "room_goto", &[Value::Real(0.0)]).expect("the warp runs");
    assert!(world.pending_load.is_none(), "the warp dropped the load");
    assert_eq!(world.room_change, Some(0), "and still moved");

    load(&mut world);
    gmrt::builtins::call(&mut world, "room_restart", &[]).expect("the restart runs");
    assert!(
        world.pending_load.is_none(),
        "room_restart dropped the load"
    );

    load(&mut world);
    gmrt::builtins::call(&mut world, "room_goto_next", &[]).expect("the walker runs");
    assert!(
        world.pending_load.is_none(),
        "room_goto_next dropped the load"
    );

    load(&mut world);
    gmrt::builtins::call(&mut world, "room_goto_previous", &[]).expect("the walker runs");
    assert!(
        world.pending_load.is_none(),
        "room_goto_previous dropped the load"
    );

    // The restart and end states overwrite the state word too.
    load(&mut world);
    gmrt::builtins::call(&mut world, "game_restart", &[]).expect("game_restart runs");
    assert!(
        world.pending_load.is_none(),
        "game_restart dropped the load"
    );
    assert!(world.room_change.is_none(), "and superseded any warp");

    load(&mut world);
    gmrt::builtins::call(&mut world, "game_end", &[]).expect("game_end runs");
    assert!(world.pending_load.is_none(), "game_end dropped the load");
    assert!(world.room_change.is_none(), "and superseded any warp");
}

/// The runner's room-order walkers at the ends write -400
/// (`FUN_004e5794`/`FUN_004e571c`). The frame dispatcher handles -400 exactly
/// like `game_end`'s -100: it clears the running flag and returns, and
/// `FUN_0053eb88` then runs `FUN_0053e4c0` (Room End and Game End). It is not
/// a no-op: the old test here conflated "the event chain keeps running" with
/// "nothing happens".
#[test]
fn room_order_end_ends_the_game() {
    for name in [
        "room_goto_next",
        "action_next_room",
        "room_goto_previous",
        "action_previous_room",
    ] {
        let mut w = World::default();
        let got = gmrt::builtins::call(&mut w, name, &[]).expect("the walker returns normally");
        assert_eq!(got, Value::Real(0.0), "{name}");
        assert_eq!(w.room_change, None, "{name} did not latch a warp");
        assert!(w.quit, "{name} must end the game like -400");
        assert!(!w.restart, "{name} is an end, not a restart");
    }
}

/// The runner keeps one room-state word: `game_restart` writes -200 and
/// `game_end` writes -100, so whichever runs last wins. The port keeps two
/// flags and its frame loop acts on `restart` before `quit`; each writer now
/// clears the other.
#[test]
fn the_last_room_state_writer_wins() {
    let mut w = World::default();
    gmrt::builtins::call(&mut w, "game_restart", &[]).expect("restart runs");
    assert!(w.restart && !w.quit, "a restart alone");
    gmrt::builtins::call(&mut w, "game_end", &[]).expect("end runs");
    assert!(w.quit && !w.restart, "the later end wins");
    gmrt::builtins::call(&mut w, "game_restart", &[]).expect("restart runs again");
    assert!(w.restart && !w.quit, "the later restart wins");
}
