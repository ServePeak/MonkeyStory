//! The per-frame loop, transcribed from `FUN_0053e53c`.
//!
//! Order, and this is the runner's, not GM's documentation:
//!   pre-step motion snapshot and update per instance
//!   Begin Step (def 3, event 1)
//!   timeline, alarm, keyboard, joystick, mouse
//!   End Step (def 3, event 0)
//!   apply motion per instance
//!   boundary events: Outside Room (7,0), Outside View (7,40+i),
//!     Intersect Boundary View (7,50+i)
//!   draw pass: views move, then the depth-sorted Draw events
//!   collision (def 4)
//!   End of Draw (def 3, event 2)
//!   animation advance; Animation End (7,7) on wrap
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

/// One entry of the depth-sorted draw pass: an instance whose Draw event runs,
/// or a room tile blitted in place.
enum DrawItem {
    Instance(i32),
    Tile(usize),
}

/// Draw one instance: its Draw event when the object has one, otherwise its
/// current sprite — the runner's own rule for objects without a Draw event.
fn draw_instance(world: &mut World, id: i32) -> Result<(), Error> {
    let Some(inst) = world.get_ref(id) else { return Ok(()) };
    let object = inst.object;
    let has_draw = world
        .objects
        .get(object)
        .map(|d| !d.actions_for(8, 0).is_empty())
        .unwrap_or(false);
    if has_draw {
        dispatch(world, id, 8, 0)
    } else {
        let (sprite, subimg, x, y, xs, ys) = (
            world.sprite_of(inst),
            inst.image_index,
            inst.x,
            inst.y,
            inst.image_xscale,
            inst.image_yscale,
        );
        world.draw.implicit_sprite(sprite, subimg, x, y, xs, ys, inst.angle);
        Ok(())
    }
}

