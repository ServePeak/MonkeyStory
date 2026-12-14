//! Shared test fixture: the decoded game, built once per test thread.
//!
//! Every exe-fixture suite used to `mkboot::load` the whole
//! MonkeyStoryv400.exe in every test (48 files, ~395 tests, dozens of
//! full decodes of the same file per run — measured on a loaded box:
//! file read 0.1 s, stream parse ~20 s, `game_from_stream` ~26 s).
//!
//! `Game` cannot cross threads: it holds `Rc` script caches and is
//! `!Send`/`!Sync` by design (single-threaded runtime). So the cache
//! is thread-local: each test thread builds its `Game` once from the
//! shared parsed `Stream` (owned bytes only, `Send + Sync`) and hands
//! out `Rc` clones thereafter. With the default parallel test runner
//! (one thread per core, ~12) that is ~12 builds per binary instead
//! of one per test; with `--test-threads=1` it is exactly one.
//!
//! Sharing is sound because tests never mutate `Game`: no suite calls
//! `shed_payloads` or writes a field (checked), and `mkboot::world`
//! only borrows immutably. The mutable per-test state lives in the
//! `World` each test builds from it, as before.
//!
//! G1 policy is unchanged: with no exe present, the first `game()`
//! call panics with the same "fixture present" message the per-file
//! helpers used, and CI supplies/skips as before
//! (see .github/workflows/build.yml).

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

thread_local! {
    static GAME: RefCell<Option<Rc<mkboot::Game>>> = const { RefCell::new(None) };
}

/// The parsed container stream, shared by every thread in this binary.
fn stream() -> Arc<gmdata::stream::Stream> {
    static STREAM: OnceLock<Arc<gmdata::stream::Stream>> = OnceLock::new();
    STREAM
        .get_or_init(|| {
            let path =
                gmdata::fixtures::executable().expect("fixture present (G1: no vacuous skips)");
            let (_game, stream) = mkboot::load(Path::new(&path)).expect("the game loads");
            Arc::new(stream)
        })
        .clone()
}

/// The decoded game for this test thread, built once from the shared
/// stream. `Rc` because `Game` is `!Send` by design; `&game` works
/// exactly as before via Deref. Do not mutate the returned `Game`:
/// the cache would hand the mutation to later tests on this thread
/// (no suite does — worlds carry all per-test state).
pub fn game() -> Rc<mkboot::Game> {
    GAME.with(|g| {
        let mut g = g.borrow_mut();
        if g.is_none() {
            *g = Some(Rc::new(mkboot::game_from_stream(&stream())));
        }
        Rc::clone(g.as_ref().unwrap())
    })
}
