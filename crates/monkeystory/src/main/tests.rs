use super::{
    display_caption, displayed_title, is_new_press, present_buffer, restart_scene, room_ref,
    window_options, window_title, CloudControl, Scene,
};

/// Kills: letting a newly created room window show its own uninitialised
/// (gray) backing until the next frame. `Scene::enter` has already drawn
/// the destination's clear colour and behind layers; that canvas is what
/// the replacement window must present before it is swapped in.
#[test]
fn the_replacement_window_starts_with_the_rooms_picture() {
    let mut canvas = gmgfx::canvas::Canvas::new(2, 1);
    // Canvas is BGRA: blue, green.
    canvas.pixels[0..8].copy_from_slice(&[255, 0, 0, 255, 0, 255, 0, 255]);
    let buffer = present_buffer(&canvas, (2, 1));
    assert_eq!(buffer, vec![0x0000_00ff, 0x0000_ff00]);
}

/// Kills: indexing `game.rooms[slot]` and unwrapping the Option. The room
/// table is sparse (8 of the shipped 86 slots are empty), so a scene whose
/// slot no longer names a room took the process down with
/// `Option::expect` before it could fall back. The scene's name is the
/// identity that survives; the slot is only a hint.
#[test]
fn an_empty_room_slot_uses_the_scenes_room_instead_of_panicking() {
    let path = gmdata::fixtures::executable().expect("fixture present (G1: no vacuous skips)");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("the game");
    let gap = game
        .rooms
        .iter()
        .position(|r| r.is_none())
        .expect("the shipped room table has empty slots");
    let chosen = room_ref(&game, gap, "Monkey Cage");
    assert_eq!(chosen.name, "Monkey Cage");
    assert!(!super::room_is_live(&game, gap));
    let live = game
        .rooms
        .iter()
        .position(|r| r.is_some())
        .expect("a live room");
    assert!(super::room_is_live(&game, live));
}

/// Kills: rebuilding the destination World with `rng = 0`. The runner's
/// LCG is process-global, so resetting it made the first `action_if_dice`
/// roll in every new room a guaranteed success.
#[test]
fn a_room_change_carries_the_random_state() {
    let path = gmdata::fixtures::executable().expect("fixture present (G1: no vacuous skips)");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("the game");
    let slot = *game.room_order.first().expect("room order") as usize;
    let room = game.rooms[slot].as_ref().expect("the title room");
    let mut from = mkboot::booted_world(&game, room).expect("a world");
    from.rng = 0x1234_5678;
    let textures: std::sync::Arc<gmgfx::texture::SpriteTable> = std::sync::Arc::new(
        std::collections::BTreeMap::<i32, Vec<gmgfx::texture::Texture>>::new().into(),
    );
    let backgrounds: std::sync::Arc<gmgfx::texture::BackgroundTable> = std::sync::Arc::new(
        std::collections::BTreeMap::<u32, gmgfx::texture::Texture>::new().into(),
    );
    let mut audio = None;
    let scene = Scene::enter(
        &game,
        slot,
        &textures,
        &backgrounds,
        Vec::new(),
        false,
        &mut audio,
        Some((
            from.lives,
            from.score,
            from.health,
            from.globals.clone(),
            from.rng,
        )),
        None,
        None,
        false,
    )
    .expect("the destination scene");
    assert_eq!(scene.world.rng, 0x1234_5678);
}

