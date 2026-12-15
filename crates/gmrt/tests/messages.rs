//! Message boxes, through the host seam.
//!
//! The game asks 113 messages, 44 questions, 18 extended messages and 65 numbers.
//! The runner shows them in a form and runs a modal loop, so the event that asked
//! does not continue until the player answers; the runtime waits on the host the
//! same way. `AutoHost` is the player-less host and `ScriptedHost` drives a
//! branch, which is how the two answers to a question are both checked.

mod common;

use gmrt::message::{Answer, AutoHost, Message, MessageHost, ScriptedHost, Style};
use gmrt::world::World;
use gmvm::value::Value;

fn r(v: f64) -> Value {
    Value::Real(v)
}

fn s(v: &str) -> Value {
    Value::Str(v.into())
}

fn call(world: &mut World, name: &str, args: &[Value]) -> Value {
    gmrt::builtins::call(world, name, args).expect("the call runs")
}

#[test]
fn a_message_reaches_the_host_and_its_button_comes_back() {
    let mut world = World::default();
    let host = AutoHost::new();
    world.messages = Box::new(host.clone());
    call(&mut world, "show_message", &[s("You got a banana!")]);
    let seen = host.seen();
    assert_eq!(seen.len(), 1, "the host was asked once");
    assert_eq!(seen[0], Message::message("You got a banana!"));
    assert_eq!(
        call(
            &mut world,
            "show_message_ext",
            &[s("Pick"), s("One"), s("Two"), s("Three")]
        ),
        r(1.0),
        "the auto host answers the first button"
    );
    assert_eq!(
        host.seen().last().unwrap().buttons,
        vec!["One", "Two", "Three"]
    );
}

#[test]
fn a_question_takes_the_answer_the_host_gives() {
    for (answer, expected) in [(1, 1.0), (2, 0.0)] {
        let mut world = World::default();
        // One answer per ask: the question and the DnD action both ask.
        let host = ScriptedHost::new(vec![answer, answer]);
        world.messages = Box::new(host.clone());
        assert_eq!(
            call(&mut world, "show_question", &[s("Are you sure?")]),
            r(expected),
            "answer {answer}"
        );
        assert_eq!(host.seen()[0].text, "Are you sure?");
        // The DnD action asks the same way, so a "no" keeps its block from running.
        assert_eq!(
            call(&mut world, "action_if_question", &[s("Well?")]),
            r(expected)
        );
    }
}

