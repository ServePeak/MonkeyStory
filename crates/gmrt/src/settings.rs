//! In-game Settings (0.3.1), living **inside the game's own UI**
//! (user-directed 2026-12-15):
//!
//! - Entry is a third entry in the in-game menu, next to `quit` and
//!   `Keyconfiggg` — *not* a floating button. The menu is game
//!   instances (`Menubutton` spawns `Menuchoices` + `quit` +
//!   `Keyconfiggg`); [`inject_menu_entry`] adds a `settingsgg`
//!   sibling cloned from `Keyconfiggg`'s events (same Step pin, same
//!   state/hover machine, same alarm), differing only in sprite,
//!   Y offset, and an alarm body that asks the shell to open the
//!   panel (`world.settings_requested`).
//! - The panel is an **in-game message-style window**: the same generic
//!   parchment scroll the in-game Load-save / NPC chat box uses
//!   (`message_background(Dialoger)`, background slot 86), stretched to
//!   the panel's taller eight-row box — the same stretch the message
//!   host applies to whatever box size the game names — with text at
//!   the form's 24/16 inset in the Arial-10 font and prompt-style
//!   buttons (`draw_box`'s look) carrying the actions.
//!   Painted by `gmgfx::settings_paint` after the frame, like the
//!   message boxes.
//! - The sim is **not suspended** while the panel is open: the game
//!   keeps running behind it (the cursor keeps following the mouse,
//!   #3), and the panel is painted *under* the cursor — shells
//!   re-blit the cursor sprite last (#6). Clicks on the panel are
//!   consumed by the shells; clicks elsewhere fall through to the
//!   game, and Esc closes (through the same edge the shells already
//!   strip for messages).
//! - Title screen: there is no menu there, so the entry is the
//!   web toolbar / desktop key path only (unchanged); no floating
//!   button is painted anywhere.
//!
//! Parity: with the panel closed nothing is painted and no instance
//! is added when `Settings::enabled` is false (headless/parity), so
//! presented pixels stay byte-identical. When enabled, the only
//! instance added is the menu sibling while the menu is open.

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

/// Panel state owned by the shell (one per shell App).
#[derive(Debug, Default)]
pub struct Settings {
    /// Master opt-in: shells enable on interactive runs; headless and
    /// parity harnesses leave it off so frames stay byte-identical
    /// and no menu entry is injected.
    pub enabled: bool,
    /// Panel currently open. The sim keeps running behind it.
    pub open: bool,
    /// Current presentation-resolution label ("1x"/"2x"/"Dynamic"),
    /// supplied by the shell from `gmrt::resolution`.
    pub res_label: String,
}

/// Panel width mirrors the message box (`message_size` width, 356);
/// the height is grown from the one-line prompt to fit the eight
/// action rows. The message host stretches the dialog background to
/// whatever box the game names, so a taller settings box is the same
/// scroll, taller.
pub const PANEL_W: f64 = 356.0;
pub const PANEL_H: f64 = 300.0;
/// Generic in-game message / Load-save / NPC-chat scroll the panel
/// paints: `Dialoger` (resource id 86; NPC dialogue resolves the name
/// through `message_background`). NOT 87 — that is the login
/// "unregistered ID" error popup the decompiled login `Load` object
/// also uses; the in-game Load-save prompt and NPC chat use the
/// generic message scroll.
pub const PANEL_BACKGROUND: u32 = 86;
/// The form's own text inset (`FUN_004e2d60` label at (24,16)) —
/// the same constants the message host draws with.
pub const TEXT_PAD_X: f64 = 24.0;
pub const TEXT_PAD_Y: f64 = 16.0;
/// Height reserved at the panel bottom for the button strip.
pub const BUTTON_STRIP_H: f64 = 44.0;
/// One prompt-style button's height (`draw_box` strip buttons).
pub const BUTTON_H: f64 = 22.0;

