//! Sweep every room for N frames and report what failed.
//!
//! This is the parity instrument for the room/object layer: the port's own
//! `tools/check_rooms.sh` in shell form. A room that raises a GML error is
//! reported with the message, not swallowed, so a regression in the interpreter
//! or a missing builtin shows up as a failing room instead of a quiet frame.

use gmrt::frame::{frame, Input};
use gmrt::render::Recording;
use gmrt::world::World;
use mkboot::Game;

/// What one room did during the sweep.
pub struct RoomRun {
    pub name: String,
    pub frames: u32,
    pub instances: usize,
    pub error: Option<String>,
}

/// Run every room in `game` for `frames` frames.
pub fn sweep(game: &Game, frames: u32) -> Vec<RoomRun> {
    let mut out = Vec::with_capacity(game.rooms.len());
    // The head room's Game Start writes the game-wide globals; every room used
    // to re-run it (78 times per sweep). Run it once and reuse the state (E5).
    let boot = match mkboot::boot_once(game) {
        Ok(boot) => boot,
        Err(e) => {
            for room in game.rooms.iter().flatten() {
                out.push(RoomRun {
                    name: room.name.clone(),
                    frames: 0,
                    instances: 0,
                    error: Some(format!("boot: {e}")),
                });
            }
            return out;
        }
    };
    for room in game.rooms.iter().flatten() {
        let (w, h) = (room.width, room.height);
        let mut world: World = match mkboot::booted_world_with(game, room, &boot) {
            Ok(w) => w,
            Err(e) => {
                out.push(RoomRun {
                    name: room.name.clone(),
                    frames: 0,
                    instances: 0,
                    error: Some(format!("world: {e}")),
                });
                continue;
            }
        };
        // The loader's order: Create events, room creation code, Game Start.
        if let Err(e) = mkboot::start(&mut world, room) {
            out.push(RoomRun {
                name: room.name.clone(),
                frames: 0,
                instances: world.count(),
                error: Some(format!("room start: {e}")),
            });
            continue;
        }
        // The sweep is about the GML and the runtime, not the rasterizer, so the
        // drawing goes to a recorder: no textures are built and no pixels move.
        let mut renderer = Recording::default();
        let input = Input::empty();
        let mut error = None;
        let mut ran = 0;
        for _ in 0..frames {
            if let Err(e) = frame(&mut world, &mut renderer, &input, (w, h)) {
                error = Some(e.to_string());
                break;
            }
            ran += 1;
        }
        out.push(RoomRun {
            name: room.name.clone(),
            frames: ran,
            instances: world.count(),
            error,
        });
    }
    out
}

/// Print a sweep as the summary line plus one line per room that failed.
pub fn report(runs: &[RoomRun], frames: u32) {
    let failed: Vec<&RoomRun> = runs.iter().filter(|r| r.error.is_some()).collect();
    let total: usize = runs.iter().map(|r| r.instances).sum();
    println!(
        "{} rooms, {} frames each: {} clean, {} failed, {} instances live in total",
        runs.len(),
        frames,
        runs.len() - failed.len(),
        failed.len(),
        total
    );
    for r in failed {
        println!(
            "  FAILED {:35} after {} frames: {}",
            r.name,
            r.frames,
            r.error.as_deref().unwrap_or("")
        );
    }
}
