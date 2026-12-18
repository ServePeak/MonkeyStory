//! Message boxes: the seam between the game's `show_message` and whoever is
//! watching.
//!
//! The runner shows these in a Delphi form and runs a *modal* loop
//! (`FUN_00440f2c`, "message pump"), so the event that asked does not continue
//! until the player answers. A port cannot run that loop itself — the window
//! belongs to the front end — so the seam is a trait: the runtime hands the
//! message over and waits for the answer, exactly as the runner waits.
//!
//! `AutoHost` is the host for a run with no player (tests, headless sweeps): it
//! answers with the first button, or with the default the game passed to
//! `get_integer`/`get_string`, and records what it was shown so a test can say
//! the game asked.

use parking_lot::Mutex;
use std::collections::VecDeque;
use std::sync::Arc;

/// What the game asked to show.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub text: String,
    /// `show_message_ext`'s up to three button captions; empty for a plain
    /// message, which has one implicit OK.
    pub buttons: Vec<String>,
    /// The default `get_string`/`get_integer` start from.
    pub default: String,
    /// Whether the player is asked to type something.
    pub input: Option<Input>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Text,
    Number,
}

impl Message {
    /// A `show_message` box: OK button only.
    pub fn message(text: impl Into<String>) -> Self {
        Message {
            text: text.into(),
            buttons: Vec::new(),
            default: String::new(),
            input: None,
        }
    }

    /// A `show_question` box: Yes/No buttons.
    pub fn question(text: impl Into<String>) -> Self {
        Message {
            text: text.into(),
            buttons: vec!["Yes".into(), "No".into()],
            default: String::new(),
            input: None,
        }
    }

    /// A `show_message_ext` box with the given button labels.
    pub fn extended(text: impl Into<String>, buttons: Vec<String>) -> Self {
        Message {
            text: text.into(),
            buttons,
            default: String::new(),
            input: None,
        }
    }

    /// A `get_string` prompt pre-filled with its default.
    pub fn input(text: impl Into<String>, default: impl Into<String>, kind: Input) -> Self {
        Message {
            text: text.into(),
            buttons: Vec::new(),
            default: default.into(),
            input: Some(kind),
        }
    }
}

/// The player's answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    /// The button, 1-based; 0 when the box was dismissed.
    pub button: i32,
    /// What was typed, for the input kinds.
    pub text: String,
}

impl Answer {
    /// An answer selecting button `button` (1-based, as the game reads it).
    pub fn button(button: i32) -> Self {
        Answer {
            button,
            text: String::new(),
        }
    }
}

/// A dialog suspended by a deferring host. The shell pauses the sim while
/// this is set, paints the message, and on dismissal resumes the stored
/// continuation with `World::dialog_answer` stashed. Two continuations:
/// a GML program + statement index (code actions, scripts reached from
/// them, room creation code) or an event's action list + action index
/// (DnD dialog actions). `self_id`/`other_id`/`event` re-bind on resume.
#[derive(Debug, Clone)]
pub struct PendingDialog {
    /// The instance that asked; re-bound on resume.
    pub self_id: i32,
    pub other_id: i32,
    /// Event `(group, kind)` the asking code ran in.
    pub event: (u32, i32),
    /// GML continuation: parsed program containing the asking statement.
    pub program: Option<std::rc::Rc<Vec<gmvm::ast::Stmt>>>,
    /// Statement index within `program` (top level only; dialogs nested in
    /// blocks/loops re-run their enclosing statement).
    pub index: usize,
    /// DnD continuation: object slot whose lists were running.
    pub object: usize,
    /// Which list (index into the event's `action_lists`) was running.
    pub list: usize,
    /// Action index within that list that asked.
    pub action: usize,
    /// True when the continuation is a DnD action list, not a program.
    pub is_action_list: bool,
    /// When a dialog asked from inside a code action of a DnD list (or a
    /// script it called), the list to finish after the GML resumes: the
    /// runner returns into the action list and keeps running its remaining
    /// actions. Without it the list's tail (the Load button's sprite reset,
    /// the helper's kill) never ran and the button stayed pressed.
    pub list_continuation: Option<(usize, usize, usize)>,
}