/// The injected menu entry's object name.
pub const MENU_ENTRY_NAME: &str = "settingsgg";
/// Object slot the entry clones its events from (`Keyconfiggg`).
pub const MENU_ENTRY_TEMPLATE: usize = 787;
/// Menu panel object (`Menuchoices`): destroyed when an entry fires.
pub const MENU_PANEL_OBJECT: usize = 639;
/// Sprite the entry draws with: `Keyconfiggg`'s sprite (743) is its
/// normal frame; the injected Def carries the three state frames
/// (743/745/744) by name-swap at injection time (see `mkboot`).
pub const MENU_ENTRY_SPRITE_NORMAL: i32 = 743;
pub const MENU_ENTRY_SPRITE_HOVER: i32 = 745;
pub const MENU_ENTRY_SPRITE_PRESSED: i32 = 744;
/// `Keyconfiggg`'s Step/Draw Y (`view_yview[0]+457`); the Settings
/// entry sits one entry-slot above it (457-26=431: entries stack at
/// 26px pitch — quit 483, keyconfig 457).
pub const MENU_ENTRY_Y: f64 = 431.0;
pub const MENU_ENTRY_TEMPLATE_Y: f64 = 457.0;
/// The GML the entry's alarm runs: the shell-visible request the
/// `quit` entry reaches through `game_end`, written as plain GML so
/// the entry stays a normal game instance (see `world.settings_requested`).
pub const MENU_ENTRY_CODE: &str = "global.ms_settings_open = 1;";
/// Runtime sprite ids for the injected entry's OWN relabeled button art.
/// The cloned `Keyconfiggg` Draw event draws the native frames 743/745/744;
/// `enable_settings_menu` rewrites those to these high slots and clones the
/// matching `SpriteInfo`, while each interactive shell installs relabeled
/// textures (`gmgfx::settings_paint::install_menu_entry_art`). High past the
/// v400 sprite table (fewer than 1000 slots) so they never collide with a
/// real id; the real Key Config button keeps 743/744/745 untouched.
pub const MENU_ENTRY_ART_NORMAL: i32 = 9001;
pub const MENU_ENTRY_ART_HOVER: i32 = 9002;
pub const MENU_ENTRY_ART_PRESSED: i32 = 9003;
/// `(native Keyconfiggg frame id, injected art id)` for the Draw-event
/// sprite rewrite, the `SpriteInfo` clones, and texture generation.
pub const MENU_ENTRY_ART_MAP: &[(i32, i32)] = &[
    (MENU_ENTRY_SPRITE_NORMAL, MENU_ENTRY_ART_NORMAL),
    (MENU_ENTRY_SPRITE_HOVER, MENU_ENTRY_ART_HOVER),
    (MENU_ENTRY_SPRITE_PRESSED, MENU_ENTRY_ART_PRESSED),
];

/// The actions shown as the panel's prompt buttons, in order. The
/// resolution button's caption carries its live value; the rest are
/// the same short words the web toolbar uses (they fit the game's
/// Arial-10 record at prompt-button width).
pub fn rows(res_label: &str) -> Vec<(String, SettingsAction)> {
    vec![
        (
            format!("Resolution: {res_label}"),
            SettingsAction::CycleResolution,
        ),
        ("Export save".into(), SettingsAction::ExportSave),
        ("Import save".into(), SettingsAction::ImportSave),
        ("Copy code".into(), SettingsAction::ExportCode),
        ("Paste code".into(), SettingsAction::ImportCode),
        ("Upload cloud".into(), SettingsAction::CloudUpload),
        ("Download cloud".into(), SettingsAction::CloudDownload),
        ("Close".into(), SettingsAction::Close),
    ]
}

/// Panel rect centred on a `(w, h)` surface, clamped like the
/// message boxes (`message_bounds`: at least 40px, at most the
/// surface minus a 16px margin).
pub fn panel_rect(w: f64, h: f64) -> Rect {
    let pw = PANEL_W.min((w - 16.0).max(40.0).min(w.max(1.0)));
    let ph = PANEL_H.min((h - 16.0).max(40.0).min(h.max(1.0)));
    Rect {
        x: (w - pw) / 2.0,
        y: (h - ph) / 2.0,
        w: pw,
        h: ph,
    }
}

