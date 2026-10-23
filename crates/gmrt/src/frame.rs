//! The per-frame loop, transcribed from `FUN_0053e53c`.
//!
//! Order, and this is the runner's, not GM's documentation:
//!   pre-step motion snapshot and update per instance
//!   Begin Step (def 3, event 1)
//!   timeline, alarm, keyboard, joystick, mouse
//!   End Step (def 3, event 0)
//!   apply motion per instance; moved sub-event (def 7, event 8)
//!   draw begin, draw, end
//!   collision (def 4), End of Draw (def 3, event 2)
//!   animation advance
//!
//! A room change in any phase clears the rest of the chain and the whole draw
//! phase: the runner checks the room-state word after every phase, which is what
//! makes a warp instant.

use crate::alarms;
use crate::collision;
use crate::events::dispatch;
use crate::instance::Instance;
use crate::motion::{apply, pre_step};
use crate::render::Renderer;
use crate::world::World;
use gmvm::error::Error;

/// What the player did this frame.
#[derive(Debug, Default, Clone)]
pub struct Input {
    /// Key codes held down (`keyboard_check`).
    pub keys: Vec<u32>,
    /// Key codes pressed this frame (`keyboard_check_pressed`).
    pub pressed: Vec<u32>,
    /// Mouse buttons held.
    pub mouse: Vec<u32>,
}

impl Input {
    pub fn empty() -> Self {
        Input::default()
    }
}

/// Run one frame.
pub fn frame(world: &mut World, renderer: &mut dyn Renderer, input: &Input, room_size: (u32, u32)) -> Result<(), Error> {
    world.room_change = None;
    // The key table is state the GML reads, so it moves into the world; the
    // keyboard phase below still dispatches the events as the runner does.
    world.set_input(input.clone());

    // ---- pre-step: snapshot, then motion ----
    let ids: Vec<i32> = world.live().map(|i| i.id).collect();
    for id in ids {
        if let Some(inst) = world.instances.iter_mut().find(|i| i.id == id) {
            inst.xprevious = inst.x;
            inst.yprevious = inst.y;
            pre_step(inst);
        }
    }

    // ---- Begin Step ----
    step_event(world, 1)?;
    if warped(world) {
        return Ok(());
    }
    // ---- timeline: the game has none ----
    // ---- alarms ----
    alarms::phase(world)?;
    if warped(world) {
        return Ok(());
    }
    // ---- keyboard / joystick / mouse ----
    for key in input.pressed.iter().chain(input.keys.iter()) {
        step_event(world, *key + 1000)?;
        if warped(world) {
            return Ok(());
        }
    }
    for button in &input.mouse {
        step_event(world, 9000 + *button)?;
        if warped(world) {
            return Ok(());
        }
    }
    // ---- End Step ----
    step_event(world, 0)?;
    if warped(world) {
        return Ok(());
    }

    // ---- draw phase ----
    let ids: Vec<i32> = world.live().map(|i| i.id).collect();
    for id in ids {
        let moved = {
            let Some(inst) = world.instances.iter_mut().find(|i| i.id == id) else {
                continue;
            };
            apply(inst);
            inst.x != inst.xprevious || inst.y != inst.yprevious
        };
        if moved {
            // def 7, event 8: the moved sub-event of the draw family.
            dispatch(world, id, 7, 8)?;
            if warped(world) {
                return Ok(());
            }
        }
    }

    // The views move before the draw events run: the game's own draw code reads
    // view_xview to place the minimap and the HUD.
    world.update_views();
    // Draw order is depth, then creation order (the runner sorts the draw list).
    // Each visible instance runs its Draw event; an object with a sprite and no
    // Draw event has that sprite drawn in its place, which is GM's own rule.
    world.draw.begin();
    let mut ordered: Vec<(f64, i32)> = world
        .live()
        .filter(|i| i.visible)
        .map(|i| (i.depth, i.id))
        .collect();
    ordered.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
    for (_, id) in ordered {
        let Some(inst) = world.get_ref(id) else { continue };
        let object = inst.object;
        let has_draw = world
            .objects
            .get(object)
            .map(|d| !d.actions_for(8, 0).is_empty())
            .unwrap_or(false);
        if has_draw {
            dispatch(world, id, 8, 0)?;
        } else {
            let (sprite, subimg, x, y, xs, ys) = (
                world.sprite_of(inst),
                inst.image_index,
                inst.x,
                inst.y,
                inst.image_xscale,
                inst.image_yscale,
            );
            world.draw.implicit_sprite(sprite, subimg, x, y, xs, ys);
        }
        if warped(world) {
            return Ok(());
        }
    }
    renderer.begin(room_size.0, room_size.1);
    renderer.ops(&world.draw.ops);
    renderer.end();

    // ---- collision ----
    collision::phase(world)?;
    if warped(world) {
        return Ok(());
    }
    // ---- End of Draw ----
    step_event(world, 2)?;
    if warped(world) {
        return Ok(());
    }

    // ---- animation advance: image_index += image_speed, wrapping ----
    let ids: Vec<i32> = world.live().map(|i| i.id).collect();
    for id in ids {
        if let Some(inst) = world.instances.iter_mut().find(|i| i.id == id) {
            advance_animation(inst, 1.0);
        }
    }

    world.clock += 1;
    Ok(())
}

fn warped(world: &World) -> bool {
    world.room_change.is_some()
}

/// Dispatch a Step-family sub-event to every live instance.
fn step_event(world: &mut World, event: u32) -> Result<(), Error> {
    let ids: Vec<i32> = world.live().map(|i| i.id).collect();
    for id in ids {
        if world.get_ref(id).is_none() {
            continue;
        }
        dispatch(world, id, 3, event)?;
        if world.room_change.is_some() {
            return Ok(());
        }
    }
    Ok(())
}

/// The draw-phase animation advance. `frames` is the sprite's sub-image count;
/// the caller passes 1 when it does not know, which still advances the index.
pub fn advance_animation(inst: &mut Instance, frames: f64) {
    if inst.image_speed == 0.0 {
        return;
    }
    inst.image_index += inst.image_speed;
    if frames > 0.0 && inst.image_index >= frames {
        inst.image_index = inst.image_index.rem_euclid(frames);
    }
}
