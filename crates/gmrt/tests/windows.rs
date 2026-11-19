//! Two windows open at once must not weave through each other.
//!
//! Every window in this game is depth -10 and its background/children are
//! -10/-12/-14. Depth alone therefore interleaves the windows: the older
//! window's -12 labels land on top of the newer window's -10 background. The
//! port groups a window and everything it creates into one UI plane and sorts
//! whole planes inside the -15..=-9 band. This test opens Stats, then Skill,
//! and checks that a Stats child's own label is drawn before the Skill panel.
//!
//! Kills: a depth-only sort that puts `Stats`' -12 labels after `Skilltable`'s
//! -10 panel, which is the reported "windows glitch through each other".

use gmrt::draw::Op;
use gmrt::frame::{frame, Input};
use gmrt::render::Recording;

#[test]
fn a_new_window_draws_above_the_whole_older_window() {
    let path = gmdata::fixtures::executable().expect("G1: set MONKEYSTORY_EXE");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("game data");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("Monkey Cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("start");
    let mut rec = Recording::default();
    let size = (world.room_width, world.room_height);

    // S opens Stats; K opens the skill window at the current mouse position.
    frame(&mut world, &mut rec, &Input { pressed: vec![83], ..Input::empty() }, size).expect("S");
    for _ in 0..4 {
        frame(&mut world, &mut rec, &Input::empty(), size).expect("Stats alarm");
    }
    frame(&mut world, &mut rec, &Input { pressed: vec![75], mouse_x: 230.0, mouse_y: 170.0, ..Input::empty() }, size).expect("K");
    for _ in 0..6 {
        frame(&mut world, &mut rec, &Input { mouse_x: 230.0, mouse_y: 170.0, ..Input::empty() }, size).expect("Skill alarm");
    }

    let find = |name: &str| {
        world.live().find(|i| world.objects.get(i.object).map(|o| o.name == name).unwrap_or(false))
    };
    let stats = find("Stats").expect("Stats opened");
    let skill = find("Skilltable").expect("Skill opened");
    let stats_sprite = world.objects[stats.object].sprite;
    let skill_sprite = world.objects[skill.object].sprite;
    assert_ne!(stats_sprite, skill_sprite, "the two windows have different panels");
    assert!(stats.ui_group > 0, "Stats is a window plane");
    assert!(skill.ui_group > stats.ui_group, "the newer window has the newer plane");

    // Pick a Stats child that draws a sprite no Skill child uses: the Stats
    // drawer's own label sprite is unique, while the shared close button is
    // not. A depth-only sort puts this -12 child after the Skill -10 panel.
    let stats_child_sprite = world
        .live()
        .filter(|i| i.ui_group == stats.ui_group && i.depth < -10.0)
        .map(|i| world.objects[i.object].sprite)
        .find(|sprite| {
            *sprite >= 0
                && !world
                    .live()
                    .any(|i| i.ui_group == skill.ui_group && world.objects[i.object].sprite == *sprite)
        })
        .expect("a Stats child with its own label sprite");
    let stats_child = world
        .draw
        .overlay
        .iter()
        .rposition(|op| matches!(op, Op::Sprite { sprite, .. } if *sprite == stats_child_sprite))
        .expect("the Stats child is drawn");
    let skill_panel = world
        .draw
        .overlay
        .iter()
        .position(|op| matches!(op, Op::Sprite { sprite, .. } if *sprite == skill_sprite))
        .expect("the Skill window draws its panel");
    assert!(
        stats_child < skill_panel,
        "the whole older window (Stats child at {stats_child}) must be under the newer Skill panel ({skill_panel})"
    );
}

/// Escape is the key players use to dismiss the window they are looking at.
/// It must close the newest window through that window's own close button and
/// leave the process running. With no window open it is the game's key again
/// (the menu toggle), not a quit.
///
/// Kills: the old host check `is_open() || is_key_down(Escape)`, which ended
/// the run before the game ever saw the key; and a hypothetical "destroy the
/// top depth" shortcut that skips the close handler's state restoration.
#[test]
fn escape_closes_the_newest_window_not_the_game() {
    let path = gmdata::fixtures::executable().expect("G1: set MONKEYSTORY_EXE");
    let (game, _stream) = mkboot::load(std::path::Path::new(&path)).expect("game data");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .expect("Monkey Cage");
    let room = game.rooms[cage].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("world");
    world.current_room = Some(cage as i32);
    mkboot::start(&mut world, room).expect("start");
    let mut rec = Recording::default();
    let size = (world.room_width, world.room_height);

    let has = |world: &gmrt::world::World, name: &str| {
        world
            .live()
            .any(|i| world.objects.get(i.object).map(|o| o.name == name).unwrap_or(false))
    };

    frame(&mut world, &mut rec, &Input { pressed: vec![83], ..Input::empty() }, size).expect("S");
    for _ in 0..4 {
        frame(&mut world, &mut rec, &Input::empty(), size).expect("Stats alarm");
    }
    frame(&mut world, &mut rec, &Input { pressed: vec![75], mouse_x: 230.0, mouse_y: 170.0, ..Input::empty() }, size).expect("K");
    for _ in 0..6 {
        frame(&mut world, &mut rec, &Input { mouse_x: 230.0, mouse_y: 170.0, ..Input::empty() }, size).expect("Skill alarm");
    }
    assert!(has(&world, "Stats") && has(&world, "Skilltable"), "both windows open");

    frame(&mut world, &mut rec, &Input { pressed: vec![27], ..Input::empty() }, size).expect("Escape");
    assert!(!has(&world, "Skilltable"), "Escape closed the newest window");
    assert!(has(&world, "Stats"), "and left the older window open");
    assert!(!world.quit, "Escape did not quit the game");

    frame(&mut world, &mut rec, &Input { pressed: vec![27], ..Input::empty() }, size).expect("Escape");
    assert!(!has(&world, "Stats"), "the second Escape closed Stats");
    assert!(!world.quit, "Escape still did not quit the game");

    frame(&mut world, &mut rec, &Input { pressed: vec![27], ..Input::empty() }, size).expect("Escape");
    assert!(!world.quit, "Escape with no window open never quits");
}
