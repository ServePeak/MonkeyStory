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
    if let Ok(inst) = world.get(player) {
        inst.vars.insert("petlevel".into(), Value::Real(5.0));
    }

    let saved = gmrt::builtins::call(&mut world, "game_save", &[Value::Str("roundtrip.msav".into())])
        .expect("the save runs");
    assert_eq!(saved, Value::Real(1.0), "the runner answers whether it wrote");
    let path = dir.join("roundtrip.msav");
    assert!(path.exists(), "the file is there: {}", path.display());

    // Wreck the world, then load it back.
    world.score = 0.0;
    world.lives = 0.0;
    world.health = 0.0;
    let restored = gmrt::builtins::call(&mut world, "game_load", &[Value::Str("roundtrip.msav".into())])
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
    assert!(world.room_change.is_none(), "and no room change was requested");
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
    let answer = gmrt::builtins::call(&mut world, "game_load", &[Value::Str("nothing.msav".into())])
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
    assert!(code.contains("file_exists"), "the object's own code: {code:?}");
    assert!(code.contains("game_load"), "and it loads");

    let dir = std::env::temp_dir().join("monkeystory-save-test-exists");
    let _ = std::fs::create_dir_all(&dir);
    let mut world = cage_world(&game);
    world.audio_dir = dir;
    let missing = gmrt::builtins::call(&mut world, "file_exists", &[Value::Str("nope.msav".into())])
        .expect("the call runs");
    assert_eq!(missing, Value::Real(0.0), "a file that is not there");
    gmrt::builtins::call(&mut world, "game_save", &[Value::Str("here.msav".into())]).expect("saved");
    let there = gmrt::builtins::call(&mut world, "file_exists", &[Value::Str("here.msav".into())])
        .expect("the call runs");
    assert_eq!(there, Value::Real(1.0), "a file that is");
}