/// Kills: treating a restart as a plain room change. The runner's
/// `FUN_0053e4c0` calls `FUN_0053e270(1)`, which fires Room End *and*
/// Game End before every room is freed, and `FUN_0053e404` never writes
/// the draw globals; a restart therefore keeps the outgoing draw state.
#[test]
fn a_restart_fires_game_end_and_keeps_the_draw_state() {
    use gmdata::object::{Action, Event, Object};
    let path = gmdata::fixtures::executable().expect("fixture present (G1: no vacuous skips)");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("the game");
    let object = |name: &str, events: Vec<Event>| Object {
        name: name.into(),
        f04: 0,
        f08: false,
        f09: true,
        f0c: 0,
        f10: false,
        f14: u32::MAX,
        f18: u32::MAX,
        events,
    };
    let create = |object: u32| Action {
        f04: 0,
        f08: 0,
        f0c: 0,
        bool16: false,
        bool20: false,
        bool24: false,
        invert: false,
        field28: 0,
        name: "action_create_object".into(),
        code: String::new(),
        field36: 0,
        int_params: vec![object],
        field72: u32::MAX,
        relative: false,
        negate: false,
        str_params: vec![],
    };
    let mut old = gmrt::world::World::default();
    old.objects.push(gmrt::world::ObjectDef::from_record(
        "restarting".into(),
        &object(
            "restarting",
            vec![Event {
                group: 7,
                kind: 3,
                actions: vec![create(1)],
            }],
        ),
        0.0,
    ));
    old.objects.push(gmrt::world::ObjectDef::from_record(
        "game_end_marker".into(),
        &object("game_end_marker", vec![]),
        0.0,
    ));
    old.sprites.insert(
        0,
        gmrt::world::SpriteInfo {
            width: 8.0,
            height: 8.0,
            xorigin: 4.0,
            yorigin: 4.0,
            masks: vec![],
            frames: 1,
        },
    );
    old.current_room = Some(0);
    old.create(0);
    old.draw.state.colour = 0x0012_3456;
    old.draw.state.alpha = 0.25;
    old.draw.state.font = 5;
    old.draw.state.halign = 2;
    old.draw.state.valign = 1;
    let textures: std::sync::Arc<gmgfx::texture::SpriteTable> = std::sync::Arc::new(
        std::collections::BTreeMap::<i32, Vec<gmgfx::texture::Texture>>::new().into(),
    );
    let backgrounds: std::sync::Arc<gmgfx::texture::BackgroundTable> = std::sync::Arc::new(
        std::collections::BTreeMap::<u32, gmgfx::texture::Texture>::new().into(),
    );
    let mut audio = None;
    let scene = restart_scene(
        &game,
        &mut old,
        &textures,
        &backgrounds,
        &mut audio,
        None,
        false,
    )
    .expect("the restarted scene");
    assert!(
        old.live().any(|i| i.object == 1),
        "the restart teardown did not fire Game End (7,3)"
    );
    assert_eq!(scene.world.draw.state.colour, 0x0012_3456, "colour");
    assert_eq!(scene.world.draw.state.alpha, 0.25, "alpha");
    assert_eq!(scene.world.draw.state.font, 5, "font");
    assert_eq!(
        (scene.world.draw.state.halign, scene.world.draw.state.valign),
        (2, 1),
        "alignment"
    );
}

