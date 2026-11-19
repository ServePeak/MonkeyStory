//! The per-frame loop, transcribed from `FUN_0053e53c`.
//!
//! Order, and this is the runner's, not GM's documentation:
//!   pre-step position snapshot per instance
//!   Begin Step (def 3, event 1)
//!   timeline, alarm, keyboard, joystick, mouse
//!   Step (def 3, event 0)
//!   friction, gravity and x/y motion per instance
//!   boundary events: Outside Room (7,0), Outside View (7,40+i),
//!     Intersect Boundary View (7,50+i)
//!   collision (def 4)
//!   End Step (def 3, event 2)
//!   Draw events (they read the CURRENT view), then the view follows
//!   the draw list is presented through the NEW view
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
    // `draw_set_alpha` is runner-global, but the game treats it as an event
    // local: every Draw event starts opaque and sets the alpha it wants. The
    // status keeper leaves 0.7 behind, and the NPC shop (depth -11, drawn just
    // after it) inherited that value, making its panel translucent. Resetting
    // once per Draw event keeps deliberate alpha sequences inside an event
    // (set alpha, draw, set alpha, draw) intact while stopping the leak into
    // the next object.
    world.draw.state.alpha = 1.0;
    let Some(inst) = world.get_ref(id) else { return Ok(()) };
    let object = inst.object;
    // The lookup walks the object's parent chain (FUN_004b1e34), so a child
    // with no Draw event of its own runs the parent's Draw. Asking the object
    // definition directly skipped that and fell back to the implicit sprite.
    let has_draw = !crate::events::action_lists(world, object, 8, 0).is_empty();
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
    /// The mouse wheel edges: event (6,60) is wheel up, (6,61) wheel down.
    pub wheel_up: bool,
    pub wheel_down: bool,
}

impl Input {
    pub fn empty() -> Self {
        Input::default()
    }
}

/// The room layers a frame should draw behind the instances.
pub struct FrameBackground<'a> {
    pub colour: u32,
    pub layers: &'a [gmdata::room::BackgroundLayer],
    pub room: (u32, u32),
}

/// Run one frame without room background layers (tests and headless helpers
/// that supply their own renderer).
pub fn frame(world: &mut World, renderer: &mut dyn Renderer, input: &Input, room_size: (u32, u32)) -> Result<(), Error> {
    frame_with_background(world, renderer, input, room_size, None)
}

