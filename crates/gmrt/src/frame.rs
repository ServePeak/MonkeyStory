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
#[derive(Debug)]
enum DrawItem {
    Instance(i32),
    Tile(usize),
}

/// Draw one instance: its Draw event when the object has one, otherwise its
/// current sprite — the runner's own rule for objects without a Draw event.
fn draw_instance(world: &mut World, id: i32) -> Result<(), Error> {
    // No alpha reset here. `draw_set_alpha` writes the runner's global double
    // and nothing resets it between Draw events; SCOREKEEP's 0.7 reaches the
    // NPC shop at depth -11 exactly as it does in the shipped frames.
    let Some(inst) = world.get_ref(id) else {
        return Ok(());
    };
    let object = inst.object;
    // The lookup walks the object's parent chain (FUN_004b1e34), so a child
    // with no Draw event of its own runs the parent's Draw. Asking the object
    // definition directly skipped that and fell back to the implicit sprite.
    let has_draw = world.has_actions_cached(object, 8, 0);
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
        world
            .draw
            .implicit_sprite(sprite, subimg, x, y, xs, ys, inst.angle);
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
    /// No input held, at the origin.
    pub fn empty() -> Self {
        Input::default()
    }

    /// Reset for the next frame while keeping each vector's capacity. Both
    /// shells used to build a fresh `Input` per frame, so the eight small
    /// tables were reallocated 30 times a second.
    pub fn clear(&mut self) {
        self.keys.clear();
        self.pressed.clear();
        self.released.clear();
        self.mouse.clear();
        self.chars.clear();
        self.mouse_pressed.clear();
        self.mouse_released.clear();
        self.wheel_up = false;
        self.wheel_down = false;
        self.mouse_x = 0.0;
        self.mouse_y = 0.0;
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
pub fn frame(
    world: &mut World,
    renderer: &mut dyn Renderer,
    input: &Input,
    room_size: (u32, u32),
) -> Result<(), Error> {
    frame_with_background(world, renderer, input, room_size, None)
}

/// The keyboard/mouse phase of the frame: Escape closes the top window,
/// then held/pressed/released key and mouse events, enter/leave and wheel
/// events dispatch. Returns true when a handler warped the room, meaning
/// the rest of the frame is abandoned.
fn input_events(world: &mut World) -> Result<bool, Error> {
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
    // Clones, deliberately: the tables stay in `world.input` for the next
    // frame's edge derivation and for handlers reading `keyboard_check` /
    // `mouse_check_button` mid-dispatch. Taking them out emptied the held
    // mouse table, so the following frame derived no release edge.
    let held = world.input.keys.clone();
    let pressed_keys = world.input.pressed.clone();
    let released_keys = world.input.released.clone();
    let mouse = world.input.mouse.clone();
    let mouse_pressed = world.input.mouse_pressed.clone();
    let mouse_released = world.input.mouse_released.clone();
    // Event (5,0) is GameMaker's "No key" event. The Monkey's step uses it to
    // stop after a movement key is released and to put the standing sprite
    // back when `anim=0`; the runner fires it exactly when no key is held.
    // Dispatching only the held keys meant this event never ran at all.
    if held.is_empty() {
        step_family(world, 5, 0)?;
        if warped(world) {
            return Ok(true);
        }
    }
    for key in &held {
        step_family(world, 5, *key)?;
        if warped(world) {
            return Ok(true);
        }
    }
    for key in &pressed_keys {
        // ev_keypress is family 9, ev_keyrelease 10: the file's groups are GM's
        // enum (5 keyboard, 6 mouse, 7 other, 8 draw, 9 key press, 10 key
        // release), not an ordinal of the loader's table.
        step_family(world, 9, *key)?;
        if warped(world) {
            return Ok(true);
        }
    }
    for key in &released_keys {
        step_family(world, 10, *key)?;
        if warped(world) {
            return Ok(true);
        }
    }
    // Mouse sub-events, from the runner's label table: 0/1/2 are the buttons
    // held, 4/5/6 pressed, 7/8/9 released, 10 enter, 11 leave, and 50.. are the
    // global variants. Instance events go only to the instances under the
    // cursor (the engine's hit test); global ones go to everyone.
    if crate::debug::flags().trace && (!mouse_pressed.is_empty() || !mouse_released.is_empty()) {
        eprintln!(
            "mouse held {:?} pressed {:?} released {:?} at {},{}",
            mouse, mouse_pressed, mouse_released, world.input.mouse_x, world.input.mouse_y
        );
    }
    let hits = world.instances_at(world.input.mouse_x, world.input.mouse_y);
    let previous = std::mem::take(&mut world.mouse_over);
    // Move the new set straight in instead of cloning it: `mouse_over` is
    // written only here, so the enter/leave differences below can read it
    // back from the world (collected into vecs before any dispatch runs).
    world.mouse_over = hits.iter().copied().collect();
    for button in &mouse {
        step_family_to(world, 6, *button, &hits)?;
        step_family(world, 6, 50 + *button)?;
        if warped(world) {
            return Ok(true);
        }
    }
    for button in &mouse_pressed {
        if crate::debug::flags().trace {
            let hits_dbg = world.instances_at(world.input.mouse_x, world.input.mouse_y);
            for id in &hits_dbg {
                if let Some(r) = world.get_ref(*id) {
                    let nm = world
                        .objects
                        .get(r.object)
                        .map(|o| o.name.clone())
                        .unwrap_or_default();
                    eprintln!(
                        "press hit {} ({}) at {},{} bbox {:?}",
                        id,
                        nm,
                        r.x,
                        r.y,
                        world.bbox_of(*id)
                    );
                }
            }
            for i in world.live() {
                let nm = world
                    .objects
                    .get(i.object)
                    .map(|o| o.name.clone())
                    .unwrap_or_default();
                if nm == "Button" {
                    eprintln!(
                        "LIVE Button {} at {},{} visible {} bbox {:?}",
                        i.id,
                        i.x,
                        i.y,
                        i.visible,
                        world.bbox_of(i.id)
                    );
                }
            }
        }
        step_family_to(world, 6, 4 + *button, &hits)?;
        // 12/13 are the runner's generic global press/release events: it
        // dispatches them once per pressed/released button, to every instance.
        step_family(world, 6, 12)?;
        step_family(world, 6, 53 + *button)?;
        if warped(world) {
            return Ok(true);
        }
    }
    for button in &mouse_released {
        step_family_to(world, 6, 7 + *button, &hits)?;
        step_family(world, 6, 13)?;
        step_family(world, 6, 56 + *button)?;
        if warped(world) {
            return Ok(true);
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
    let mut entering: Vec<i32> = world.mouse_over.difference(&previous).copied().collect();
    object_grouped(world, &mut entering);
    for &id in &entering {
        if world.get_ref(id).map(|i| i.alive).unwrap_or(false) {
            dispatch(world, id, 6, 10)?;
        }
    }
    let mut leaving: Vec<i32> = previous.difference(&world.mouse_over).copied().collect();
    object_grouped(world, &mut leaving);
    for &id in &leaving {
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
            return Ok(true);
        }
    }
    if world.input.wheel_down {
        step_family(world, 6, 61)?;
        if warped(world) {
            return Ok(true);
        }
    }
    Ok(false)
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
    // A warp already pending at frame entry (set between frames by a
    // deferred dialog resume running `game_load`, web/mobile) reaches
    // the caller untouched: clearing it here orphaned the load.
    // In-frame warps are unaffected — they are set after this point
    // and return through the `warped` checks below as before.
    if world.room_change.is_some() {
        return Ok(());
    }
    world.room_change = None;
    world.frame_presented = false;
    world.frame_skipped = false;
    // A previous frame's dead records are kept only while its action lists
    // finish, never across a frame boundary.
    world.purge_dead();
    // The key table is state the GML reads, so it moves into the world; the
    // keyboard phase below still dispatches the events as the runner does.
    world.set_input(input.clone());
    // Wasm has no monotonic clock (`Instant::now` panics there); timing
    // is a desktop diagnostic, so the phase clock is only started natively.
    #[cfg(not(target_arch = "wasm32"))]
    let mut __phase_t = std::time::Instant::now();
    #[cfg(target_arch = "wasm32")]
    let mut __phase_t = std::time::Duration::ZERO;
    crate::timing::mark(crate::timing::Phase::PurgeInput, &mut __phase_t);

    // ---- pre-step: the runner snapshots the old position; gravity and
    // friction are NOT here. FUN_0053e53c applies them in the motion pass
    // after Step (`FUN_004ac034`), then applies x/y. ----
    // One pass over the vector: the ids were only collected to look each one
    // back up with a linear scan.
    for inst in world.instances.iter_mut() {
        if inst.alive {
            inst.xprevious = inst.x;
            inst.yprevious = inst.y;
        }
    }
    // ---- Begin Step ----
    step_event(world, 1)?;
    crate::timing::mark(crate::timing::Phase::BeginStep, &mut __phase_t);
    if warped(world) {
        return Ok(());
    }
    // ---- timeline: the game has none ----
    // ---- alarms ----
    alarms::phase(world)?;
    crate::timing::mark(crate::timing::Phase::Alarms, &mut __phase_t);
    if warped(world) {
        return Ok(());
    }
    if input_events(world)? {
        return Ok(());
    }
    // ---- Step (FUN_0053a8b4(0)) ----
    crate::timing::mark(crate::timing::Phase::InputEvents, &mut __phase_t);
    step_event(world, 0)?;
    crate::timing::mark(crate::timing::Phase::Step, &mut __phase_t);
    if warped(world) {
        return Ok(());
    }

    // ---- motion: friction and gravity, then x/y (FUN_004ac034) ----
    for inst in world.instances.iter_mut() {
        if inst.alive {
            pre_step(inst);
            apply(inst);
        }
    }
    // The motion moved instances behind the bbox cache's back; the boundary
    // checks and the collision phase must see post-motion positions.
    world.invalidate_boxes();
    // There is no ceiling clamp for the player. GameMaker lets the Monkey's
    // origin cross y=0 and dispatches Outside Room (7,0), whose handler in the
    // original game is `x=xdrop; y=ydrop` (restoring the coords saved in (7,4)).
    // The terminal-velocity cap is the only vspeed limit; it is not a ceiling
    // stop. The boundary pass below must see the out-of-bounds position.

    // ---- Outside Room / Outside View boundary events (FUN_0053ab34) ----
    // The runner's boundary pass dispatches (7,0) for an instance whose position
    // left the room, and (7,40+i)/(7,50+i) for the view rectangles. The game
    // uses (7,0) heavily (every projectile and monster kills itself) and (7,40)
    // for HUD placement, so these are not decorative.
    boundary_events(world)?;
    crate::timing::mark(crate::timing::Phase::Motion, &mut __phase_t);
    if warped(world) {
        return Ok(());
    }

    // ---- Draw events (FUN_0053ab34) ----
    // The runner records the draw list before collision and Step End; the
    // presentation below is the only part that follows them.
    let plan = dispatch_draw(world)?;
    crate::timing::mark(crate::timing::Phase::Draw, &mut __phase_t);
    if warped(world) {
        return Ok(());
    }

    // ---- collision (FUN_00539bb4) ----
    collision::phase(world)?;
    crate::timing::mark(crate::timing::Phase::Collision, &mut __phase_t);
    if warped(world) {
        return Ok(());
    }
    // ---- End Step (FUN_0053a8b4(2)) ----
    let mut windows_before = std::mem::take(&mut *world.window_roots_scratch.borrow_mut());
    world.window_roots_into(&mut windows_before);
    step_event(world, 2)?;
    if warped(world) {
        *world.window_roots_scratch.borrow_mut() = windows_before;
        return Ok(());
    }
    // A window root can reposition itself in End Step (Stats does, from its
    // drag handle) after the children's Step already read the old position.
    world.settle_window_children(&windows_before);
    *world.window_roots_scratch.borrow_mut() = windows_before;
    face_sprites(world);

    // ---- camera follow + presentation, after Draw/collision/Step End ----
    present(world, renderer, room_size, background.as_ref(), plan)?;
    world.frame_presented = true;
    crate::timing::mark(crate::timing::Phase::EndStepPresent, &mut __phase_t);

    // ---- animation advance (FUN_004af130): image_index += image_speed,
    // wrapping at the sprite's sub-image count, and Animation End (7,7) fires
    // on wrap ----
    // Resolve the frame count in one immutable pass, then advance by slot.
    // The old shape collected ids and searched the vector for each one, and a
    // hash lookup would invalidate the box cache once per instance.
    let mut animation = std::mem::take(&mut world.animation_scratch);
    animation.clear();
    animation.extend(
        world
            .instances
            .iter()
            .enumerate()
            .filter(|(_, i)| i.alive)
            .map(|(slot, i)| (slot, i.id, world.sprite_frame_count_for(i))),
    );
    for index in 0..animation.len() {
        let (slot, id, frames) = animation[index];
        let wrapped = {
            let Some(inst) = world.instances.get_mut(slot) else {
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
    world.animation_scratch = animation;
    // image_index selects the mask frame (FUN_004a4d84 modulo), so a change
    // can change an instance's collision box. The cache belongs to this frame.
    world.invalidate_boxes();
    world.purge_dead();
    world.clock += 1;
    Ok(())
}

/// Draw one frame without advancing the simulation: Draw events, the camera
/// follow, background layers and the classified ops. Extracted from `frame`
/// so a newly entered room can be fully composed before its window is swapped
/// in; presenting only the clear colour/behind layers flashed the room's gray
/// backing for one frame on every map change.
/// The recorded Draw phase: op ranges plus the view the Draw events read.
pub(crate) struct DrawPlan {
    hud_ranges: Vec<(usize, usize)>,
    key_ranges: Vec<(usize, usize)>,
    menu_ranges: Vec<(usize, usize)>,
    cursor_ranges: Vec<(usize, usize)>,
    screen_ranges: Vec<(usize, usize)>,
    draw_view: Option<crate::view::View>,
}

type OrderedItem = (f64, u32, f64, u8, i32, DrawItem);

/// Draw-classification buffers reused across frames. Five range vectors, the
/// UI-root map and the `ordered` sort vector were allocated on every frame and
/// dropped at the end of `present`; `World` keeps them now.
#[derive(Debug, Default)]
pub(crate) struct DrawPlanScratch {
    hud_ranges: Vec<(usize, usize)>,
    key_ranges: Vec<(usize, usize)>,
    menu_ranges: Vec<(usize, usize)>,
    cursor_ranges: Vec<(usize, usize)>,
    screen_ranges: Vec<(usize, usize)>,
    ui_roots: crate::world::U32Map<(i32, f64)>,
    ordered: Vec<OrderedItem>,
}

/// Run the Draw events (FUN_0053ab34) and classify their ops. The runner's
/// frame spine runs this BEFORE collision and Step End; only presentation
/// follows them. Keeping the phases separate is what lets the frame loop
/// honour that order.
pub(crate) fn dispatch_draw(world: &mut World) -> Result<DrawPlan, Error> {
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
    // The root of each UI plane sets the plane's effective depth. A window's
    // children can carry much deeper data depths (-12/-14, sometimes -20);
    // they must still draw inside their own window's plane rather than being
    // interleaved with the world by depth.
    let mut scratch = world.draw_plan_scratch.replace(DrawPlanScratch::default());
    let mut ui_roots = std::mem::take(&mut scratch.ui_roots);
    ui_roots.clear();
    for inst in world.live() {
        if inst.ui_group == 0 {
            continue;
        }
        let root = ui_roots
            .entry(inst.ui_group)
            .or_insert((i32::MAX, inst.depth));
        if inst.id < root.0 {
            *root = (inst.id, inst.depth);
        }
    }
    let mut ordered = std::mem::take(&mut scratch.ordered);
    ordered.clear();
    for i in world.live().filter(|i| i.visible) {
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
        // A UI instance sorts at its window root's depth, so the whole
        // plane is one layer; its own depth stays as the third key so a
        // panel still draws under its drawers.
        let plane_depth = if i.ui_group == 0 {
            depth
        } else {
            ui_roots.get(&i.ui_group).map(|(_, d)| *d).unwrap_or(depth)
        };
        ordered.push((
            plane_depth,
            i.ui_group,
            depth,
            0u8,
            i.id,
            DrawItem::Instance(i.id),
        ));
    }
    for (i, t) in world.tiles.iter().enumerate() {
        ordered.push((t.7, 0, t.7, 1u8, i as i32, DrawItem::Tile(i)));
    }
    // One lexicographic key for every item, so the order is a total order:
    //   plane depth descending, UI group ascending (older window below newer),
    //   the item's own depth descending (a window's panel under its drawers),
    //   instance-before-tile on a tie, then creation order.
    // A mixed UI/non-UI comparison no longer switches key schemes halfway
    // through, which used to make the comparator non-transitive.
    // Unstable: the comparator is a total order (the last keys are the unique
    // instance id / tile index), so no equal elements exist to reorder, and
    // `sort_by` allocated a 600-entry merge buffer every frame.
    // Pass 23: encoded-key sort (probe_sort_key: 0.68x the tuple comparator
    // on the measured cage shape, order-equivalence asserted there). The
    // key is exactly the comparator above, integerised: plane depth
    // descending (order-preserving bits, reversed), UI group ascending,
    // own depth descending, kind ascending, id ascending. NaN depths —
    // unreachable in this game (depths are data constants) — compare as
    // `partial_cmp`+Equal did against everything, i.e. unordered; the
    // encoding puts them at a fixed end instead. No frame exists where a
    // depth is NaN, so the order is provably the same on every real frame.
    fn ord_bits(f: f64) -> u64 {
        let b = f.to_bits();
        if b >> 63 == 1 {
            !b
        } else {
            b | (1u64 << 63)
        }
    }
    ordered.sort_unstable_by_key(|a| {
        (
            std::cmp::Reverse(ord_bits(a.0)),
            a.1,
            std::cmp::Reverse(ord_bits(a.2)),
            a.3,
            a.4,
        )
    });
    // The op ranges of the HUD instances. Only the bottom strip of SCOREKEEP
    // and draw.bars is promoted above the menu/key layers; the rest of those
    // objects is ordinary screen-space content (the pet panel) or world-space
    // content (SCOREKEEP's overhead name).
    let mut hud_ranges = std::mem::take(&mut scratch.hud_ranges);
    hud_ranges.clear();
    // The bottom-right MENU button lives inside the status bar's screen area.
    // The bar is opaque and lifted above the menus, so the button has to come
    // after the lifted strip or it disappears under the bar (its click still
    // works, which is exactly the reported "menu button gone").
    let mut menu_ranges = std::mem::take(&mut scratch.menu_ranges);
    menu_ranges.clear();
    // The key configuration is a modal layer. Its ops are kept separately and
    // appended after the lifted status strip, so the strip cannot cut it.
    let mut key_ranges = std::mem::take(&mut scratch.key_ranges);
    key_ranges.clear();
    // The game's own cursor is a normal instance, but it must never disappear
    // under a window/status bar/menu. Keep its ops last, after every other
    // layer (including the modal key configuration).
    let mut cursor_ranges = std::mem::take(&mut scratch.cursor_ranges);
    cursor_ranges.clear();
    // Windows, menus, the shop, the cursor and HUD objects draw with
    // `view_xview`/`view_yview` already added. They form the overlay layer,
    // which is presented without the camera at all.
    let mut screen_ranges = std::mem::take(&mut scratch.screen_ranges);
    screen_ranges.clear();
    for item in &ordered {
        let start = world.draw.ops.len();
        match &item.5 {
            DrawItem::Tile(i) => {
                let (x, y, bg, sx, sy, w, h, _) = world.tiles[*i];
                world.draw.tile(x as f64, y as f64, bg, sx, sy, w, h);
            }
            DrawItem::Instance(id) => draw_instance(world, *id)?,
        }
        if let DrawItem::Instance(id) = item.5 {
            // One lookup for all five classifications. They all read the same
            // instance/object after its Draw event has run, which is why this
            // stays here rather than moving to the sort pass above.
            let info = world.get_ref(id).map(|i| {
                let name = world
                    .objects
                    .get(i.object)
                    .map(|o| o.name.as_str())
                    .unwrap_or("");
                (name, i.ui_group, i.depth)
            });
            if let Some((name, ui_group, depth)) = info {
                if matches!(name, "SCOREKEEP" | "draw.bars") {
                    hud_ranges.push((start, world.draw.ops.len()));
                }
                if matches!(name, "Keyconfiggg" | "Configobject" | "Closekeyconfig") {
                    key_ranges.push((start, world.draw.ops.len()));
                }
                if name == "Menubutton" {
                    menu_ranges.push((start, world.draw.ops.len()));
                }
                if name == "cursorobject" {
                    cursor_ranges.push((start, world.draw.ops.len()));
                }
                // SCOREKEEP draws both an overhead world name and the bottom
                // screen strip; its ops are split by `lifted` below, so the
                // whole instance is not an overlay. Every other window-band
                // or UI-depth instance is.
                let overlay = name != "SCOREKEEP"
                    && (ui_group != 0 || depth <= -16.0 || (-15.0..=-9.0).contains(&depth));
                if overlay {
                    screen_ranges.push((start, world.draw.ops.len()));
                }
            }
        }
    }
    scratch.ui_roots = ui_roots;
    scratch.ordered = ordered;
    let plan = DrawPlan {
        hud_ranges,
        key_ranges,
        menu_ranges,
        cursor_ranges,
        screen_ranges,
        draw_view,
    };
    world.draw_plan_scratch.replace(scratch);
    Ok(plan)
}

/// Follow the camera and present the recorded ops. Plan ranges index the
/// op list recorded by `dispatch_draw`; ops added later by collision or
/// Step End fall into the world layer.
pub(crate) fn present(
    world: &mut World,
    renderer: &mut dyn Renderer,
    room_size: (u32, u32),
    background: Option<&FrameBackground<'_>>,
    plan: DrawPlan,
) -> Result<(), Error> {
    let DrawPlan {
        hud_ranges,
        key_ranges,
        menu_ranges,
        cursor_ranges,
        screen_ranges,
        draw_view,
    } = plan;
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
    // Pass 23: `background_layers` (clear + behind paint) runs AFTER the op
    // classification below, not here. Classification is pure world work (it
    // only partitions `draw.ops`/`draw.overlay`); moving the paint after it
    // lets `present` hash the FINAL op lists (overlay already shifted into
    // screen space) and elide the whole raster — clear fill, behind layers
    // and both ops passes — when the signature matches the last rasterised
    // frame. The view handed to the paint is the same followed view computed
    // here, so pixels are unchanged.
    // The status bar is the bottom band of the view the Draw events read. This
    // is a classification, not a coordinate shift: the bar is drawn from the
    // overlay layer with no camera transform.
    let bottom = draw_view
        .map(|v| v.yview as f64 + v.hview as f64 - 60.0)
        .unwrap_or(room_size.1 as f64 - 60.0);
    // Range membership by advancing cursors instead of five `.any()` scans
    // per op. Each class's ranges are appended in draw order, so they are
    // sorted and disjoint; an op's index only grows, so one cursor per class
    // answers in O(1) amortised. The precedence (cursor > keyed > menu >
    // hud-lifted > screen) is unchanged, including ops that sit in several
    // classes at once.
    let mut hud_i = 0usize;
    let mut key_i = 0usize;
    let mut menu_i = 0usize;
    let mut cursor_i = 0usize;
    let mut screen_i = 0usize;
    let in_range = |ranges: &[(usize, usize)], i: &mut usize, index: usize| {
        while *i < ranges.len() && index >= ranges[*i].1 {
            *i += 1;
        }
        *i < ranges.len() && index >= ranges[*i].0 && index < ranges[*i].1
    };
    let lifted = |index: usize, op: &crate::draw::Op, hud_i: &mut usize| {
        // Always commit the probe: expired ranges stay expired for later ops,
        // and this closure is only consulted for ops no earlier class took.
        in_range(&hud_ranges, hud_i, index) && op.top() >= bottom
    };
    let cursor = |index: usize, cursor_i: &mut usize| in_range(&cursor_ranges, cursor_i, index);
    let keyed = |index: usize, key_i: &mut usize| in_range(&key_ranges, key_i, index);
    let menu = |index: usize, menu_i: &mut usize| in_range(&menu_ranges, menu_i, index);
    let screen = |index: usize, screen_i: &mut usize| in_range(&screen_ranges, screen_i, index);
    // Six buffers held on the world: clear, fill and reuse. Allocating them per
    // frame threw away their capacity on every present.
    let [world_ops, screen_ops, strip, menu_ops, keys, cursor_ops] = &mut world.draw_scratch;
    for layer in [
        &mut *world_ops,
        &mut *screen_ops,
        &mut *strip,
        &mut *menu_ops,
        &mut *keys,
        &mut *cursor_ops,
    ] {
        layer.clear();
    }
    // Ping-pong the world layer through the two buffers. Taking the ops `Vec`
    // moved its capacity into the iterator and dropped it at the end, while the
    // output buffer started empty and regrew every frame.
    std::mem::swap(&mut world.draw.ops, world_ops);
    for (index, op) in world_ops.drain(..).enumerate() {
        if cursor(index, &mut cursor_i) {
            cursor_ops.push(op);
        } else if keyed(index, &mut key_i) {
            keys.push(op);
        } else if menu(index, &mut menu_i) {
            menu_ops.push(op);
        } else if lifted(index, &op, &mut hud_i) {
            strip.push(op);
        } else if screen(index, &mut screen_i) {
            screen_ops.push(op);
        } else {
            // The world layer output goes into `draw.ops`, the other half of the
            // ping-pong pair; `world_ops` is being drained.
            world.draw.ops.push(op);
        }
    }
    // The overlay is a separate layer: screen windows/shop first, then the
    // opaque HUD strip, the menu, the modal key configuration and finally the
    // cursor. It is drawn after the world layer without a view, so no camera
    // delta can ever move it.
    // Same ping-pong for the overlay: `screen_ops` holds what this frame
    // classified, `draw.overlay` holds last frame's capacity.
    std::mem::swap(&mut world.draw.overlay, screen_ops);
    world.draw.overlay.append(strip);
    world.draw.overlay.append(menu_ops);
    world.draw.overlay.append(keys);
    world.last_cursor_op_count = cursor_ops.len();
    world.draw.overlay.append(cursor_ops);
    // The game draws overlays in room coordinates too: their Draw/Step code
    // adds `view_xview`/`view_yview` (or uses `mouse_x`, which is a room
    // coordinate). Convert that old-view space to physical screen space once;
    // this is what pins them while the camera follows. It is not the one-frame
    // `new - old` correction that used to be applied after presentation.
    if let Some(view) = draw_view {
        if view.xview != 0 || view.yview != 0 {
            for op in &mut world.draw.overlay {
                op.shift(-(view.xview as f64), -(view.yview as f64));
            }
        }
    }
    // ---- Pass 23 pre-raster skip: hash the final frame, then paint. ----
    // Armed only by the desktop shell (`world.skip_signature`, HUD off). The
    // signature folds: draw State, both final op lists (world + overlay,
    // overlay already shifted), the followed view, the background inputs,
    // and — via `signature_fold` — the renderer's texture/font/background
    // identities, canvas size and full origins map, plus background offsets
    // AFTER this frame's advance. When it matches the renderer's last
    // rasterised signature the canvas already holds this frame: offsets
    // still advance (parallax), the exact set_view/begin/ops/end sequence
    // still runs, and only the paint is elided (inside the renderer).
    world.frame_skipped = false;
    world.skip_pending_signature = None;
    if world.skip_signature {
        let mut h = crate::draw::SignatureHasher::default();
        crate::draw::hash_state(&mut h, &world.draw.state);
        h.word(world.draw.ops.len() as u64);
        for op in &world.draw.ops {
            op.hash_into(&mut h);
        }
        h.word(0x4f56_4552); // "OVER"
        h.word(world.draw.overlay.len() as u64);
        for op in &world.draw.overlay {
            op.hash_into(&mut h);
        }
        crate::draw::hash_view(&mut h, view);
        let empty_layers: &[gmdata::room::BackgroundLayer] = &[];
        let (bg_colour, bg_layers, bg_room) = match background.as_ref() {
            Some(b) => (b.colour, b.layers, b.room),
            None => (0, empty_layers, (0, 0)),
        };
        crate::draw::hash_backgrounds(&mut h, bg_colour, bg_layers, bg_room);
        h.u32(room_size.0);
        h.u32(room_size.1);
        if renderer.signature_fold(&mut h, bg_layers) {
            let sig = h.finish();
            world.skip_pending_signature = Some(sig);
            renderer.set_pending_signature(Some(sig));
        }
    }
    if let Some(sig) = world.skip_pending_signature {
        // A match elides the paint inside `background_layers`; a mismatch
        // paints normally and records `sig` as the last rasterised frame.
        // Offsets advance either way (inside the renderer on a match, in the
        // behind pass on a mismatch).
        let _ = sig;
        if let Some(background) = background.as_ref() {
            renderer.background_layers(view, background.colour, background.layers, background.room);
        }
    } else if let Some(background) = background.as_ref() {
        renderer.background_layers(view, background.colour, background.layers, background.room);
    }
    if renderer.frame_was_skipped() {
        world.frame_skipped = true;
    }
    renderer.set_view(view);
    renderer.begin(room_size.0, room_size.1);
    renderer.ops(&world.draw.ops);
    renderer.set_view(None);
    renderer.ops(&world.draw.overlay);
    // Foreground room layers are drawn by the caller after `frame`; restore
    // the camera so they still move with the world.
    renderer.set_view(view);
    renderer.end();
    if renderer.frame_was_skipped() {
        world.frame_skipped = true;
    }
    // Hand the range vectors back so the next frame reuses their capacity.
    {
        let mut scratch = world.draw_plan_scratch.borrow_mut();
        scratch.hud_ranges = hud_ranges;
        scratch.key_ranges = key_ranges;
        scratch.menu_ranges = menu_ranges;
        scratch.cursor_ranges = cursor_ranges;
        scratch.screen_ranges = screen_ranges;
    }

    Ok(())
}

/// Compose a frame without advancing the simulation: used to present a newly
/// entered room before its window is swapped in.
pub fn draw(
    world: &mut World,
    renderer: &mut dyn Renderer,
    room_size: (u32, u32),
    background: Option<&FrameBackground<'_>>,
) -> Result<(), Error> {
    let plan = dispatch_draw(world)?;
    present(world, renderer, room_size, background, plan)
}

/// Re-present the last frame's recorded `draw.ops` and `draw.overlay` excluding
/// the trailing `cursorobject` ops, without running `dispatch_draw` or
/// `update_views`. Used once on a deferred-dialog closed→open transition so the
/// web shell's frozen modal background has no baked engine cursor under the
/// live modal cursor. Native/headless present and parity paths never call it.
pub fn present_without_cursor(
    world: &World,
    renderer: &mut dyn Renderer,
    room_size: (u32, u32),
    background: Option<&FrameBackground<'_>>,
) {
    let view = world.views.draw_rect().map(|_| &world.views.list[0]);
    // Clear any pending pass-23 skip signature so background_layers/ops do
    // not elide this forced clean repaint; end() records the cleared state.
    renderer.set_pending_signature(None);
    if let Some(bg) = background {
        renderer.background_layers(view, bg.colour, bg.layers, bg.room);
    }
    renderer.set_view(view);
    renderer.begin(room_size.0, room_size.1);
    renderer.ops(&world.draw.ops);
    renderer.set_view(None);
    let overlay_len = world
        .draw
        .overlay
        .len()
        .saturating_sub(world.last_cursor_op_count);
    renderer.ops(&world.draw.overlay[..overlay_len]);
    renderer.set_view(view);
    renderer.end();
}

fn warped(world: &World) -> bool {
    world.room_change.is_some()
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
    // Views snapshot is rebuilt into the world's scratch below.
    let (rw, rh) = (world.room_width as f64, world.room_height as f64);
    // One buffer for the whole pass, cleared between tests. The old shape
    // allocated an id vector per view and per test, once per frame.
    let mut scratch = std::mem::take(&mut world.boundary_scratch);
    scratch.clear();
    scratch.extend(
        world
            .live()
            .filter(|i| i.x < 0.0 || i.x > rw || i.y < 0.0 || i.y > rh)
            .map(|i| i.id),
    );
    object_grouped(world, &mut scratch);
    for index in 0..scratch.len() {
        let id = scratch[index];
        if !world.get_ref(id).map(|i| i.alive).unwrap_or(false) {
            continue;
        }
        if let Err(e) = dispatch(world, id, 7, 0) {
            world.boundary_scratch = scratch;
            return Err(e);
        }
        if world.room_change.is_some() {
            world.boundary_scratch = std::mem::take(&mut scratch);
            return Ok(());
        }
    }
    if !world.views.enabled {
        world.boundary_scratch = scratch;
        return Ok(());
    }
    let mut views = std::mem::take(&mut world.boundary_views);
    views.clear();
    views.extend(
        world
            .views
            .list
            .iter()
            .enumerate()
            .filter(|(_, v)| v.visible)
            .map(|(i, v)| (i, v.xview, v.yview, v.wview, v.hview)),
    );
    for index in 0..views.len() {
        let (i, vx, vy, vw, vh) = views[index];
        let (x0, y0, x1, y1) = (vx as f64, vy as f64, (vx + vw) as f64, (vy + vh) as f64);
        scratch.clear();
        scratch.extend(
            world
                .live()
                .filter(|inst| inst.x < x0 || inst.x > x1 || inst.y < y0 || inst.y > y1)
                .map(|inst| inst.id),
        );
        object_grouped(world, &mut scratch);
        for index in 0..scratch.len() {
            let id = scratch[index];
            if !world.get_ref(id).map(|i| i.alive).unwrap_or(false) {
                continue;
            }
            if let Err(e) = dispatch(world, id, 7, 40 + i as u32) {
                world.boundary_scratch = scratch;
                world.boundary_views = views;
                return Err(e);
            }
            if world.room_change.is_some() {
                world.boundary_scratch = std::mem::take(&mut scratch);
                world.boundary_views = views;
                return Ok(());
            }
        }
        // Intersect Boundary View: the instance's bbox meets the view edge.
        scratch.clear();
        scratch.extend(
            world
                .live()
                .filter(|inst| match world.bbox_of(inst.id) {
                    Some(b) => {
                        b.left <= x1
                            && b.right >= x0
                            && b.top <= y1
                            && b.bottom >= y0
                            && (b.left <= x0 || b.right >= x1 || b.top <= y0 || b.bottom >= y1)
                    }
                    None => false,
                })
                .map(|inst| inst.id),
        );
        object_grouped(world, &mut scratch);
        for index in 0..scratch.len() {
            let id = scratch[index];
            if !world.get_ref(id).map(|i| i.alive).unwrap_or(false) {
                continue;
            }
            if let Err(e) = dispatch(world, id, 7, 50 + i as u32) {
                world.boundary_scratch = scratch;
                world.boundary_views = views;
                return Err(e);
            }
            if world.room_change.is_some() {
                world.boundary_scratch = std::mem::take(&mut scratch);
                world.boundary_views = views;
                return Ok(());
            }
        }
    }
    world.boundary_scratch = scratch;
    world.boundary_views = views;
    Ok(())
}

/// The runner dispatches each event object-grouped: FUN_00539974 builds, per
/// sub-event, an ascending object-id list, so every instance of the lowest
/// object id handles the event before any instance of the next object. Within
/// one object, instances run in creation (slot) order — a stable sort by
/// object id over the creation-ordered list preserves that.
fn object_grouped(world: &World, ids: &mut [i32]) {
    // Sort in place: the old version built a second `(object, slot, id)`
    // vector (a fourth allocation on top of the caller's `to_vec`) for an
    // ordering the id index already answers.
    ids.sort_unstable_by_key(|id| {
        world
            .object_and_slot(*id)
            .unwrap_or((usize::MAX, usize::MAX))
    });
}

/// Dispatch a family/sub-event pair to the given instances only.
fn step_family_to(world: &mut World, group: u32, kind: u32, ids: &[i32]) -> Result<(), Error> {
    let mut grouped = std::mem::take(&mut world.dispatch_ids_scratch);
    grouped.clear();
    grouped.extend_from_slice(ids);
    object_grouped(world, &mut grouped);
    let mut outcome = Ok(());
    for index in 0..grouped.len() {
        let id = grouped[index];
        if !world.get_ref(id).map(|i| i.alive).unwrap_or(false) {
            continue;
        }
        if let Err(e) = dispatch(world, id, group, kind) {
            outcome = Err(e);
            break;
        }
        if world.room_change.is_some() {
            break;
        }
    }
    world.dispatch_ids_scratch = grouped;
    outcome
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
    let outcome = Ok(());
    // One id buffer for every object in the phase; it used to be a fresh copy
    // per object, and the game has 957 of them.
    let mut ids = std::mem::take(&mut world.dispatch_ids_scratch);
    // Objects with no event for this phase (own or inherited) dispatch
    // nothing: `dispatch_inner` would resolve an empty action list per
    // instance. The memoised list is the same ascending walk without the
    // 957 hash probes a phase used to pay.
    let phase_objects = world.phase_objects(group, kind);
    for &object in phase_objects.iter() {
        if world.ids_of_object(object).is_empty() {
            continue;
        }
        // The count is read now, not before the phase. Instances of THIS object
        // created while it is being processed are past the count and wait for
        // the next frame, exactly as the runner's count-bounded inner loop does.
        ids.clear();
        ids.extend_from_slice(world.ids_of_object(object));
        for index in 0..ids.len() {
            let id = ids[index];
            if world.get_ref(id).map(|i| i.alive).unwrap_or(false) {
                if let Err(e) = dispatch(world, id, group, kind) {
                    world.dispatch_ids_scratch = ids;
                    return Err(e);
                }
                if world.room_change.is_some() {
                    world.dispatch_ids_scratch = ids;
                    return outcome;
                }
            }
        }
    }
    world.dispatch_ids_scratch = ids;
    outcome
}

/// Keep an animated actor's sprite on the side it is actually moving.
///
/// This is a deliberate deviation from the runner, which owns facing per
/// object. NUB's facing/movement code is Alarm 2, which nothing arms for a
/// normal enemy (Create does not set alarm[2]), and its collision handler
/// chooses sprite 16 or 19 from `hspeed = 0` rather than from the sign. A
/// bounce off the left wall therefore reverses hspeed to positive while the
/// handler still paints the left-facing sprite. The same happens to NPCs with
/// their own stems (`MoopL`/`MoopR`) and no per-frame code. The pairing table
/// is built from every L/R sprite name, so this is not an enemy list: any
/// object whose current sprite has a direction pair follows its horizontal
/// motion. The player is skipped because its attack/stand animations are
/// chosen by its state machine.
fn face_sprites(world: &mut World) {
    // Read in one immutable pass, write in one mutable pass. The old shape
    // searched the whole vector for each id, twice for every flip.
    let mut changes = std::mem::take(&mut world.face_scratch);
    changes.clear();
    for (slot, inst) in world.instances.iter().enumerate() {
        if !inst.alive || inst.object == 0 || inst.hspeed == 0.0 {
            continue;
        }
        let Some(&(left, right)) = world.facing_pairs.get(&inst.sprite_index) else {
            continue;
        };
        let wanted = if inst.hspeed < 0.0 { left } else { right };
        if wanted != inst.sprite_index {
            changes.push((slot, wanted));
        }
    }
    for (slot, wanted) in changes.drain(..) {
        if let Some(inst) = world.instances.get_mut(slot) {
            if inst.alive {
                inst.sprite_index = wanted;
            }
        }
    }
    world.face_scratch = changes;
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