/// The merchants confirm with `if show_question(...)=true`, not `=1`. `true`
/// has to be the runner's numeric literal: as a variable it read 0, so Yes
/// compared equal to 0 and every purchase was inverted.
#[test]
fn the_games_true_literal_compares_with_a_yes_answer() {
    for (answer, expected) in [(1, 1.0), (2, 0.0)] {
        let mut world = World::default();
        world.messages = Box::new(ScriptedHost::new(vec![answer]));
        let value = world
            .eval_expression(r#"show_question("Buy?")=true"#)
            .expect("the condition evaluates");
        assert_eq!(value, r(expected), "answer {answer}");
    }
}

#[test]
fn a_prompt_returns_what_the_player_typed_or_the_games_default() {
    let mut world = World::default();
    // The host answers the first button with the default, which is what a player
    // pressing Enter gets.
    world.messages = Box::new(AutoHost::new());
    assert_eq!(
        call(&mut world, "get_integer", &[s("How many?"), s("3")]),
        r(3.0),
        "the default the game passed"
    );
    assert_eq!(
        call(&mut world, "get_string", &[s("Username:"), s("Bob")]),
        Value::Str("Bob".into())
    );

    // A typed answer wins over the default.
    let host = ScriptedHost::new(vec![1]);
    let mut world = World::default();
    world.messages = Box::new(host.clone());
    // ScriptedHost returns the default text; the number path parses it, so a
    // non-numeric default reads 0 rather than failing.
    assert_eq!(
        call(&mut world, "get_integer", &[s("How many?"), s("lots")]),
        r(0.0)
    );
    assert!(
        host.seen()[0].input.is_some(),
        "and it was a prompt, not a message"
    );
}

/// The style the game sets before it shows a box, from the Load object's own
/// code: `message_background(background87)`, `message_text_font(Arial, 10,
/// c_black, 0)`, `message_size(356, 217)`.
#[test]
fn the_message_style_is_the_games_own() {
    let mut world = World::default();
    call(&mut world, "message_background", &[r(87.0)]);
    call(
        &mut world,
        "message_text_font",
        &[s("Arial"), r(10.0), r(0.0), r(0.0)],
    );
    call(&mut world, "message_size", &[r(356.0), r(217.0)]);
    assert_eq!(world.message_style.background, Some(87));
    assert_eq!(world.message_style.text_font.0, "Arial");
    assert_eq!(world.message_style.text_font.1, 10);
    assert_eq!(
        (world.message_style.width, world.message_style.height),
        (356, 217)
    );
}

/// The game's own prompt, end to end: the Load object's alarm 0 runs
/// `load = get_string('Username:', Monkey)`, then checks `file_exists(load)` and
/// loads it. Without the message seam this whole branch was a no-op that read
/// 0 and asked nothing.
#[test]
fn the_load_objects_prompt_reaches_the_host() {
    let path = gmdata::fixtures::executable().expect("fixture present (G1: no vacuous skips)");
    let game = common::game();
    let room = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Story")
        .expect("the title room");
    let mut world = mkboot::world(&game, room).expect("a world");
    mkboot::start(&mut world, room).expect("the room starts");
    let host = ScriptedHost::new(vec![1]);
    world.messages = Box::new(host.clone());
    // A directory of its own, so `file_exists` answers about what this test put
    // there and not about whatever a previous run left behind.
    let dir = std::env::temp_dir().join("monkeystory-message-test");
    let _ = std::fs::create_dir_all(&dir);
    world.audio_dir = dir;
    let load_slot = *game.resources.get("Load").expect("the Load object") as usize;
    let existing = world.live().find(|i| i.object == load_slot).map(|i| i.id);
    let loader = match existing {
        Some(id) => id,
        None => world.create(load_slot),
    };
    // The alarm the title screen's Load button arms.
    gmrt::events::dispatch(&mut world, loader, 2, 0).expect("the alarm runs");
    let seen = host.seen();
    assert!(!seen.is_empty(), "the object asked for a name");
    assert_eq!(seen[0].text, "Username:");
    assert_eq!(
        seen[0].default, "",
        "an object resource passed as the string default must not render as its slot number 0"
    );
    assert_eq!(seen[0].input, Some(gmrt::message::Input::Text));
    // Nothing is saved under that name, so the object's own `else` branch runs:
    // it styles the box and says so with an empty message. That second message is
    // the proof the branch ran, and it used to be a no-op that said nothing.
    assert!(
        seen.len() >= 2,
        "and then said the save was not there: {seen:?}"
    );
}

/// Kills: a deferring host (web/mobile) answering `get_string` instantly
/// with the empty default, so Load's `file_exists(load)` failed in the
/// same statement and the "not a registered ID" box replaced the prompt
/// before the player could type. The prompt must suspend the alarm: no
/// branch runs until dismissal, and the typed answer then drives it.
#[test]
fn a_deferred_prompt_suspends_until_the_player_answers() {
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
    let _path = gmdata::fixtures::executable().expect("fixture present (G1: no vacuous skips)");
    let game = common::game();
    let room = game
        .rooms
        .iter()
        .flatten()
        .find(|r| r.name == "Monkey Story")
        .expect("the title room");
    let mut world = mkboot::world(&game, room).expect("a world");
    mkboot::start(&mut world, room).expect("the room starts");
    let host = DeferHost::default();
    world.messages = Box::new(host.clone());
    let dir = std::env::temp_dir().join("monkeystory-message-defer-test");
    let _ = std::fs::create_dir_all(&dir);
    world.audio_dir = dir;
    let load_slot = *game.resources.get("Load").expect("the Load object") as usize;
    let existing = world.live().find(|i| i.object == load_slot).map(|i| i.id);
    let loader = match existing {
        Some(id) => id,
        None => world.create(load_slot),
    };
    // The alarm asks the prompt: the statement suspends (DialogPending is
    // control flow, not a crash), exactly one message is published, and
    // the error branch has NOT run yet.
    let result = gmrt::events::dispatch(&mut world, loader, 2, 0);
    assert_eq!(result, Err(gmvm::error::Error::DialogPending));
    assert!(world.dialog_pending(), "the prompt is suspended");
    {
        let seen = host.published.lock();
        assert_eq!(seen.len(), 1, "only the prompt, no error box: {seen:?}");
        assert_eq!(seen[0].text, "Username:");
    }
    // The player types a name with no save and submits: the branch now
    // runs and asks its own (second) dialog, which also suspends.
    assert!(world.resume_dialog(Answer {
        button: 1,
        text: "nosuchuser".into()
    }));
    assert!(world.dialog_pending(), "the error box suspends too");
    {
        let seen = host.published.lock();
        assert_eq!(seen.len(), 2, "prompt then error box: {seen:?}");
        assert_eq!(seen[1].text, "");
    }
    // Dismissing the error box finishes the alarm with nothing pending.
    assert!(world.resume_dialog(Answer::button(1)));
    assert!(!world.dialog_pending());
}

/// Kills: keeping `message_background`/`message_size` in the world while the
/// host draws with its own untouched default. The death panel lost
/// `background85` and every NPC scroll lost Dialoger; the box was a plain
/// white rectangle.
#[test]
fn the_world_hands_its_message_style_to_the_host() {
    #[derive(Debug)]
    struct SharedStyle(std::sync::Arc<parking_lot::Mutex<Style>>);
    impl MessageHost for SharedStyle {
        fn ask(&mut self, message: &Message) -> Answer {
            Answer {
                button: 1,
                text: message.default.clone(),
            }
        }
        fn set_style(&mut self, style: &Style) {
            *self.0.lock() = style.clone();
        }
    }

    let mut world = World::default();
    world.resources.insert("Dialoger".into(), 86.0);
    let seen = std::sync::Arc::new(parking_lot::Mutex::new(Style::default()));
    world.messages = Box::new(SharedStyle(seen.clone()));
    call(&mut world, "message_background", &[s("Dialoger")]);
    call(&mut world, "message_size", &[r(308.0), r(121.0)]);
    call(&mut world, "show_message", &[s("Hello")]);
    let style = seen.lock().clone();
    assert_eq!(
        style.background,
        Some(86),
        "the named background reached the host"
    );
    assert_eq!(
        (style.width, style.height),
        (308, 121),
        "the box size reached the host"
    );
}

/// Kills: a click on an NPC that never reaches its Mouse Released event. The
/// healer's whole dialogue is in 6/4, so if the click path does not dispatch it
/// the NPC silently does nothing (the reported "NPC chat still isn't working").
/// The click is aimed at the middle of the sprite's mask, not its origin: the
/// origin can sit exactly one pixel outside the bbox.
#[test]
fn clicking_an_npc_opens_its_chat() {
    use gmrt::frame::{frame, Input};
    use gmrt::render::Recording;

    let path = gmdata::fixtures::executable().expect("fixture present (G1: no vacuous skips)");
    let game = common::game();
    let slot = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "MonkeyWood").unwrap_or(false))
        .expect("the room with the healer");
    let room = game.rooms[slot].as_ref().unwrap();
    let mut world = mkboot::booted_world(&game, room).expect("a world");
    world.current_room = Some(slot as i32);
    mkboot::start(&mut world, room).expect("the room starts");
    let host = AutoHost::new();
    world.messages = Box::new(host.clone());
    let npc = world
        .live()
        .find(|i| {
            world
                .objects
                .get(i.object)
                .map(|o| o.name == "Hupinhealer")
                .unwrap_or(false)
        })
        .map(|i| i.id)
        .expect("the healer is in MonkeyWood");
    let (cx, cy) = world
        .bbox_of(npc)
        .map(|b| ((b.left + b.right) / 2.0, (b.top + b.bottom) / 2.0))
        .expect("the healer has a mask");
    let mut rec = Recording::default();
    let size = (world.room_width, world.room_height);
    for f in 0..5 {
        let mut input = Input {
            mouse_x: cx,
            mouse_y: cy,
            ..Input::empty()
        };
        if f == 0 {
            input.mouse.push(0);
            input.mouse_pressed.push(0);
        } else if f == 2 {
            input.mouse_released.push(0);
        }
        frame(&mut world, &mut rec, &input, size).expect("the frame runs");
    }
    let seen = host.seen();
    assert_eq!(seen.len(), 1, "the healer asked one question: {seen:?}");
    assert!(
        seen[0].text.starts_with("Hello. Good day"),
        "the chat text: {:?}",
        seen[0].text
    );
    assert_eq!(seen[0].buttons, vec!["HP", "MP", "None"]);
}