/// What the player did this frame.
#[derive(Debug, Default, Clone)]
pub struct Input {
    /// Key codes held down (`keyboard_check`).
    pub keys: Vec<u32>,
    /// Key codes pressed this frame (`keyboard_check_pressed`).
    pub pressed: Vec<u32>,
    /// Keys released this frame (`keyboard_check_released`).
    pub released: Vec<u32>,
    /// Mouse buttons held.
    pub mouse: Vec<u32>,
    /// Characters typed this frame (codepoints), after the runner's table.
    pub chars: Vec<u32>,
    /// Mouse position in window coordinates.
    pub mouse_x: f64,
    pub mouse_y: f64,
    /// Buttons that went down or up this frame.
    pub mouse_pressed: Vec<u32>,
    pub mouse_released: Vec<u32>,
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
    // The edge sets are the world's: `set_input` computed them against the
    // previous frame, which is what makes Key Press fire once.
    // The event families and their sub-events, from the runner's event table:
    // 5 Keyboard (a held key, every frame), 6 Key Press (the frame it goes
    // down), 7 Key Release. The sub-event is the key code, not an offset.
    let held = world.input.keys.clone();
    let pressed_keys = world.input.pressed.clone();
    let released_keys = world.input.released.clone();
    let mouse = world.input.mouse.clone();
    // Event (5,0) is GameMaker's "No key" event. The Monkey's step uses it to
    // stop after a movement key is released and to put the standing sprite
    // back when `anim=0`; the runner fires it exactly when no key is held.
    // Dispatching only the held keys meant this event never ran at all.
    if held.is_empty() {
        step_family(world, 5, 0)?;
        if warped(world) {
            return Ok(());
        }
    }
    for key in &held {
        step_family(world, 5, *key)?;
        if warped(world) {
            return Ok(());
        }
    }
    for key in &pressed_keys {
        // ev_keypress is family 9, ev_keyrelease 10: the file's groups are GM's
        // enum (5 keyboard, 6 mouse, 7 other, 8 draw, 9 key press, 10 key
        // release), not an ordinal of the loader's table.
        step_family(world, 9, *key)?;
        if warped(world) {
            return Ok(());
        }
    }
    for key in &released_keys {
        step_family(world, 10, *key)?;
        if warped(world) {
            return Ok(());
        }
    }
    // Mouse sub-events, from the runner's label table: 0/1/2 are the buttons
    // held, 4/5/6 pressed, 7/8/9 released, 10 enter, 11 leave, and 50.. are the
    // global variants. Instance events go only to the instances under the
    // cursor (the engine's hit test); global ones go to everyone.
    let mouse_pressed = world.input.mouse_pressed.clone();
    let mouse_released = world.input.mouse_released.clone();
    if crate::debug::flags().trace && (!mouse_pressed.is_empty() || !mouse_released.is_empty()) {
        eprintln!("mouse held {:?} pressed {:?} released {:?} at {},{}", world.input.mouse, mouse_pressed, mouse_released, world.input.mouse_x, world.input.mouse_y);
    }
    let hits = world.instances_at(world.input.mouse_x, world.input.mouse_y);
    let previous = world.mouse_over.clone();
    let now: std::collections::BTreeSet<i32> = hits.iter().copied().collect();
    world.mouse_over = now.clone();
    for button in &mouse {
        step_family_to(world, 6, *button, &hits)?;
        step_family(world, 6, 50 + *button)?;
        if warped(world) {
            return Ok(());
        }
    }
    for button in &mouse_pressed {
        let hits_dbg = world.instances_at(world.input.mouse_x, world.input.mouse_y);
        if crate::debug::flags().trace {
            for id in &hits_dbg {
                if let Some(r) = world.get_ref(*id) {
                    let nm = world.objects.get(r.object as usize).map(|o| o.name.clone()).unwrap_or_default();
                    eprintln!("press hit {} ({}) at {},{} bbox {:?}", id, nm, r.x, r.y, world.bbox_of(*id));
                }
            }
            for i in world.live() {
                let nm = world.objects.get(i.object as usize).map(|o| o.name.clone()).unwrap_or_default();
                if nm == "Button" {
                    eprintln!("LIVE Button {} at {},{} visible {} bbox {:?}", i.id, i.x, i.y, i.visible, world.bbox_of(i.id));
                }
            }
        }
        step_family_to(world, 6, 4 + *button, &hits)?;
        step_family(world, 6, 53 + *button)?;
        if warped(world) {
            return Ok(());
        }
    }
    for button in &mouse_released {
        step_family_to(world, 6, 7 + *button, &hits)?;
        step_family(world, 6, 56 + *button)?;
        if warped(world) {
            return Ok(());
        }
    }
    // Mouse enter/leave run AFTER all the button events (the runner's
    // FUN_0053a280 sits at the end of FUN_0053a43c). The runner delivers
    // nothing to a dead instance: a NUB the Antihackr spawns under the cursor
    // and kills in its own Create event still shows up in the enter set, and a
    // monster killed this frame is still in last frame's set — both must be
    // skipped, not dispatched.
    for id in now.difference(&previous) {
        if world.get_ref(*id).is_some() {
            dispatch(world, *id, 6, 10)?;
        }
    }
    for id in previous.difference(&now) {
        if world.get_ref(*id).is_some() {
            dispatch(world, *id, 6, 11)?;
        }
    }
    // The GLOBAL enter/leave (6,12)/(6,13) and the global button variants
    // (6,60)/(6,61) are dispatched to EVERY instance, not just those under the
    // cursor — FUN_0053a280's two passes and FUN_0053a120's 0x3c/0x3d calls.
    // The game's job-skill tables use them to close themselves when the
    // pointer leaves their window.
    let entered = !now.is_empty() && previous.is_empty();
    let left = now.is_empty() && !previous.is_empty();
    if entered {
        step_family(world, 6, 12)?;
        if warped(world) {
            return Ok(());
        }
    }
    if left {
        step_family(world, 6, 13)?;
        if warped(world) {
            return Ok(());
        }
    }
    // ---- End Step ----
    step_event(world, 0)?;
    if warped(world) {
        return Ok(());
    }

    // ---- motion applied to positions (FUN_004ac034), then the draw pass ----
    // The runner's order is draw FIRST, then collision, then End of Draw
    // (FUN_0053e53c: ab34 -> 539bb4 -> a8b4(2)). The port had collision before
    // the draw pass, which changes what a Draw event sees on the frame it
    // collides and lets a collision kill an instance before it is drawn.
    let ids: Vec<i32> = world.live().map(|i| i.id).collect();
    for id in ids {
        if let Some(inst) = world.instances.iter_mut().find(|i| i.id == id) {
            apply(inst);
        }
    }
    // The motion moved instances behind the bbox cache's back; the boundary
    // checks and the collision phase must see post-motion positions.
    world.invalidate_boxes();

    // ---- Outside Room / Outside View boundary events (FUN_0053ab34) ----
    // The draw pass dispatches (7,0) for an instance whose position left the
    // room, and (7,40+i)/(7,50+i) for the view rectangles. The game uses
    // (7,0) heavily (every projectile and monster kills itself) and (7,40)
    // for HUD placement, so these are not decorative.
    boundary_events(world)?;
    if warped(world) {
        return Ok(());
    }

