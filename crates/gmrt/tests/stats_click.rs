//! The stat window's plus buttons, clicked after the room's stat reset.
//!
//! Kills: creating `attkup` before REPRESSION1ST's alarm has run (its Step
//! sees AP = 0 and kills the button), applying the Mouse-Left writes to the
//! button instead of Monkey (object 0), and a sprite-rectangle hit test that
//! misses the button's mask.

use gmdata::fixtures::executable;
use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
use gmrt::world::World;
use gmvm::value::Value;

fn v(w: &World, id: i32, n: &str) -> f64 {
    w.get_ref(id)
        .and_then(|i| i.vars.get(n))
        .and_then(|v| match v {
            Value::Real(x) => Some(*x),
            _ => None,
        })
        .unwrap_or(f64::NAN)
}

/// Why this test exists: the stat window's plus buttons are ordinary objects.
/// Their Step kills them when `AP < 1`, and their Mouse-Left event writes the
/// stat through the applies-to object 0 (Monkey). A port that dispatches the
/// click to the button without applying the action target, or that opens the
/// window without the button objects, silently does nothing; this test drives
/// the game's own S key and clicks the real button mask.
#[test]
fn clicking_a_stat_plus_spends_ap_and_raises_the_stat() {
    let (game, _s) = mkboot::load(std::path::Path::new(
        &executable().expect("fixture present (G1: no vacuous skips)"),
    ))
    .expect("game data");
    let cage = game
        .rooms
        .iter()
        .position(|r| r.as_ref().map(|r| r.name == "Monkey Cage").unwrap_or(false))
        .unwrap();
    let room = game.rooms[cage].as_ref().unwrap();
    let mut w = mkboot::booted_world(&game, room).expect("world");
    w.current_room = Some(cage as i32);
    mkboot::start(&mut w, room).expect("start");
    w.audio = Box::new(gmsnd::backend::NullBackend::new());
    let player = w
        .live()
        .find(|i| i.object == 0)
        .map(|i| i.id)
        .expect("Monkey");
    let mut rec = Recording::default();
    let size = (w.room_width, w.room_height);

    // Let REPRESSION1ST's alarm reset the room's starting stats, exactly as it
    // does when the room begins. Granting points before this would be testing
    // the reset, not the button.
    for _ in 0..3 {
        frame(&mut w, &mut rec, &Input::empty(), size).expect("frame");
    }
    assert_eq!(
        v(&w, player, "AP"),
        0.0,
        "the room's own alarm reset AP to 0"
    );
    for (k, val) in [
        ("AP", 10.0),
        ("atk", 5.0),
        ("baseatt", 15.0),
        ("cooldown", 0.0),
        ("onrope", 0.0),
    ] {
        w.get(player)
            .unwrap()
            .vars
            .insert(k.into(), Value::Real(val));
    }
    w.self_id = player;
    gmrt::events::dispatch(&mut w, player, 9, 83).expect("S event");
    for _ in 0..4 {
        frame(&mut w, &mut rec, &Input::empty(), size).expect("open frame");
    }

    let up = w
        .live()
        .find(|i| w.objects[i.object].name == "attkup")
        .map(|i| (i.id, i.x, i.y))
        .expect("attkup");
    let (uid, _ux, _uy) = up;
    let b = w.bbox_of(uid).expect("button box");
    let cx = (b.left + b.right) / 2.0;
    let cy = (b.top + b.bottom) / 2.0;
    let before = v(&w, player, "atk");
    let ap = v(&w, player, "AP");
    for f in 0..4u32 {
        let mut input = Input::empty();
        input.mouse_x = cx;
        input.mouse_y = cy;
        if f == 0 {
            input.mouse.push(0);
            input.mouse_pressed.push(0);
        }
        frame(&mut w, &mut rec, &input, size).expect("click frame");
    }
    assert_eq!(v(&w, player, "AP"), ap - 1.0, "AP spent");
    assert_eq!(v(&w, player, "atk"), before + 1.0, "attack raised");
}