/// Run one frame and draw the room's behind background layers after the camera
/// follows, before the world instances. The front end passes its layers here
/// rather than drawing them before `frame`: doing it before meant the
/// backgrounds used the previous frame's view while every instance used the
/// new one, which is the reported background jump when the camera panned.
pub fn frame_with_background(
    world: &mut World,
    renderer: &mut dyn Renderer,
    input: &Input,
    room_size: (u32, u32),
    background: Option<FrameBackground<'_>>,
) -> Result<(), Error> {
    world.room_change = None;
    // A previous frame's dead records are kept only while its action lists
    // finish, never across a frame boundary.
    world.purge_dead();
    // The key table is state the GML reads, so it moves into the world; the
    // keyboard phase below still dispatches the events as the runner does.
    world.set_input(input.clone());

    // ---- pre-step: the runner snapshots the old position; gravity and
    // friction are NOT here. FUN_0053e53c applies them in the motion pass
    // after Step (`FUN_004ac034`), then applies x/y. ----
    let ids: Vec<i32> = world.live().map(|i| i.id).collect();
    for id in ids {
        if let Some(inst) = world.instances.iter_mut().find(|i| i.id == id) {
            inst.xprevious = inst.x;
            inst.yprevious = inst.y;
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
    // Escape closes the newest in-game window instead of the process. The
    // runner's Escape key is a quit key and the game data only binds it to the
    // menu toggle; a host that quits on Escape makes the game's windows
    // unclosable with the key every player reaches for. Close through the
    // window's own close button, then consume the key so the menu does not
    // toggle underneath the window that just closed. With no window open the
    // key still reaches the game (Menubutton toggles the menu).
    if world.input.pressed.contains(&27) && world.close_top_window()? {
        world.input.pressed.retain(|key| *key != 27);
        world.input.keys.retain(|key| *key != 27);
    }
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
        // 12/13 are the runner's generic global press/release events: it
        // dispatches them once per pressed/released button, to every instance.
        step_family(world, 6, 12)?;
        step_family(world, 6, 53 + *button)?;
        if warped(world) {
            return Ok(());
        }
    }
    for button in &mouse_released {
        step_family_to(world, 6, 7 + *button, &hits)?;
        step_family(world, 6, 13)?;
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
    // The runner's enter/leave pass walks the event table's object list, so
    // instances run object-grouped, not in numeric id order.
    let entering: Vec<i32> = now.difference(&previous).copied().collect();
    for id in object_grouped(world, entering) {
        if world.get_ref(id).map(|i| i.alive).unwrap_or(false) {
            dispatch(world, id, 6, 10)?;
        }
    }
    let leaving: Vec<i32> = previous.difference(&now).copied().collect();
    for id in object_grouped(world, leaving) {
        if world.get_ref(id).map(|i| i.alive).unwrap_or(false) {
            dispatch(world, id, 6, 11)?;
        }
    }
    // FUN_0053a280's tail reads the wheel edges and dispatches the two global
    // wheel events, (6,60) and (6,61), to every instance. The old port had
    // labelled 60/61 as global enter/leave and dispatched 12/13 on hover; the
    // event-label table (0051b104) says 60/61 are Mouse Wheel Up/Down, and the
    // game's job-skill tables listen on exactly those two events.
    if world.input.wheel_up {
        step_family(world, 6, 60)?;
        if warped(world) {
            return Ok(());
        }
    }
    if world.input.wheel_down {
        step_family(world, 6, 61)?;
        if warped(world) {
            return Ok(());
        }
    }
    // ---- Step (FUN_0053a8b4(0)) ----
    step_event(world, 0)?;
    if warped(world) {
        return Ok(());
    }

    // ---- motion: friction and gravity, then x/y (FUN_004ac034) ----
    let ids: Vec<i32> = world.live().map(|i| i.id).collect();
    for id in ids {
        if let Some(inst) = world.instances.iter_mut().find(|i| i.id == id) {
            pre_step(inst);
            apply(inst);
        }
    }
    // The motion moved instances behind the bbox cache's back; the boundary
    // checks and the collision phase must see post-motion positions.
    world.invalidate_boxes();
    // The player is bounded at the room's top edge like the side walls bound
    // it horizontally. Some maps have a one-tile ceiling with a wider mask or
    // a gap at its seam; without this the Monkey's origin crossed y=0 and the
    // game's Outside Room event (7,0) ran `x=xdrop; y=ydrop`, teleporting the
    // player back to the room-start position. Clamp before that event sees it.
    keep_player_inside_the_room_top(world);

    // ---- Outside Room / Outside View boundary events (FUN_0053ab34) ----
    // The runner's boundary pass dispatches (7,0) for an instance whose position
    // left the room, and (7,40+i)/(7,50+i) for the view rectangles. The game
    // uses (7,0) heavily (every projectile and monster kills itself) and (7,40)
    // for HUD placement, so these are not decorative.
    boundary_events(world)?;
    if warped(world) {
        return Ok(());
    }

    // ---- collision (FUN_00539bb4) ----
    collision::phase(world)?;
    if warped(world) {
        return Ok(());
    }
    // ---- End Step (FUN_0053a8b4(2)) ----
    let windows_before = world.window_roots();
    step_event(world, 2)?;
    if warped(world) {
        return Ok(());
    }
    // A window root can reposition itself in End Step (Stats does, from its
    // drag handle) after the children's Step already read the old position.
    // Carry the whole window now, before Draw, or its numbers appear at the
    // mouse-spawn point for one frame.
    world.settle_window_children(&windows_before);
    face_sprites(world);

    // ---- Draw events (FUN_0053ab34), then view follow, then presentation.
    // The runner's Draw events read the view as it stood at the start of the
    // frame. FUN_004bf830 then calls the follow routine FUN_004beca4 BEFORE it
    // presents the draw list, so the world is presented through the camera that
    // just followed the player. FUN_004af130 after that is the animation
    // advance, not a view advance. Keeping the old port order (present, then
    // follow) put both the world and the HUD one frame behind.
    // Draw order is depth descending; at equal depth an INSTANCE draws before
    // a tile (the runner's merge in FUN_004befb4 picks the instance branch on
    // the tie), instances in creation order, tiles in room order.
    world.draw.begin();
    let draw_view = world.views.list.first().copied();
    let mut ordered: Vec<(f64, u32, u8, i32, DrawItem)> = world
        .live()
        .filter(|i| i.visible)
        .map(|i| {
            let depth = match world.objects.get(i.object).map(|o| o.name.as_str()) {
                // The key configuration is the one modal layer above the HUD:
                // it covers the whole screen and must not be cut by the status
                // bar. This is what the game's own -42/-33/-30 depths express,
                // made explicit so the HUD overlay cannot overtake it.
                Some("Keyconfiggg" | "Configobject" | "Closekeyconfig") => -70.0,
                // SCOREKEEP draws the player's overhead name and nameplate at
                // the player's own depth, so a foreground object that covers
                // the Monkey covers the name too. Its data depth is -10, which
                // still floats it over foreground objects between -9 and -3;
                // the reported symptom was exactly that. Its bottom status
                // strip is lifted later, op by op, so this does not move the
                // HUD. If there is no player (tests, menus), keep the data
                // depth.
                Some("SCOREKEEP") => world
                    .live()
                    .find(|p| p.object == 0)
                    .map(|p| p.depth)
                    .unwrap_or(i.depth),
                // Everything else keeps its data depth.
                _ => i.depth,
            };
            (depth, i.ui_group, 0u8, i.id, DrawItem::Instance(i.id))
        })
        .collect();
    for (i, t) in world.tiles.iter().enumerate() {
        ordered.push((t.7, 0, 1u8, i as i32, DrawItem::Tile(i)));
    }
    // Depth descending, then creation order — except inside the window band
    // (-15..=-9), where a window's whole UI plane is one layer. Windows are
    // all depth -10 by data, their drawers -12/-14, so two open windows would
    // otherwise weave their text through the other's background. Comparing
    // planes only when both depths are in the band leaves the world, HUD
    // (-21) and menus (-40) ordered by depth exactly as before.
    let in_band = |d: f64| (-15.0..=-9.0).contains(&d);
    ordered.sort_by(|a, b| {
        if in_band(a.0) && in_band(b.0) {
            a.1.cmp(&b.1).then(b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal))
                .then(a.2.cmp(&b.2)).then(a.3.cmp(&b.3))
        } else {
            b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal)
                .then(a.2.cmp(&b.2)).then(a.3.cmp(&b.3))
        }
    });
    // The op ranges of the HUD instances. Only the bottom strip of SCOREKEEP
    // and draw.bars is promoted above the menu/key layers; the rest of those
    // objects is ordinary screen-space content (the pet panel) or world-space
    // content (SCOREKEEP's overhead name).
    let mut hud_ranges: Vec<(usize, usize)> = Vec::new();
    // The bottom-right MENU button lives inside the status bar's screen area.
    // The bar is opaque and lifted above the menus, so the button has to come
    // after the lifted strip or it disappears under the bar (its click still
    // works, which is exactly the reported "menu button gone").
    let mut menu_ranges: Vec<(usize, usize)> = Vec::new();
    // The key configuration is a modal layer. Its ops are kept separately and
    // appended after the lifted status strip, so the strip cannot cut it.
    let mut key_ranges: Vec<(usize, usize)> = Vec::new();
    // The game's own cursor is a normal instance, but it must never disappear
    // under a window/status bar/menu. Keep its ops last, after every other
    // layer (including the modal key configuration).
    let mut cursor_ranges: Vec<(usize, usize)> = Vec::new();
    // Windows, menus, the shop, the cursor and HUD objects draw with
    // `view_xview`/`view_yview` already added. They form the overlay layer,
    // which is presented without the camera at all.
    let mut screen_ranges: Vec<(usize, usize)> = Vec::new();
    for item in &ordered {
        let start = world.draw.ops.len();
        match &item.4 {
            DrawItem::Tile(i) => {
                let (x, y, bg, sx, sy, w, h, _) = world.tiles[*i];
                world.draw.tile(x as f64, y as f64, bg, sx, sy, w, h);
            }
            DrawItem::Instance(id) => draw_instance(world, *id)?,
        }
        if let DrawItem::Instance(id) = item.4 {
            let hud = world
                .get_ref(id)
                .and_then(|i| world.objects.get(i.object))
                .map(|o| matches!(o.name.as_str(), "SCOREKEEP" | "draw.bars"))
                .unwrap_or(false);
            if hud {
                hud_ranges.push((start, world.draw.ops.len()));
            }
            let is_keyconfig = world
                .get_ref(id)
                .and_then(|i| world.objects.get(i.object))
                .map(|o| matches!(o.name.as_str(), "Keyconfiggg" | "Configobject" | "Closekeyconfig"))
                .unwrap_or(false);
            if is_keyconfig {
                key_ranges.push((start, world.draw.ops.len()));
            }
            let is_menu_button = world
                .get_ref(id)
                .and_then(|i| world.objects.get(i.object))
                .map(|o| o.name == "Menubutton")
                .unwrap_or(false);
            if is_menu_button {
                menu_ranges.push((start, world.draw.ops.len()));
            }
            let is_cursor = world
                .get_ref(id)
                .and_then(|i| world.objects.get(i.object))
                .map(|o| o.name == "cursorobject")
                .unwrap_or(false);
            if is_cursor {
                cursor_ranges.push((start, world.draw.ops.len()));
            }
            let overlay = world
                .get_ref(id)
                .map(|i| {
                    let name = world
                        .objects
                        .get(i.object)
                        .map(|o| o.name.as_str())
                        .unwrap_or("");
                    // SCOREKEEP draws both an overhead world name and the
                    // bottom screen strip; its ops are split by `lifted`
                    // below, so the whole instance is not an overlay. Every
                    // other window-band/UI-depth instance is.
                    if name == "SCOREKEEP" {
                        return false;
                    }
                    i.ui_group != 0
                        || i.depth <= -16.0
                        || (-15.0..=-9.0).contains(&i.depth)
                })
                .unwrap_or(false);
            if overlay {
                screen_ranges.push((start, world.draw.ops.len()));
            }
        }
    }
    // FUN_004beca4 (called by FUN_004bf830) updates the camera after the Draw
    // events and before the draw list is handed to the renderer.
    world.update_views();
    // Windows are screen-space UI: after the camera follows, carry every open
    // window by the same delta so its next Draw still lands on the same screen
    // pixel. Stats and the shop also write `view_xview + ...` in their Step, so
    // the carry is overwritten by the same value for them; the skill table and
    // inventory have no such Step and used to slide away with the old view.
    if let (Some(old), Some(new)) = (draw_view, world.views.list.first().copied()) {
        world.carry_windows_across_camera(
            (old.xview as f64, old.yview as f64),
            (new.xview as f64, new.yview as f64),
        );
    }
    // Backgrounds are drawn after the follow for the same reason the instances
    // are: `FUN_004bf830` calls `FUN_004beca4` before its draw pass. Drawing
    // them from the caller before this function used the old view and made the
    // scenery one frame behind the platforms.
    let view = world.views.draw_rect().map(|_| &world.views.list[0]);
    if let Some(background) = background.as_ref() {
        renderer.background_layers(view, background.colour, background.layers, background.room);
    }
    // The status bar is the bottom band of the view the Draw events read. This
    // is a classification, not a coordinate shift: the bar is drawn from the
    // overlay layer with no camera transform.
    let bottom = draw_view
        .map(|v| v.yview as f64 + v.hview as f64 - 60.0)
        .unwrap_or(room_size.1 as f64 - 60.0);
    let lifted = |index: usize, op: &crate::draw::Op| {
        hud_ranges
            .iter()
            .any(|&(start, end)| index >= start && index < end && op.top() >= bottom)
    };
    let keyed = |index: usize| key_ranges.iter().any(|&(start, end)| index >= start && index < end);
    let menu = |index: usize| menu_ranges.iter().any(|&(start, end)| index >= start && index < end);
    let cursor = |index: usize| cursor_ranges.iter().any(|&(start, end)| index >= start && index < end);
    let screen = |index: usize| screen_ranges.iter().any(|&(start, end)| index >= start && index < end);
    let mut world_ops = Vec::new();
    let mut screen_ops = Vec::new();
    let mut strip = Vec::new();
    let mut menu_ops = Vec::new();
    let mut keys = Vec::new();
    let mut cursor_ops = Vec::new();
    for (index, op) in std::mem::take(&mut world.draw.ops).into_iter().enumerate() {
        if cursor(index) {
            cursor_ops.push(op);
        } else if keyed(index) {
            keys.push(op);
        } else if menu(index) {
            menu_ops.push(op);
        } else if lifted(index, &op) {
            strip.push(op);
        } else if screen(index) {
            screen_ops.push(op);
        } else {
            world_ops.push(op);
        }
    }
    // The overlay is a separate layer: screen windows/shop first, then the
    // opaque HUD strip, the menu, the modal key configuration and finally the
    // cursor. It is drawn after the world layer without a view, so no camera
    // delta can ever move it.
    let mut overlay = screen_ops;
    overlay.extend(strip);
    overlay.extend(menu_ops);
    overlay.extend(keys);
    overlay.extend(cursor_ops);
    // The game draws overlays in room coordinates too: their Draw/Step code
    // adds `view_xview`/`view_yview` (or uses `mouse_x`, which is a room
    // coordinate). Convert that old-view space to physical screen space once;
    // this is what pins them while the camera follows. It is not the one-frame
    // `new - old` correction that used to be applied after presentation.
    if let Some(view) = draw_view {
        if view.xview != 0 || view.yview != 0 {
            for op in &mut overlay {
                op.shift(-(view.xview as f64), -(view.yview as f64));
            }
        }
    }
    world.draw.ops = world_ops;
    world.draw.overlay = overlay;
    renderer.set_view(view);
    renderer.begin(room_size.0, room_size.1);
    renderer.ops(&world.draw.ops);
    renderer.set_view(None);
    renderer.ops(&world.draw.overlay);
    // Foreground room layers are drawn by the caller after `frame`; restore
    // the camera so they still move with the world.
    renderer.set_view(view);
    renderer.end();

    // ---- animation advance (FUN_004af130): image_index += image_speed,
    // wrapping at the sprite's sub-image count, and Animation End (7,7) fires
    // on wrap ----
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
    // image_index selects the mask frame (FUN_004a4d84 modulo), so a change
    // can change an instance's collision box. The cache belongs to this frame.
    world.invalidate_boxes();
    world.purge_dead();
    world.clock += 1;
    Ok(())
}