/// Whoever shows the game's messages. The runtime waits for `ask` to return, so
/// an implementation that never answers hangs the game exactly as the runner
/// would.
pub trait MessageHost: std::fmt::Debug {
    fn ask(&mut self, message: &Message) -> Answer;

    /// Whether this host answers synchronously. Hosts that cannot block
    /// (web/mobile: no resumable VM, events on the frame thread) return
    /// `false`; the world then raises `DialogPending` from `ask_dialog`
    /// instead of consuming an answer, records the suspended statement,
    /// and the shell re-runs it with the player's answer on dismissal.
    /// Synchronous hosts (native modal loop, headless) keep the default.
    fn defers_answers(&self) -> bool {
        false
    }

    /// The look the world's `message_background`/`message_size`/font calls
    /// selected. The host owns the drawing, but the style belongs to the
    /// running world; without this handoff every box used the host default
    /// (the death panel lost `background85`, and NPC dialogue lost Dialoger).
    fn set_style(&mut self, _style: &Style) {}
}

/// The host for a run with no player: the first button, or the game's own
/// default for a prompt. It records every message, so a test can assert that the
/// game asked rather than that nothing happened.
#[derive(Debug, Default, Clone)]
pub struct AutoHost {
    seen: Arc<Mutex<Vec<Message>>>,
}

impl AutoHost {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn seen(&self) -> Vec<Message> {
        self.seen.lock().clone()
    }
}

impl MessageHost for AutoHost {
    fn ask(&mut self, message: &Message) -> Answer {
        self.seen.lock().push(message.clone());
        Answer {
            button: 1,
            text: message.default.clone(),
        }
    }
}

/// A host that answers a queue of buttons, one per message, and then the first
/// button. Tests use it to drive a yes/no branch either way.
#[derive(Debug, Default, Clone)]
pub struct ScriptedHost {
    answers: Arc<Mutex<Vec<i32>>>,
    /// Text a scripted player types into an input prompt, in prompt order.
    /// A prompt's own default is not suitable for this: the game asks for a
    /// username with `get_string('Username:', Monkey)`, whose default is an
    /// object constant and therefore correctly renders empty. A flow that
    /// needs a non-empty answer (a save file name) supplies it here.
    texts: Arc<Mutex<VecDeque<String>>>,
    seen: Arc<Mutex<Vec<Message>>>,
}

impl ScriptedHost {
    pub fn new(answers: Vec<i32>) -> Self {
        ScriptedHost {
            answers: Arc::new(Mutex::new(answers)),
            texts: Arc::new(Mutex::new(VecDeque::new())),
            seen: Arc::new(Mutex::new(Vec::new())),
        }
    }

    /// Queue the text returned by the next prompt that asks for input.
    pub fn with_text(self, text: impl Into<String>) -> Self {
        self.texts.lock().push_back(text.into());
        self
    }

    pub fn seen(&self) -> Vec<Message> {
        self.seen.lock().clone()
    }
}

impl MessageHost for ScriptedHost {
    fn ask(&mut self, message: &Message) -> Answer {
        self.seen.lock().push(message.clone());
        let mut answers = self.answers.lock();
        let button = if answers.is_empty() {
            1
        } else {
            answers.remove(0)
        };
        let mut texts = self.texts.lock();
        let typed = texts.pop_front();
        let text = if message.input.is_some() {
            typed.unwrap_or_else(|| {
                if button == 0 {
                    String::new()
                } else {
                    message.default.clone()
                }
            })
        } else {
            message.default.clone()
        };
        Answer { button, text }
    }
}

/// The look the game gives its message boxes before it shows one. The Load
/// object sets all three: `message_background(background87)`,
/// `message_text_font(Arial, 10, c_black, 0)`, `message_size(356, 217)`.
#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    /// The background resource the box is drawn with.
    pub background: Option<i32>,
    pub width: u32,
    pub height: u32,
    /// The text font: name, size, colour, style.
    pub text_font: (String, u32, u32, u32),
    pub button_font: (String, u32, u32, u32),
    pub alpha: f64,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            background: None,
            width: 320,
            height: 120,
            text_font: (String::new(), 12, 0, 0),
            button_font: (String::new(), 12, 0, 0),
            alpha: 1.0,
        }
    }
}