/// One prompt button's rect: a full-width row (panel width minus
/// the form insets), stacked from the bottom strip upward — the
/// Load prompt's single OK button is centred in this strip; eight
/// actions stack eight rows, each caption centred and fully
/// inside (the longest caption measures 142px in Arial 10).
pub fn button_rect(panel: Rect, i: usize, count: usize) -> Rect {
    let w = (panel.w - 2.0 * TEXT_PAD_X).max(24.0);
    let rows_n = count.max(1) as f64;
    let total_h = rows_n * BUTTON_H + (rows_n - 1.0) * 6.0;
    let top = panel.y + panel.h - 12.0 - total_h;
    Rect {
        x: panel.x + TEXT_PAD_X,
        y: top + i as f64 * (BUTTON_H + 6.0),
        w,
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

    /// Whether theshell should paint the panel. The sim is *not*
    /// suspended while open (see module doc).
    pub fn is_open(&self) -> bool {
        self.enabled && self.open
    }

    /// Kept for the web ABI/tests: there is no floating affordance
    /// any more, so this is always false on the new design.
    pub fn button_visible(&self) -> bool {
        false
    }

    pub fn open(&mut self) {
        if self.enabled {
            self.open = true;
        }
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    /// Click at surface coords → action to execute, if any. A click on
    /// a button runs its action; only the Close button dismisses the
    /// panel. Resolution and the save/code/cloud data actions keep it
    /// open: resolution so its new label shows; the others so file
    /// pickers, the code/cloud dialogs, cancel, failure and status leave
    /// the player in the panel; a successful in-game import leaves for
    /// the title via the shell's own reload. A click elsewhere on the
    /// panel is swallowed; a click outside closes. Only meaningful
    /// while open.
    pub fn click(&mut self, px: f64, py: f64, w: f64, h: f64) -> Option<SettingsAction> {
        if !self.is_open() {
            return None;
        }
        let panel = panel_rect(w, h);
        let all = rows(&self.res_label);
        for (i, (_, action)) in all.iter().enumerate() {
            if button_rect(panel, i, all.len()).contains(px, py) {
                if *action == SettingsAction::Close {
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
    fn disabled_means_unopenable() {
        let mut s = Settings::new(false, "Dynamic");
        s.open();
        assert!(!s.is_open());
        assert!(!s.button_visible());
        assert_eq!(s.click(10.0, 10.0, 640.0, 480.0), None);
    }

    #[test]
    fn panel_is_the_load_box_width() {
        let p = panel_rect(640.0, 480.0);
        assert_eq!((p.w, p.h), (356.0, 300.0));
        assert!((p.x - (640.0 - p.w) / 2.0).abs() < 0.01);
        assert!((p.y - (480.0 - p.h) / 2.0).abs() < 0.01);
    }

    #[test]
    fn buttons_fit_inside_panel_and_hit_all_actions() {
        let mut s = Settings::new(true, "Dynamic");
        s.open();
        let p = panel_rect(640.0, 480.0);
        let all = rows("Dynamic");
        assert_eq!(all.len(), 8);
        for (i, (label, _)) in all.iter().enumerate() {
            let r = button_rect(p, i, all.len());
            assert!(
                r.x >= p.x && r.y >= p.y && r.x + r.w <= p.x + p.w && r.y + r.h <= p.y + p.h,
                "button {i} ({label}) escapes the panel: {r:?} in {p:?}"
            );
        }
        // Resolution stays open; Close closes; outside click closes.
        let res = button_rect(p, 0, all.len());
        assert_eq!(
            s.click(res.x + 1.0, res.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::CycleResolution)
        );
        assert!(s.is_open());
        let close = button_rect(p, 7, all.len());
        assert_eq!(
            s.click(close.x + 1.0, close.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::Close)
        );
        assert!(!s.is_open());
        s.open();
        assert_eq!(s.click(2.0, 2.0, 640.0, 480.0), Some(SettingsAction::Close));
        assert!(!s.is_open());
    }

    #[test]
    fn save_and_data_actions_keep_the_panel_open() {
        let mut s = Settings::new(true, "Dynamic");
        s.open();
        let p = panel_rect(640.0, 480.0);
        let all = rows("Dynamic");
        // Rows 1..=6 are the save/code/cloud data actions (0 resolution,
        // 7 Close). Resolution already stays open; Close is the only
        // button that dismisses.
        let data_rows = [
            (1, SettingsAction::ExportSave),
            (2, SettingsAction::ImportSave),
            (3, SettingsAction::ExportCode),
            (4, SettingsAction::ImportCode),
            (5, SettingsAction::CloudUpload),
            (6, SettingsAction::CloudDownload),
        ];
        for (i, expected) in data_rows {
            s.open();
            let r = button_rect(p, i, all.len());
            let got = s.click(r.x + 1.0, r.y + 1.0, 640.0, 480.0);
            assert_eq!(got, Some(expected), "row {i} should return {expected:?}");
            assert!(
                s.is_open(),
                "save/data action {expected:?} (row {i}) must keep the Settings panel open"
            );
        }
    }

    #[test]
    fn menu_entry_mirrors_keyconfiggg() {
        // One entry-slot (26px) above Keyconfiggg's 457, reusing its
        // three state sprites, requesting through the world flag.
        assert_eq!(MENU_ENTRY_Y, MENU_ENTRY_TEMPLATE_Y - 26.0);
        assert_eq!(MENU_ENTRY_TEMPLATE, 787);
        assert!(MENU_ENTRY_CODE.contains("ms_settings_open"));
    }
}