    // ---- render pass (the runner's FUN_0053ab34): views move first (the
    // game's own draw code reads view_xview to place the minimap and the HUD),
    // then the depth-sorted merge dispatches each visible instance's Draw event
    // inline. An object with a sprite and no Draw event has that sprite drawn
    // in its place, which is GM's rule.
    world.update_views();
    // The camera moved; hand the new rect to the renderer before any Draw
    // event runs. Without this the renderer kept the room-enter snapshot and
    // the world never scrolled even though `view_xview` was changing.
    renderer.set_view(world.views.draw_rect().map(|_| &world.views.list[0]));
    // Draw order is depth descending; at equal depth an INSTANCE draws before
    // a tile (the runner's merge in FUN_004befb4 picks the instance branch on
    // the tie), instances in creation order, tiles in room order.
    world.draw.begin();
    let mut ordered: Vec<(f64, u8, i32, DrawItem)> = world
        .live()
        .filter(|i| i.visible)
        .map(|i| (i.depth, 0u8, i.id, DrawItem::Instance(i.id)))
        .collect();
    for (i, t) in world.tiles.iter().enumerate() {
        ordered.push((t.7, 1u8, i as i32, DrawItem::Tile(i)));
    }
    ordered.sort_by(|a, b| {
        b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2))
    });
    for item in &ordered {
        match &item.3 {
            DrawItem::Tile(i) => {
                let (x, y, bg, sx, sy, w, h, _) = world.tiles[*i];
                world.draw.tile(x as f64, y as f64, bg, sx, sy, w, h);
            }
            DrawItem::Instance(id) => draw_instance(world, *id)?,
        }
    }
    renderer.begin(room_size.0, room_size.1);
    renderer.ops(&world.draw.ops);
    renderer.end();

    // ---- collision (FUN_00539bb4), AFTER the draw pass ----
    collision::phase(world)?;
    if warped(world) {
        return Ok(());
    }
    // ---- End of Draw (FUN_0053a8b4(2)) ----
    step_event(world, 2)?;
    if warped(world) {
        return Ok(());
    }

    // ---- animation advance: image_index += image_speed, wrapping at the
    // sprite's sub-image count, and Animation End (7,7) fires on wrap ----
    let ids: Vec<i32> = world.live().map(|i| i.id).collect();
    for id in ids {
        let frames = world.sprite_frame_count(id);
        let wrapped = {
            let Some(inst) = world.instances.iter_mut().find(|i| i.id == id) else {
                continue;
            };
            advance_animation(inst, frames)
        };
        if wrapped {
            dispatch(world, id, 7, 7)?;
            if warped(world) {
                return Ok(());
            }
        }
    }
    world.clock += 1;
    Ok(())
}

fn warped(world: &World) -> bool {
    world.room_change.is_some()
}

/// The runner's boundary events, from the draw pass `FUN_0053ab34`:
///
/// * `(7, 0)` Outside Room — the instance's position left the room rectangle.
///   Every projectile and monster in the game kills itself here.
/// * `(7, 40 + i)` Outside View i and `(7, 50 + i)` Intersect Boundary View i —
///   the same test against each enabled view's rectangle. The HUD's
///   `statsbarthi` uses `(7, 40)` to follow view 0.
///
/// The runner runs the room test first, then per-view tests, each object-grouped.
fn boundary_events(world: &mut World) -> Result<(), Error> {
    let (rw, rh) = (world.room_width as f64, world.room_height as f64);
    let outside: Vec<i32> = world
        .live()
        .filter(|i| i.x < 0.0 || i.x > rw || i.y < 0.0 || i.y > rh)
        .map(|i| i.id)
        .collect();
    for id in object_grouped(world, outside) {
        if world.get_ref(id).is_none() {
            continue;
        }
        dispatch(world, id, 7, 0)?;
        if world.room_change.is_some() {
            return Ok(());
        }
    }
    if !world.views.enabled {
        return Ok(());
    }
    let views: Vec<(usize, i32, i32, i32, i32)> = world
        .views
        .list
        .iter()
        .enumerate()
        .filter(|(_, v)| v.visible)
        .map(|(i, v)| (i, v.xview, v.yview, v.wview, v.hview))
        .collect();
    for (i, vx, vy, vw, vh) in views {
        let (x0, y0, x1, y1) = (vx as f64, vy as f64, (vx + vw) as f64, (vy + vh) as f64);
        let outside: Vec<i32> = world
            .live()
            .filter(|inst| inst.x < x0 || inst.x > x1 || inst.y < y0 || inst.y > y1)
            .map(|inst| inst.id)
            .collect();
        for id in object_grouped(world, outside) {
            if world.get_ref(id).is_none() {
                continue;
            }
            dispatch(world, id, 7, 40 + i as u32)?;
            if world.room_change.is_some() {
                return Ok(());
            }
        }
        // Intersect Boundary View: the instance's bbox meets the view edge.
        let touching: Vec<i32> = world
            .live()
            .filter(|inst| match world.bbox_of(inst.id) {
                Some(b) => {
                    b.left <= x1 && b.right >= x0 && b.top <= y1 && b.bottom >= y0
                        && (b.left <= x0 || b.right >= x1 || b.top <= y0 || b.bottom >= y1)
                }
                None => false,
            })
            .map(|inst| inst.id)
            .collect();
        for id in object_grouped(world, touching) {
            if world.get_ref(id).is_none() {
                continue;
            }
            dispatch(world, id, 7, 50 + i as u32)?;
            if world.room_change.is_some() {
                return Ok(());
            }
        }
    }
    Ok(())
}