/// Kills: rebuilding the destination World with `DrawList::default()`.
/// The runner's draw state (`DAT_0058d344`/`DAT_0058d348`, font and
/// alignment) is process-global: room entry and `game_load` never write
/// it, so the outgoing room's last `draw_set_*` values are live in the
/// next one.
#[test]
fn a_room_change_carries_the_draw_state() {
    let path = gmdata::fixtures::executable().expect("fixture present (G1: no vacuous skips)");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("the game");
    let slot = *game.room_order.first().expect("room order") as usize;
    let room = game.rooms[slot].as_ref().expect("the title room");
    let mut from = mkboot::booted_world(&game, room).expect("a world");
    from.draw.state.colour = 0x0012_3456;
    from.draw.state.alpha = 0.25;
    from.draw.state.font = 5;
    from.draw.state.halign = 2;
    from.draw.state.valign = 1;
    let textures: std::sync::Arc<gmgfx::texture::SpriteTable> = std::sync::Arc::new(
        std::collections::BTreeMap::<i32, Vec<gmgfx::texture::Texture>>::new().into(),
    );
    let backgrounds: std::sync::Arc<gmgfx::texture::BackgroundTable> = std::sync::Arc::new(
        std::collections::BTreeMap::<u32, gmgfx::texture::Texture>::new().into(),
    );
    let mut audio = None;
    let scene = Scene::enter(
        &game,
        slot,
        &textures,
        &backgrounds,
        Vec::new(),
        false,
        &mut audio,
        Some((
            from.lives,
            from.score,
            from.health,
            from.globals.clone(),
            from.rng,
        )),
        Some(from.draw.state.clone()),
        None,
        false,
    )
    .expect("the destination scene");
    assert_eq!(scene.world.draw.state.colour, 0x0012_3456, "colour");
    assert_eq!(scene.world.draw.state.alpha, 0.25, "alpha");
    assert_eq!(scene.world.draw.state.font, 5, "font");
    assert_eq!(
        (scene.world.draw.state.halign, scene.world.draw.state.valign),
        (2, 1),
        "alignment"
    );
}

/// Kills: a room change or restart rebuilding the window with a different
/// z-order policy. This build is a normal window, not an always-on-top
/// overlay.
#[test]
fn every_window_is_created_as_a_normal_window() {
    assert!(!window_options().topmost);
}

/// Kills: a title that names only the game, or only the map.
#[test]
fn the_title_names_the_game_and_the_map() {
    assert_eq!(
        window_title("Monkey Cage: Nub Hunting Ground"),
        "MonkeyStory - Monkey Cage: Nub Hunting Ground"
    );
}

/// Kills: accepting both minifb's delayed `get_keys_pressed` edge and the
/// edge the runtime derives from the held list, which opened the menu and
/// immediately closed it on a single Escape press.
#[test]
fn a_held_key_does_not_get_a_second_press_edge() {
    assert!(
        !is_new_press(&[27], 27),
        "held Escape is not a second press"
    );
    assert!(!is_new_press(&[39], 39), "held Right is not a second press");
    assert!(is_new_press(&[], 27), "a tapped Escape still gets its edge");
    assert!(
        is_new_press(&[39], 27),
        "another held key does not mask Escape"
    );
}

/// Kills: a second F9/F10 press silently spawning a competing worker and
/// the progress feedback living only on stderr (invisible in the GUI
/// exe). The retry must cancel the running job, and the window title
/// must carry the cloud status.
#[test]
fn cloud_retry_cancels_the_running_job_and_title_shows_status() {
    let control = CloudControl::default();
    assert!(!control.is_busy());
    let (first_cancel, first_gen) = control.begin("cloud: uploading…");
    assert!(control.is_busy());
    // Retry while busy: old job's flag fires, new job becomes the owner.
    let (second_cancel, second_gen) = control.begin("cloud: downloading…");
    assert!(first_cancel.load(std::sync::atomic::Ordering::Relaxed));
    assert!(!second_cancel.load(std::sync::atomic::Ordering::Relaxed));
    assert_ne!(first_gen, second_gen);
    // The superseded worker finishing late must not clear busy state.
    control.finish(first_gen, "cloud: cancelled");
    assert!(control.is_busy());
    control.finish(second_gen, "cloud: done");
    assert!(!control.is_busy());
    assert_eq!(
        displayed_title("Monkey Cage", "cloud: uploading…"),
        "MonkeyStory - Monkey Cage — cloud: uploading…"
    );
    assert_eq!(
        displayed_title("Monkey Cage", ""),
        "MonkeyStory - Monkey Cage"
    );
}
/// Kills: taking the message host from the *new* room (which is always the
/// headless AutoHost) instead of carrying the window host out of the old
/// one. After the first portal, NPC chat and the death panel answered
/// themselves and disappeared before the player could see them.
#[test]
fn the_player_message_host_survives_a_room_change() {
    let mut old = gmrt::world::World::default();
    old.messages = Box::new(gmrt::message::ScriptedHost::new(vec![2]));
    let carried = super::carry_messages(&mut old);
    // The old world got a headless host, and the carried one still has the
    // player's scripted answer.
    assert_eq!(
        old.messages.ask(&gmrt::message::Message::message("old")),
        gmrt::message::Answer::button(1),
        "the torn-down room gets a headless host"
    );
    let mut new = gmrt::world::World::default();
    new.messages = carried;
    assert_eq!(
        new.messages.ask(&gmrt::message::Message::message("new")),
        gmrt::message::Answer::button(2),
        "the player-facing host crosses into the next room"
    );
}

