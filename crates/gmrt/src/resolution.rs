//! Shell presentation-resolution modes: 1x, 2x, Dynamic.
//!
//! Adapted from HunterStory's `hs-core` save fields (`RES_1X`/`RES_2X`/
//! `RES_DYNAMIC`, `res_scale_factor`, `normalise_res_scale`), with its
//! mistakes corrected:
//!
//! * HunterStory stored the mode in the *game save*, so a shell
//!   preference polluted (and was sniffed by) game-save parsers. Here
//!   the mode is shell state only: a plain-text sidecar in the
//!   persistent data dir on native, `localStorage` on web. It can
//!   never enter an MSAV/transfer/cloud payload.
//! * HunterStory's 4x mode was removed mid-flight and legacy ids had
//!   to be normalised (old 2=4x, 3=Dynamic). This ships only 1x/2x/
//!   Dynamic from the start, so no legacy ids exist; unknown values
//!   still normalise to Dynamic rather than failing.
//! * HunterStory restored the mode only on the desktop/web paths it
//!   remembered (mobile always fitted the screen). Here every shell
//!   reads the same mode file/key: desktop and web apply it, mobile
//!   keeps its always-fit behaviour but still parses the same file so
//!   a shared data dir cannot desync.
//! * HunterStory conflated logical and physical pixels on Retina
//!   (its `mode_window_size` multiplied logical points by the factor
//!   and fed them to both `request_inner_size` and the surface-fit
//!   math; the comment in `set_win_size` documents the resulting
//!   confusion). MonkeyStory already proved the correct split: the
//!   sim surface is always the view port (the game is drawn at
//!   1x into `Canvas`), and only the *presentation* rectangle
//!   changes. Presentation is computed per shell from live platform
//!   metrics (web: physical target per mode — fixed multiples of the
//!   backing store, Dynamic the largest window fit — converted to
//!   CSS through the live `DPR x visualViewport.scale` divisor;
//!   native minifb: `Scale::X1/X2` window + scaled mouse) — no cached
//!   scale factor is ever reused across a zoom/DPI change.
//!
//! The surface and the game's own coordinates never change with the
//! mode (strict 30 Hz / byte-identical drawing parity): only how
//! large the finished frame is painted on screen.

use std::path::Path;

/// Presentation mode ids. Values are persisted verbatim (sidecar file /
/// localStorage), so they must stay stable.
pub const RES_1X: u8 = 0;
pub const RES_2X: u8 = 1;
pub const RES_DYNAMIC: u8 = 2;

/// Default mode on a fresh install (Dynamic: fit the window — web
/// letterbox-fits the browser window; native window at the surface
/// size, OS/WM resize owned by the user).
pub const RES_DEFAULT: u8 = RES_DYNAMIC;

/// Normalise any persisted id: valid `0..=2` pass through; anything
/// else (future ids, corruption) becomes Dynamic.
pub fn normalise_res_scale(id: u8) -> u8 {
    if id <= RES_DYNAMIC {
        id
    } else {
        RES_DYNAMIC
    }
}

/// Display label for a resolution mode id.
pub fn res_scale_name(id: u8) -> &'static str {
    match normalise_res_scale(id) {
        RES_1X => "1x",
        RES_2X => "2x",
        _ => "Dynamic",
    }
}

/// Exact integer multiplier for the fixed modes; Dynamic has none
/// (returns 0 — shells fit the available box / device pixels instead).
pub fn res_scale_factor(id: u8) -> u32 {
    match normalise_res_scale(id) {
        RES_1X => 1,
        RES_2X => 2,
        _ => 0,
    }
}

/// Cycle 1x -> 2x -> Dynamic -> 1x (the F8 / toolbar-button action).
pub fn res_cycle(id: u8) -> u8 {
    (normalise_res_scale(id) + 1) % (RES_DYNAMIC + 1)
}

/// Parse a persisted mode: the sidecar file / localStorage value is the
/// decimal id, optionally surrounded by whitespace. Anything
/// unparsable is Dynamic (never an error — a corrupt preference must
/// not stop the game booting).
pub fn parse_res_scale(text: &str) -> u8 {
    text.trim()
        .parse::<u8>()
        .map(normalise_res_scale)
        .unwrap_or(RES_DYNAMIC)
}

/// Format a mode for persistence (plain decimal id + newline for the
/// file; the web shell stores the same digits).
pub fn format_res_scale(id: u8) -> String {
    format!("{}\n", normalise_res_scale(id))
}

/// The sidecar file name inside the persistent data dir. Shell state
/// only — deliberately NOT an MSAV slot name, so save-slot scans,
/// transfer-code export and cloud upload can never pick it up.
pub const RES_FILE_NAME: &str = "monkeystory-resolution.txt";

/// Read the persisted mode from `dir` ([`crate::world::persistent_data_dir`]
/// in the shells). Missing or unreadable file -> [`RES_DEFAULT`].
pub fn load_res_scale_at(dir: &Path) -> u8 {
    match std::fs::read_to_string(dir.join(RES_FILE_NAME)) {
        Ok(text) => parse_res_scale(&text),
        Err(_) => RES_DEFAULT,
    }
}

