//! Task 8: a headless scene from the real room data.

use gmdata::fixtures::executable;
use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
use gmrt::world::World;

fn load() -> Option<(mkboot::Game, gmdata::stream::Stream)> {
    let path = executable()?;
    let (game, stream) = mkboot::load(std::path::Path::new(&path)).ok()?;
    Some((game, stream))
}

fn world_from(game: &mkboot::Game, room: &gmdata::room::Room) -> World {
    mkboot::world(game, room)
}

#[test]
fn monkey_cage_builds_a_world_and_runs_ten_frames_deterministically() {
    let Some((game, _stream)) = load() else { return };
    let room = game.rooms.iter().flatten().find(|r| r.name == "Monkey Cage").expect("Monkey Cage");
    assert!(!room.instances.is_empty(), "the room carries instances");
    let real = game.objects.iter().flatten().count();
    assert_eq!(real, 878, "real objects");
    assert_eq!(game.objects.len(), 957, "object slots, gaps included");

    // The scene runs the game's own event trees, so it walks into builtins the
    // runtime has not implemented yet. Those are recorded, not hidden: the
    // assertion is determinism and the exact set of gaps, and each missing name
    // is a to-do with evidence rather than a silent zero.
    let run = || {
        let mut w = world_from(&game, room);
        let created = w.count();
        let mut r = Recording::default();
        let mut missing = std::collections::BTreeSet::new();
        for _ in 0..10 {
            match frame(&mut w, &mut r, &Input::empty(), (room.width, room.height)) {
                Ok(()) => {}
                Err(gmvm::error::Error::Message(m)) if m.contains("is not implemented") => {
                    missing.insert(m.to_string());
                }
                Err(e) => panic!("unexpected frame error: {e}"),
            }
        }
        let dump: Vec<(i32, f64, f64, f64, f64)> = w
            .live()
            .map(|i| (i.id, i.x, i.y, i.hspeed, i.image_index))
            .collect();
        (created, dump, r.instances.clone(), w.clock, missing)
    };
    let (created, dump, order, clock, missing) = run();
    assert!(created > 0, "the scene has instances");
    // The frames stop at the first unimplemented builtin, so the scene's job
    // here is to name that gap rather than to pretend it ran.
    assert!(missing.is_empty(), "gaps remain: {missing:?}");
    assert_eq!(clock, 10, "ten full frames ran");
    let (created2, dump2, order2, clock2, missing2) = run();
    assert_eq!((created, &dump, &order, clock, &missing), (created2, &dump2, &order2, clock2, &missing2));
    eprintln!("scene: {} instances, {} frames, {} missing builtins: {:?}", created, clock, missing.len(), missing.iter().take(6).collect::<Vec<_>>());
}