/// Kills: using a room caption the data itself reuses. The town's record
/// says "Monkey Cage", so the title bar never showed the town's name;
/// its resource name is `MonkeyCageCity`.
#[test]
fn a_generic_caption_falls_back_to_the_room_name() {
    assert_eq!(
        display_caption("MonkeyCageCity", "Monkey Cage"),
        "MonkeyCageCity"
    );
    assert_eq!(
        display_caption("Monkey Cage", "Monkey Cage: Nub Hunting Ground"),
        "Monkey Cage: Nub Hunting Ground"
    );
    assert_eq!(display_caption("MonkeyWood", "Monkey Wood"), "Monkey Wood");
}

/// Kills: entering the saved room normally before applying the dump. The
/// runner's reload state (`-300` -> `FUN_0053e51c` -> `FUN_004e58c5`)
/// rebuilds the saved room from its own instance list and runs no room
/// creation code, no Create and no Room Start. The cage's creation code
/// starts its BGM, so entering it first leaves a sound the save never asked
/// for.
#[test]
fn loading_a_save_does_not_run_the_rooms_creation_code() {
    let path = gmdata::fixtures::executable().expect("fixture present (G1: no vacuous skips)");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("the game");
    let slot = mkboot::room_slot(&game, "Monkey Cage").expect("the cage");
    let room = game.rooms[slot].as_ref().expect("the cage room");
    assert!(
        room.creation_code.contains("sound_loop"),
        "fixture: the room starts its music"
    );
    let textures: std::sync::Arc<gmgfx::texture::SpriteTable> = std::sync::Arc::new(
        std::collections::BTreeMap::<i32, Vec<gmgfx::texture::Texture>>::new().into(),
    );
    let backgrounds: std::sync::Arc<gmgfx::texture::BackgroundTable> = std::sync::Arc::new(
        std::collections::BTreeMap::<u32, gmgfx::texture::Texture>::new().into(),
    );
    let recorder = gmrt::audio::NullBackend::new();
    let mut audio: Option<Box<dyn gmrt::audio::Backend>> = Some(Box::new(recorder.clone()));
    let save = gmrt::save::Save {
        game_id: game.game_id,
        room: slot as i32,
        transition: 0,
        score: 0.0,
        lives: 1.0,
        health: 100.0,
        frame: 0,
        globals: Vec::new(),
        trailing: [777, 888],
        room_count: 1,
        instances: Vec::new(),
        named_globals: Vec::new(),
        instance_state: Vec::new(),
        string_globals: Vec::new(),
        string_vars: Vec::new(),
        bool_flags: Vec::new(),
        saved_at_ms: 0,
    };
    let scene = Scene::enter_loaded(
        &game,
        slot,
        &textures,
        &backgrounds,
        save,
        0x5EED_1234,
        None,
        &mut audio,
        None,
        false,
    )
    .expect("the loaded scene");
    assert_eq!(scene.world.current_room, Some(slot as i32));
    assert_eq!(
        scene.world.rng, 0x5EED_1234,
        "the live LCG state must survive game_load"
    );
    assert!(
        recorder.calls().is_empty(),
        "the room's creation code ran during the load: {:?}",
        recorder.calls()
    );
}