/// The runner clears its key and mouse tables when a modal message box or
/// question closes: `FUN_004e32ec`'s callers (`table_0056392c`,
/// `table_00563a10`, `table_00564040`, `table_0054c918`) all call
/// `FUN_00513eb8`, the same clear a room entry performs. A direction key
/// held while a merchant's purchase question is up is therefore not held
/// afterwards, and it must not read as a fresh press until it is released
/// and pressed again.
#[test]
fn a_closed_message_box_drops_the_keys_that_were_held() {
    use gmrt::frame::Input;
    let mut world = World::default();
    world.messages = Box::new(AutoHost::new());
    world.set_input(Input {
        keys: vec![39],
        ..Input::empty()
    });
    assert_eq!(
        call(&mut world, "keyboard_check", &[r(39.0)]),
        r(1.0),
        "Right is held"
    );
    call(
        &mut world,
        "show_question",
        &[s("Do you want to buy 1 for 50?")],
    );
    assert_eq!(
        call(&mut world, "keyboard_check", &[r(39.0)]),
        r(0.0),
        "the question closed and the runner cleared its key table"
    );
    // The window still reports Right down on the next frame; the cleared
    // table must not turn that into a press edge.
    world.set_input(Input {
        keys: vec![39],
        ..Input::empty()
    });
    assert_eq!(call(&mut world, "keyboard_check", &[r(39.0)]), r(0.0));
    assert_eq!(
        call(&mut world, "keyboard_check_pressed", &[r(39.0)]),
        r(0.0)
    );
    // Releasing and pressing again is a real press.
    world.set_input(Input::empty());
    world.set_input(Input {
        keys: vec![39],
        pressed: vec![39],
        ..Input::empty()
    });
    assert_eq!(
        call(&mut world, "keyboard_check_pressed", &[r(39.0)]),
        r(1.0)
    );

    // The text prompt's handler (`FUN_005647f0`) is the one input dialog
    // that calls `FUN_00513eb8` after its form closes; `get_integer`'s
    // (`table_00564714`) does not.
    call(&mut world, "get_string", &[s("Name:"), s("Monkey")]);
    assert_eq!(
        call(&mut world, "keyboard_check", &[r(39.0)]),
        r(0.0),
        "the text prompt also cleared the tables"
    );
}
