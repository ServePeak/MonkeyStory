//! In-game Settings panel (0.3.1): save controls + presentation
//! resolution, hosted by the shell and painted after the sim frame
//! exactly like the message boxes (`MessageHost::overlay`).
//!
//! Placement (user-directed 2026-12-15): a Settings affordance on the
//! title screen and in the in-game menu, drawn *inside* the canvas.
//! Parity: the panel and its button are host paint applied after
//! `gmrt::frame` produced the frame, never instance ops — with the
//! panel closed and its button suppressed (headless/parity runs via
//! `Settings::enabled`), the presented pixels are byte-identical to
//! the runner's. The button label paints only when the shell opts in.
//!
//! Shells own the actions (save export/import/cloud, resolution
//! cycling) — this module owns only geometry, hit-testing and paint,
//! so web/native/mobile cannot drift apart. A click returns a
//! [`SettingsAction`]; the shell executes it and (for resolution)
//! re-renders with the new label.

/// What a Settings-panel click asks the shell to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    /// Cycle presentation resolution 1x -> 2x -> Dynamic.
    CycleResolution,
    /// Download/copy the current save slot file.
    ExportSave,
    /// Import a save file (file picker / shell dialog).
    ImportSave,
    /// Copy a transfer code for the current slot.
    ExportCode,
    /// Import a pasted transfer code.
    ImportCode,
    /// Upload the current slot to the cloud app folder.
    CloudUpload,
    /// Download the cloud save into the current slot.
    CloudDownload,
    /// Close the panel (also Esc / click outside).
    Close,
}

/// Axis-aligned rectangle in surface pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub fn contains(&self, px: f64, py: f64) -> bool {
        px >= self.x && px < self.x + self.w && py >= self.y && py < self.y + self.h
    }
}

/// Panel row: label + the action its button fires.
#[derive(Debug, Clone, Copy)]
pub struct Row {
    pub label: &'static str,
    pub action: SettingsAction,
}

/// Panel state owned by the shell (one per shell App).
#[derive(Debug, Default)]
pub struct Settings {
    /// Master opt-in: shells enable on interactive runs; headless and
    /// parity harnesses leave it off so frames stay byte-identical.
    pub enabled: bool,
    /// Panel currently open (sim suspended by the shell, like a message).
    pub open: bool,
    /// Current presentation-resolution label ("1x"/"2x"/"Dynamic"),
    /// supplied by the shell from `gmrt::resolution`.
    pub res_label: String,
}

pub const PANEL_W: f64 = 220.0;
pub const PANEL_H: f64 = 316.0;
pub const ROW_H: f64 = 36.0;
/// The title screen's own button size: Play/Load sprite 27/67 are
/// 96x64 (hover shrinks the box to the blue-bordered art, ~88x56;
/// the full sprite footprint is the placement unit). Settings uses
/// the same sprite (see `gmgfx::settings_paint::TITLE_BUTTON_SPRITE`),
/// so the affordance and every panel button are exactly 96x64.
pub const BUTTON_W: f64 = 96.0;
pub const BUTTON_H: f64 = 64.0;

/// The rows shown in the panel, in order. Cloud rows are included
/// always; shells disable/no-op them when unconfigured (web without
/// a client id, native offline) exactly as their toolbar buttons do.
///
/// Labels are the short forms that fit a title-pattern button
/// (96x64, the game's font at its native size): the full action
/// names live in the web toolbar tonight; the panel's buttons
/// carry the same short words the title screen's do ("Play",
/// "Load", "Credits" sized). Resolution keeps its value on the
/// button because cycling is invisible otherwise.
pub fn rows(res_label: &str) -> Vec<(String, SettingsAction)> {
    vec![
        (
            // Short value only: "Resolution: Dynamic" is 142px in the
            // game font and cannot fit a 96px title button; the panel
            // title carries the full "Resolution: <value>" line.
            res_label.to_string(),
            SettingsAction::CycleResolution,
        ),
        ("Export save".into(), SettingsAction::ExportSave),
        ("Import save".into(), SettingsAction::ImportSave),
        ("Copy code".into(), SettingsAction::ExportCode),
        ("Paste code".into(), SettingsAction::ImportCode),
        ("Cloud up".into(), SettingsAction::CloudUpload),
        ("Cloud down".into(), SettingsAction::CloudDownload),
        ("Close".into(), SettingsAction::Close),
    ]
}