/// Persist the mode into `dir`, best-effort: a read-only data dir keeps
/// the in-memory mode for the session rather than failing the cycle.
pub fn store_res_scale_at(dir: &Path, id: u8) {
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(dir.join(RES_FILE_NAME), format_res_scale(id));
}

/// Letterbox fit of a `(sw, sh)` stage into a `(cw, ch)` box: returns
/// `(scale, offset_x, offset_y)` centring the stage. Shared geometry
/// for every shell that letterboxes (mobile always; web Dynamic —
/// its largest window fit, see `web/index.html` `fitCanvas`). One
/// implementation so display and input mapping cannot drift apart —
/// the failure that broke HunterStory's first blit (stretch shader
/// vs letterbox input math).
pub fn letterbox_fit(sw: f64, sh: f64, cw: f64, ch: f64) -> (f64, f64, f64) {
    let scale = (cw / sw).min(ch / sh);
    let scale = if scale > 0.0 { scale } else { 1.0 };
    (scale, (cw - sw * scale) / 2.0, (ch - sh * scale) / 2.0)
}

/// Map a point in the `(cw, ch)` box to stage coordinates given a
/// letterbox fit. Inverse of [`letterbox_fit`]'s placement.
pub fn letterbox_to_stage(px: f64, py: f64, scale: f64, ox: f64, oy: f64) -> (f64, f64) {
    let scale = if scale > 0.0 { scale } else { 1.0 };
    ((px - ox) / scale, (py - oy) / scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_factors() {
        assert_eq!(RES_DEFAULT, RES_DYNAMIC);
        assert_eq!(res_scale_factor(RES_1X), 1);
        assert_eq!(res_scale_factor(RES_2X), 2);
        assert_eq!(res_scale_factor(RES_DYNAMIC), 0);
        assert_eq!(res_scale_name(RES_1X), "1x");
        assert_eq!(res_scale_name(RES_2X), "2x");
        assert_eq!(res_scale_name(RES_DYNAMIC), "Dynamic");
    }

    #[test]
    fn normalise_and_cycle() {
        assert_eq!(normalise_res_scale(0), RES_1X);
        assert_eq!(normalise_res_scale(2), RES_DYNAMIC);
        assert_eq!(normalise_res_scale(3), RES_DYNAMIC);
        assert_eq!(normalise_res_scale(255), RES_DYNAMIC);
        assert_eq!(res_cycle(RES_1X), RES_2X);
        assert_eq!(res_cycle(RES_2X), RES_DYNAMIC);
        assert_eq!(res_cycle(RES_DYNAMIC), RES_1X);
        // A corrupt id cycles from Dynamic, never panics.
        assert_eq!(res_cycle(99), RES_1X);
    }

    #[test]
    fn parse_is_lenient() {
        assert_eq!(parse_res_scale("0\n"), RES_1X);
        assert_eq!(parse_res_scale(" 1 "), RES_2X);
        assert_eq!(parse_res_scale("2"), RES_DYNAMIC);
        assert_eq!(parse_res_scale(""), RES_DYNAMIC);
        assert_eq!(parse_res_scale("banana"), RES_DYNAMIC);
        assert_eq!(parse_res_scale("7"), RES_DYNAMIC);
        assert_eq!(format_res_scale(RES_2X), "1\n");
    }

    #[test]
    fn sidecar_round_trip_and_missing_is_default() {
        let dir = std::env::temp_dir().join(format!("monkeystory-res-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(load_res_scale_at(&dir), RES_DEFAULT);
        store_res_scale_at(&dir, RES_2X);
        assert_eq!(load_res_scale_at(&dir), RES_2X);
        store_res_scale_at(&dir, RES_1X);
        assert_eq!(load_res_scale_at(&dir), RES_1X);
        // The sidecar is shell state, never a save slot name.
        assert!(!RES_FILE_NAME.ends_with(".msav"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn letterbox_centres_and_inverts() {
        // 640x480 stage in a square box: height-limited, centred x.
        let (s, ox, oy) = letterbox_fit(640.0, 480.0, 1000.0, 1000.0);
        assert!((s - 1000.0 / 640.0).abs() < 1e-9);
        assert!(ox.abs() < 1e-9);
        assert!((oy - (1000.0 - 480.0 * s) / 2.0).abs() < 1e-9);
        // Stage centre maps to box centre.
        let (gx, gy) = letterbox_to_stage(500.0, 500.0, s, ox, oy);
        assert!((gx - 320.0).abs() < 1e-9);
        assert!((gy - 240.0).abs() < 1e-9);
        // Exact fit is the identity scale.
        let (s, ox, oy) = letterbox_fit(640.0, 480.0, 640.0, 480.0);
        assert_eq!((s, ox, oy), (1.0, 0.0, 0.0));
        // Degenerate boxes never yield a zero/negative scale.
        let (s, _, _) = letterbox_fit(640.0, 480.0, 0.0, 0.0);
        assert!(s > 0.0);
    }
}