fn warped(world: &World) -> bool {
    world.room_change.is_some()
}

/// Keep the player's origin and mask inside the room's top edge. The side
/// walls already do this horizontally; the top edge is where a ceiling seam or
/// a mask that starts above the sprite can let the origin leave the room and
/// trigger Outside Room's "return to the room-start position" handler.
fn keep_player_inside_the_room_top(world: &mut World) {
    let players: Vec<i32> = world
        .live()
        .filter(|i| {
            world
                .objects
                .get(i.object)
                .map(|o| o.name == "Monkey")
                .unwrap_or(false)
        })
        .map(|i| i.id)
        .collect();
    for id in players {
        let top = world.bbox_of(id).map(|b| b.top);
        let y = world.get_ref(id).map(|i| i.y).unwrap_or(0.0);
        let lift = match top {
            Some(top) if top < 0.0 => -top,
            _ if y < 0.0 => -y,
            _ => 0.0,
        };
        if lift > 0.0 {
            if let Ok(inst) = world.get(id) {
                inst.y += lift;
                if inst.vspeed < 0.0 {
                    inst.vspeed = 0.0;
                }
            }
        }
    }
}

/// Keep an animated actor's sprite on the side it is actually moving.
///
/// The game swaps its directional animations by hand. NUB's facing/movement
/// code is Alarm 2, which nothing ever arms (Create does not set alarm[2]),
/// and the collision handler chooses sprite 16 or 19 from `hspeed = 0` rather
/// than from the sign. A bounce off the left wall therefore reverses hspeed to
/// positive while the handler still paints the left-facing sprite. NPCs have
/// the same problem with their own stems (for example `MoopL`/`MoopR`) and no
/// per-frame code at all. The pairing table is built from every L/R sprite
/// name, so this is not an enemy list: any object whose current sprite has a
/// direction pair follows its horizontal motion. The player is skipped because
/// its own attack/stand animations are chosen by its state machine.
fn face_sprites(world: &mut World) {
    let ids: Vec<i32> = world.live().filter(|i| i.object != 0).map(|i| i.id).collect();
    for id in ids {
        let Some(inst) = world.instances.iter().find(|i| i.id == id) else { continue };
        if inst.hspeed == 0.0 {
            continue;
        }
        let Some(&(left, right)) = world.facing_pairs.get(&inst.sprite_index) else { continue };
        let wanted = if inst.hspeed < 0.0 { left } else { right };
        if wanted != inst.sprite_index {
            if let Some(inst) = world.instances.iter_mut().find(|i| i.id == id) {
                inst.sprite_index = wanted;
            }
        }
    }
}

