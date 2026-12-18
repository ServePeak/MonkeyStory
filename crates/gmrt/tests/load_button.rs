//! The title's Load button through the deferred (web/mobile) dialog path.
//! The button retargets the *cursor's* sprite through "applies to"
//! (field72 = 125): entering it sets the hand to the hover frame, leaving
//! restores the idle frame. After a failed load and dismissal the cursor
//! must be back to idle, and hovering must still work.

use gmrt::message::{Answer, Message, MessageHost};
use gmrt::world::World;

#[derive(Debug, Clone, Default)]
struct DeferHost {
    published: std::sync::Arc<parking_lot::Mutex<Vec<Message>>>,
}
impl MessageHost for DeferHost {
    fn ask(&mut self, message: &Message) -> Answer {
        self.published.lock().push(message.clone());
        Answer {
            button: 0,
            text: String::new(),
        }
    }
    fn defers_answers(&self) -> bool {
        true
    }
}

fn title_world() -> (mkboot::Game, World) {
    // set the Load object slot for the debug print

    let _path = gmdata::fixtures::executable().expect("fixture present (G1: no vacuous skips)");
    let game = mkboot::load_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("gamedata")
            .as_path(),
    )
    .or_else(|_| mkboot::load_path(std::path::Path::new("gamedata")))
    .expect("game data");
    let room = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Story")
        .expect("title room");
    let mut world = mkboot::world(&game, room).expect("a world");
    mkboot::start(&mut world, room).expect("the room starts");
    (game, world)
}

fn step(world: &mut World, mx: f64, my: f64) {
    step_with_mouse(world, mx, my, false);
}

/// One frame with the left button held (or not): the press edge is derived
/// from the held table against the previous frame, like a real click.
fn step_with_mouse(world: &mut World, mx: f64, my: f64, down: bool) {
    let input = gmrt::frame::Input {
        mouse: if down { vec![0] } else { Vec::new() },
        mouse_x: mx,
        mouse_y: my,
        ..gmrt::frame::Input::empty()
    };
    let _ = gmrt::frame::frame(
        world,
        &mut gmrt::render::Recording::default(),
        &input,
        (640, 480),
    );
}

fn cursor_sprite(world: &World) -> Option<i32> {
    world
        .live()
        .find(|i| {
            world
                .objects
                .get(i.object)
                .map(|o| o.name == "cursorobject")
                .unwrap_or(false)
        })
        .map(|i| i.sprite_index)
}

/// Kills: the deferred re-run leaving the cursor's hover frame stuck after
/// the "no such save" box is dismissed (web report: "the button doesn't
/// switch back").
#[test]
fn a_failed_load_returns_the_cursor_to_idle() {
    let (game, mut world) = title_world();
    world.messages = Box::new(DeferHost::default());
    let dir = std::env::temp_dir().join("monkeystory-load-button-test");
    let _ = std::fs::create_dir_all(&dir);
    world.audio_dir = dir;
    let load_slot = *game.resources.get("Load").expect("the Load object") as usize;
    let loader = world
        .live()
        .find(|i| i.object == load_slot)
        .map(|i| i.id)
        .unwrap();
    // Settle with the mouse away from the button.
    step(&mut world, 20.0, 20.0);
    let idle = cursor_sprite(&world);
    // Hover the button.
    step(&mut world, 432.0, 300.0);
    let hover = cursor_sprite(&world);
    assert_ne!(idle, hover, "hover switches the cursor sprite");
    // Press: the alarm asks for the name. The cursor object sits on top of
    // everything (depth -99999999) and receives the press first; in a real
    // session it follows the OS pointer, so move it away before clicking.
    let cursor_id = world
        .live()
        .find(|i| {
            world
                .objects
                .get(i.object)
                .map(|o| o.name == "cursorobject")
                .unwrap_or(false)
        })
        .map(|i| i.id)
        .unwrap();
    world.get(cursor_id).unwrap().x = 20.0;
    world.get(cursor_id).unwrap().y = 20.0;
    step_with_mouse(&mut world, 432.0, 300.0, true);
    step(&mut world, 432.0, 300.0); // release: the held list drops button 0
                                    // The press arms alarm 0 (15 frames); it asks for the name when it fires.
    for _ in 0..20 {
        if world.dialog_pending() {
            break;
        }
        step(&mut world, 432.0, 300.0);
    }
    assert!(
        world.dialog_pending(),
        "the prompt suspends the alarm: over {:?}",
        world
            .mouse_over
            .iter()
            .map(|id| (id, world.get_ref(*id).map(|i| i.object)))
            .collect::<Vec<_>>()
    );
    // The player types a name with no save.
    assert!(world.resume_dialog(Answer {
        button: 1,
        text: "nosuchuser".into()
    }));
    eprintln!(
        "after resume 1: pending {:?} sprite {:?}",
        world
            .pending_dialog
            .as_ref()
            .map(|p| (p.is_action_list, p.index, p.list, p.action)),
        world.get_ref(loader).map(|i| i.sprite_index)
    );
    assert!(world.dialog_pending(), "the empty-text box suspends too");
    // Dismissing that box finishes the alarm.
    assert!(world.resume_dialog(Answer::button(1)));
    assert!(!world.dialog_pending(), "nothing left pending");
    // Park the mouse away from the button and let frames run.
    for _ in 0..40 {
        step(&mut world, 20.0, 20.0);
    }
    let after = cursor_sprite(&world);
    let button_after = world.get_ref(loader).map(|i| i.sprite_index);
    // Hover again: enter must still fire.
    step(&mut world, 432.0, 300.0);
    let hover_again = cursor_sprite(&world);
    assert_eq!(
        button_after,
        Some(67),
        "the Load button is back to its normal sprite"
    );
    assert_eq!(
        after, idle,
        "cursor back to idle (idle {idle:?}, hover {hover:?}, after {after:?})"
    );
    assert_eq!(hover_again, hover, "hover still switches it");
}