/// Panel rect centred on a `(w, h)` surface.
pub fn panel_rect(w: f64, h: f64) -> Rect {
    let pw = PANEL_W.min((w - 16.0).max(1.0));
    let ph = PANEL_H.min((h - 16.0).max(1.0));
    Rect {
        x: (w - pw) / 2.0,
        y: (h - ph) / 2.0,
        w: pw,
        h: ph,
    }
}

/// Hit rect of panel row `i`: a full title-pattern button (96x64) in a
/// two-column grid (rows 0-3 left, 4-7 right), like Play beside Load.
pub fn row_rect(panel: Rect, i: usize) -> Rect {
    let col = (i % 2) as f64;
    let row = (i / 2) as f64;
    Rect {
        x: panel.x + 10.0 + col * (BUTTON_W + 8.0),
        y: panel.y + 36.0 + row * (BUTTON_H + 6.0),
        w: BUTTON_W,
        h: BUTTON_H,
    }
}

/// The small Settings button on the title screen / menu area.
/// Placed top-right, clear of both the title art (centred book) and
/// the web toolbar zone in canvas coordinates is the shell's concern;
/// in surface coords top-right is free on the title (640x480) and in
/// the cage (640x550, HUD bottom).
pub fn button_rect(w: f64, h: f64) -> Rect {
    let _ = h;
    Rect {
        x: (w - BUTTON_W - 8.0).max(0.0),
        y: 8.0,
        w: BUTTON_W,
        h: BUTTON_H,
    }
}

impl Settings {
    pub fn new(enabled: bool, res_label: impl Into<String>) -> Self {
        Settings {
            enabled,
            open: false,
            res_label: res_label.into(),
        }
    }

    /// Whether the shell should paint the panel (and suspend the sim).
    pub fn is_open(&self) -> bool {
        self.enabled && self.open
    }

    /// Whether the shell should paint the affordance button.
    pub fn button_visible(&self) -> bool {
        self.enabled && !self.open
    }

    pub fn open(&mut self) {
        if self.enabled {
            self.open = true;
        }
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    /// Click at surface coords → action to execute, if any. Clicking
    /// a row runs its action (and closes, except resolution which
    /// stays open so the new label is visible); clicking outside the
    /// panel closes. Only meaningful while open.
    pub fn click(&mut self, px: f64, py: f64, w: f64, h: f64) -> Option<SettingsAction> {
        if !self.is_open() {
            return None;
        }
        let panel = panel_rect(w, h);
        for (i, (_, action)) in rows(&self.res_label).iter().enumerate() {
            if row_rect(panel, i).contains(px, py) {
                if *action != SettingsAction::CycleResolution {
                    self.close();
                }
                return Some(*action);
            }
        }
        if !panel.contains(px, py) {
            self.close();
            return Some(SettingsAction::Close);
        }
        None
    }

    // Paint is `gmgfx::settings_paint::paint_settings` (gmrt cannot
    // depend on gmgfx; the shells own pixels, this module owns state).
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disabled_means_invisible_and_unopenable() {
        let mut s = Settings::new(false, "Dynamic");
        s.open();
        assert!(!s.is_open());
        assert!(!s.button_visible());
        assert_eq!(s.click(10.0, 10.0, 640.0, 480.0), None);
    }

    #[test]
    fn button_and_panel_geometry() {
        let s = Settings::new(true, "1x");
        assert!(s.button_visible());
        let b = button_rect(640.0, 480.0);
        assert!(b.contains(b.x + 1.0, b.y + 1.0));
        assert!(!b.contains(10.0, 10.0));
        let p = panel_rect(640.0, 480.0);
        assert!((p.x - (640.0 - p.w) / 2.0).abs() < 0.01);
        assert!((p.y - (480.0 - p.h) / 2.0).abs() < 0.01);
        for i in 0..rows("1x").len() {
            let r = row_rect(p, i);
            assert!(r.contains(r.x + r.w / 2.0, r.y + r.h / 2.0), "row {i}");
        }
    }

    #[test]
    fn clicks_map_to_actions() {
        let mut s = Settings::new(true, "Dynamic");
        s.open();
        let p = panel_rect(640.0, 480.0);
        let res = row_rect(p, 0);
        assert_eq!(
            s.click(res.x + 1.0, res.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::CycleResolution)
        );
        assert!(s.is_open(), "resolution stays open to show the new label");
        let close_row = row_rect(p, 7);
        assert_eq!(
            s.click(close_row.x + 1.0, close_row.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::Close)
        );
        assert!(!s.is_open());
        s.open();
        assert_eq!(s.click(2.0, 2.0, 640.0, 480.0), Some(SettingsAction::Close));
        assert!(!s.is_open());
    }
}