/// The runner dispatches each event object-grouped: FUN_00539974 builds, per
/// sub-event, an ascending object-id list, so every instance of the lowest
/// object id handles the event before any instance of the next object. Within
/// one object, instances run in creation (slot) order — a stable sort by
/// object id over the creation-ordered list preserves that.
fn object_grouped(world: &World, ids: Vec<i32>) -> Vec<i32> {
    // One id -> (object, slot) index instead of a linear scan per id. The
    // old position() lookup made every event phase quadratic in the number of
    // instances (the cage has 600+), which showed up as milliseconds per frame.
    let index: std::collections::HashMap<i32, (usize, usize)> = world
        .instances
        .iter()
        .enumerate()
        .map(|(slot, inst)| (inst.id, (inst.object, slot)))
        .collect();
    let mut keyed: Vec<(usize, usize, i32)> = ids
        .into_iter()
        .filter_map(|id| index.get(&id).map(|(object, slot)| (*object, *slot, id)))
        .collect();
    keyed.sort_by_key(|(object, slot, _)| (*object, *slot));
    keyed.into_iter().map(|(_, _, id)| id).collect()
}

/// Dispatch a family/sub-event pair to the given instances only.
fn step_family_to(world: &mut World, group: u32, kind: u32, ids: &[i32]) -> Result<(), Error> {
    for id in object_grouped(world, ids.to_vec()) {
        if world.get_ref(id).is_none() {
            continue;
        }
        dispatch(world, id, group, kind)?;
        if world.room_change.is_some() {
            return Ok(());
        }
    }
    Ok(())
}

/// Dispatch a family/sub-event pair to every live instance.
fn step_family(world: &mut World, group: u32, kind: u32) -> Result<(), Error> {
    let ids: Vec<i32> = object_grouped(world, world.live().map(|i| i.id).collect());
    for id in ids {
        if world.get_ref(id).is_none() {
            continue;
        }
        dispatch(world, id, group, kind)?;
        if world.room_change.is_some() {
            return Ok(());
        }
    }
    Ok(())
}

/// Dispatch a Step-family sub-event to every live instance.
fn step_event(world: &mut World, event: u32) -> Result<(), Error> {
    let ids: Vec<i32> = object_grouped(world, world.live().map(|i| i.id).collect());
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

/// Advance `image_index` by `image_speed`, wrapping at `frames` (the sprite's
/// sub-image count). Returns true when the index wrapped this call — the
/// runner dispatches the Animation End event (7,7) on that wrap.
pub fn advance_animation(inst: &mut Instance, frames: f64) -> bool {
    inst.image_index += inst.image_speed;
    // FUN_0053e53c: `t = ROUND(image_index); n = frame_count(inst);
    // if n <= t { image_index -= n; dispatch(7, 7) }` — the comparison is on
    // the ROUNDED index (FUN_004238e8), and the wrap subtracts ONE frame count
    // rather than taking a modulus, so a speed larger than the frame count
    // wraps by one per frame and keeps firing until it is back in range.
    let rounded = inst.image_index.round();
    if frames > 0.0 && frames <= rounded {
        inst.image_index -= frames;
        return true;
    }
    false
}