/// The runner's boundary events, from `FUN_0053ab34` (before collision and draw):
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
        if !world.get_ref(id).map(|i| i.alive).unwrap_or(false) {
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
            if !world.get_ref(id).map(|i| i.alive).unwrap_or(false) {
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
            if !world.get_ref(id).map(|i| i.alive).unwrap_or(false) {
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
        if !world.get_ref(id).map(|i| i.alive).unwrap_or(false) {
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
    object_phase(world, group, kind)
}

/// Dispatch a Step-family sub-event to every live instance.
fn step_event(world: &mut World, event: u32) -> Result<(), Error> {
    object_phase(world, 3, event)
}

/// The runner's object-grouped phase (`FUN_0053a8b4` and the keyboard/mouse
/// dispatcher): it walks the event table's objects in order, and for EACH
/// object reads that object's live-instance list *at that moment*. An instance
/// created by an earlier object's event is therefore visible when its own
/// object's turn comes later in the same phase, and its event runs this frame.
///
/// A global snapshot of ids before the phase is wrong in a way the game
/// notices: `Stats`'s Step creates the eight stat buttons, their Steps see
/// `AP < 1` and kill themselves, and because the buttons' object ids sort after
/// `Stats`, the runner reaches them in the same frame and they never draw. With
/// the snapshot they survived to Draw on alternate frames and the buttons
/// visibly flashed.
fn object_phase(world: &mut World, group: u32, kind: u32) -> Result<(), Error> {
    let object_count = world.objects.len();
    for object in 0..object_count {
        // The count is read now, not before the phase. Instances of THIS object
        // created while it is being processed are past the count and wait for
        // the next frame, exactly as the runner's count-bounded inner loop does.
        let ids: Vec<i32> = world
            .instances
            .iter()
            .filter(|i| i.alive && i.object == object)
            .map(|i| i.id)
            .collect();
        for id in ids {
            if world.get_ref(id).map(|i| i.alive).unwrap_or(false) {
                dispatch(world, id, group, kind)?;
                if world.room_change.is_some() {
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

/// Advance `image_index` by `image_speed`, wrapping at `frames` (the sprite's
/// sub-image count). Returns true when the index wrapped this call — the
/// runner dispatches the Animation End event (7,7) on that wrap.
pub fn advance_animation(inst: &mut Instance, frames: f64) -> bool {
    inst.image_index += inst.image_speed;
    // FUN_0053e53c: `t = FUN_004238e8(image_index); n = frame_count(inst);
    // if n <= t { image_index -= n; dispatch(7, 7) }`. FUN_004238e8 is NOT
    // ROUND: 0x004034a4 switches the x87 control word to truncation and then
    // FUN_004238e8 subtracts one when the input is below zero, so it is the
    // floor-with-epsilon the collision pixel core also uses. The old port used
    // Rust's `round()`, which wrapped at 1.5 for a two-frame sprite and made
    // every animation run one quarter-cycle early. The wrap subtracts ONE
    // frame count rather than taking a modulus, so a speed larger than the
    // count wraps by one per frame and keeps firing until it is back in range.
    let reached = inst.image_index.floor();
    if frames > 0.0 && frames <= reached {
        inst.image_index -= frames;
        return true;
    }
    false
}
