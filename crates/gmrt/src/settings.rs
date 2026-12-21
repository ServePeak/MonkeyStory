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

use crate::save::SaveSummary;

/// What a Settings-panel click asks the shell to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsAction {
    /// Cycle presentation resolution 1x -> 2x -> Dynamic.
    CycleResolution,
    /// Download/copy a save slot file (via slot picker).
    ExportSave,
    /// Import a save file (file picker -> destination slot picker -> optional compare).
    ImportSave,
    /// Copy a transfer code for a chosen slot.
    ExportCode,
    /// Import a pasted transfer code.
    ImportCode,
    /// Upload a chosen local slot to a chosen cloud slot.
    CloudUpload,
    /// Download a chosen cloud slot into a chosen local slot.
    CloudDownload,
    /// Close the panel (also Esc / click outside).
    Close,
    /// Re-copy the transfer code currently shown in `CopyCode`.
    CopyCodeAgain,
    /// Attempt to read the system clipboard into `PasteCode`.
    PasteFromClipboard,
    /// Decode and import the transfer code currently in `PasteCode`.
    ConfirmPasteImport,
    /// Return from a sub-view (`CopyCode`/`PasteCode`/`Notice`/`SlotPicker`) to `Main`.
    BackToMain,
    /// Open the 3-slot Save/Load chooser from the Settings main menu.
    OpenSaveSlots,
    /// Primary action on slot card `0..3` in `SlotPicker`.
    PickSlot(u8),
    /// Save the live game into local slot `0..3` (`ManageLocal`).
    SaveToSlot(u8),
    /// Load occupied local slot `0..3` (`ManageLocal` / `TitleLoad`).
    LoadFromSlot(u8),
    /// Start a new game in empty local slot `0..3` (`ManageLocal` / `TitleLoad`).
    NewGameSlot(u8),
    /// Open the Settings `Main` menu from the Title Screen `Load` chooser.
    OpenSettingsFromTitle,
    /// Keep the existing save in `Compare`.
    CompareKeepCurrent,
    /// Overwrite the destination slot with the incoming save in `Compare`.
    CompareUseIncoming,
}

/// Which 3-slot chooser flow is currently active inside `SettingsView::SlotPicker`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SlotPickerFlow {
    /// Title Screen Load button: Load occupied slot, New Game empty slot,
    /// footer has `Settings / Cloud` and `Cancel`.
    TitleLoad,
    /// In-game Settings -> Save Slots: Save + Load/New on each card.
    ManageLocal,
    /// Choose an occupied local slot to export as a `.msav` file.
    ExportFile,
    /// Choose an occupied local slot to export as a transfer code.
    ExportCode,
    /// Choose a destination local slot for an incoming save (`source` label).
    ImportDest { source: String },
    /// Cloud Upload Step 1: choose an occupied local source slot.
    CloudUploadLocal,
    /// Cloud Upload Step 2: choose one of the 3 Google Drive cloud slots.
    CloudUploadTarget {
        local_slot: u8,
        local_summary: String,
    },
    /// Cloud Download Step 1: choose an occupied Google Drive cloud slot.
    CloudDownloadSource,
}

impl SlotPickerFlow {
    pub fn is_cloud(&self) -> bool {
        matches!(
            self,
            SlotPickerFlow::CloudUploadTarget { .. } | SlotPickerFlow::CloudDownloadSource
        )
    }

    pub fn is_source_only(&self) -> bool {
        matches!(
            self,
            SlotPickerFlow::ExportFile
                | SlotPickerFlow::ExportCode
                | SlotPickerFlow::CloudUploadLocal
                | SlotPickerFlow::CloudDownloadSource
        )
    }
}

/// Which view the in-game Settings panel is currently showing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SettingsView {
    #[default]
    Main,
    CopyCode {
        code: String,
        status: String,
    },
    PasteCode {
        input: String,
        status: String,
    },
    Notice {
        title: String,
        body: String,
        busy: bool,
    },
    SlotPicker {
        flow: SlotPickerFlow,
        slots: [Option<SaveSummary>; 3],
        active_slot: u8,
        status: String,
        now_ms: u64,
    },
    Compare {
        slot: u8,
        source: String,
        current: SaveSummary,
        incoming: SaveSummary,
        now_ms: u64,
    },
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
    /// Active panel view (`Main` menu or an in-game sub-view).
    pub view: SettingsView,
}

/// Panel width mirrors the message box (`message_size` width, 356);
/// the height is grown from the one-line prompt to fit the eight
/// action rows. The message host stretches the dialog background to
/// whatever box the game names, so a taller settings box is the same
/// scroll, taller.
pub const PANEL_W: f64 = 356.0;
pub const PANEL_H: f64 = 324.0;
pub const SLOT_PANEL_W: f64 = 540.0;
pub const SLOT_PANEL_H: f64 = 340.0;
pub const COMPARE_PANEL_W: f64 = 540.0;
pub const COMPARE_PANEL_H: f64 = 310.0;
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
/// Top of the parchment body area below the `Dialoger` top scroll roller
/// (where `Notice` body text starts, and where the main Settings
/// buttons and `CopyCode`/`PasteCode` boxes begin).
pub const BODY_TOP_Y: f64 = 50.0;
/// Gap between main Settings action buttons.
pub const BUTTON_GAP: f64 = 5.0;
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
        ("Save Slots".into(), SettingsAction::OpenSaveSlots),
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

/// Panel rect centred on a `(w, h)` surface for the standard Settings panel.
pub fn panel_rect(w: f64, h: f64) -> Rect {
    centered_rect(PANEL_W, PANEL_H, w, h)
}

/// Panel rect centred on a `(w, h)` surface sized for `view`.
pub fn panel_rect_for(view: &SettingsView, w: f64, h: f64) -> Rect {
    match view {
        SettingsView::SlotPicker { .. } => centered_rect(SLOT_PANEL_W, SLOT_PANEL_H, w, h),
        SettingsView::Compare { .. } => centered_rect(COMPARE_PANEL_W, COMPARE_PANEL_H, w, h),
        _ => panel_rect(w, h),
    }
}

fn centered_rect(target_w: f64, target_h: f64, w: f64, h: f64) -> Rect {
    let pw = target_w.min((w - 16.0).max(40.0).min(w.max(1.0)));
    let ph = target_h.min((h - 16.0).max(40.0).min(h.max(1.0)));
    Rect {
        x: (w - pw) / 2.0,
        y: (h - ph) / 2.0,
        w: pw,
        h: ph,
    }
}

/// One prompt button's rect: a full-width row (panel width minus
/// the form insets), starting at the top of the parchment body
/// ([`BODY_TOP_Y`], matching where `Upload cloud` / `Notice` body
/// text starts) and clamping upward only on very short panels.
pub fn button_rect(panel: Rect, i: usize, count: usize) -> Rect {
    let w = (panel.w - 2.0 * TEXT_PAD_X).max(24.0);
    let rows_n = count.max(1) as f64;
    let total_h = rows_n * BUTTON_H + (rows_n - 1.0) * BUTTON_GAP;
    let top = (panel.y + BODY_TOP_Y)
        .min(panel.y + panel.h - 12.0 - total_h)
        .max(panel.y);
    Rect {
        x: panel.x + TEXT_PAD_X,
        y: top + i as f64 * (BUTTON_H + BUTTON_GAP),
        w,
        h: BUTTON_H,
    }
}

/// Slot card rect inside `SettingsView::SlotPicker` (`i` in `0..3`).
pub fn slot_card_rect(panel: Rect, i: usize) -> Rect {
    let x = panel.x + 28.0;
    let w = (panel.w - 56.0).max(40.0);
    Rect {
        x,
        y: panel.y + 70.0 + i as f64 * 68.0,
        w,
        h: 62.0,
    }
}

/// Single right-aligned action button on a slot card.
pub fn slot_card_primary_button(card: Rect) -> Rect {
    let bw = 96.0_f64.min((card.w - 20.0).max(24.0));
    let bh = 24.0;
    Rect {
        x: card.x + card.w - 10.0 - bw,
        y: card.y + (card.h - bh) / 2.0,
        w: bw,
        h: bh,
    }
}

/// Dual right-aligned action buttons `(Save, Load/New)` for `ManageLocal`.
pub fn slot_card_dual_buttons(card: Rect) -> (Rect, Rect) {
    let bw = 72.0;
    let bh = 24.0;
    let gap = 6.0;
    let by = card.y + (card.h - bh) / 2.0;
    let right_x = card.x + card.w - 10.0 - bw;
    let left_x = right_x - gap - bw;
    (
        Rect {
            x: left_x,
            y: by,
            w: bw,
            h: bh,
        },
        Rect {
            x: right_x,
            y: by,
            w: bw,
            h: bh,
        },
    )
}

/// Side-by-side card rect inside `SettingsView::Compare` (`side` 0 = current, 1 = incoming).
pub fn compare_card_rect(panel: Rect, side: usize) -> Rect {
    let gap = 16.0;
    let w = ((panel.w - 56.0 - gap) / 2.0).max(40.0);
    Rect {
        x: panel.x + 28.0 + side as f64 * (w + gap),
        y: panel.y + 72.0,
        w,
        h: 196.0,
    }
}

/// Centered action button inside a `Compare` card.
pub fn compare_use_button(card: Rect) -> Rect {
    let bw = 112.0_f64.min((card.w - 16.0).max(24.0));
    let bh = 24.0;
    Rect {
        x: card.x + (card.w - bw) / 2.0,
        y: card.y + card.h - 32.0,
        w: bw,
        h: bh,
    }
}

/// One footer button rect for `CopyCode`, `PasteCode`, `Notice`, or `SlotPicker`.
pub fn subview_button_rect(panel: Rect, i: usize, count: usize) -> Rect {
    let gap = 8.0;
    let avail = (panel.w - 2.0 * TEXT_PAD_X).max(24.0);
    let gaps = gap * count.saturating_sub(1) as f64;
    let bw = ((avail - gaps) / count.max(1) as f64).clamp(44.0, 128.0);
    let total = bw * count as f64 + gaps;
    let left = panel.x + (panel.w - total) / 2.0;
    Rect {
        x: left + i as f64 * (bw + gap),
        y: panel.y + panel.h - 20.0 - BUTTON_H,
        w: bw,
        h: BUTTON_H,
    }
}

/// Text box rect shared by `CopyCode` and `PasteCode` sub-views.
pub fn subview_box_rect(panel: Rect) -> Rect {
    Rect {
        x: panel.x + TEXT_PAD_X,
        y: panel.y + BODY_TOP_Y,
        w: (panel.w - 2.0 * TEXT_PAD_X).max(24.0),
        h: (panel.h - BODY_TOP_Y - 80.0).max(40.0),
    }
}

impl Settings {
    pub fn new(enabled: bool, res_label: impl Into<String>) -> Self {
        Settings {
            enabled,
            open: false,
            res_label: res_label.into(),
            view: SettingsView::Main,
        }
    }

    /// Whether the shell should paint the panel. The sim is *not*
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
            self.view = SettingsView::Main;
        }
    }

    pub fn close(&mut self) {
        self.open = false;
        self.view = SettingsView::Main;
    }

    /// Return to `Main` from a sub-view (leaving the panel open), or close
    /// the panel from `Main` / `TitleLoad`. `Compare` requires an explicit
    /// Keep/Use button click and ignores Esc. Returns `true` if open.
    pub fn back_or_close(&mut self) -> bool {
        if !self.is_open() {
            return false;
        }
        match &self.view {
            SettingsView::Compare { .. } => true,
            SettingsView::SlotPicker {
                flow: SlotPickerFlow::TitleLoad,
                ..
            }
            | SettingsView::Main => {
                self.close();
                false
            }
            _ => {
                self.view = SettingsView::Main;
                true
            }
        }
    }

    pub fn show_slot_picker(
        &mut self,
        flow: SlotPickerFlow,
        slots: [Option<SaveSummary>; 3],
        active_slot: u8,
        status: impl Into<String>,
        now_ms: u64,
    ) {
        if self.enabled {
            self.open = true;
            self.view = SettingsView::SlotPicker {
                flow,
                slots,
                active_slot,
                status: status.into(),
                now_ms,
            };
        }
    }

    pub fn show_compare(
        &mut self,
        slot: u8,
        source: impl Into<String>,
        current: SaveSummary,
        incoming: SaveSummary,
        now_ms: u64,
    ) {
        if self.enabled {
            self.open = true;
            self.view = SettingsView::Compare {
                slot,
                source: source.into(),
                current,
                incoming,
                now_ms,
            };
        }
    }

    pub fn show_copy_code(&mut self, code: impl Into<String>, status: impl Into<String>) {
        if self.enabled {
            self.open = true;
            self.view = SettingsView::CopyCode {
                code: code.into(),
                status: status.into(),
            };
        }
    }

    pub fn show_paste_code(&mut self, input: impl Into<String>, status: impl Into<String>) {
        if self.enabled {
            self.open = true;
            self.view = SettingsView::PasteCode {
                input: input.into(),
                status: status.into(),
            };
        }
    }

    pub fn set_paste_input(&mut self, new_input: impl Into<String>) {
        if let SettingsView::PasteCode { input, .. } = &mut self.view {
            *input = new_input.into();
        }
    }

    pub fn paste_input(&self) -> &str {
        match &self.view {
            SettingsView::PasteCode { input, .. } => input.as_str(),
            _ => "",
        }
    }

    pub fn set_status(&mut self, new_status: impl Into<String>) {
        match &mut self.view {
            SettingsView::CopyCode { status, .. } | SettingsView::PasteCode { status, .. } => {
                *status = new_status.into();
            }
            _ => {}
        }
    }

    pub fn show_notice(&mut self, title: impl Into<String>, body: impl Into<String>, busy: bool) {
        if self.enabled {
            self.open = true;
            self.view = SettingsView::Notice {
                title: title.into(),
                body: body.into(),
                busy,
            };
        }
    }

    pub fn is_paste_open(&self) -> bool {
        self.is_open() && matches!(self.view, SettingsView::PasteCode { .. })
    }

    pub fn is_copy_open(&self) -> bool {
        self.is_open() && matches!(self.view, SettingsView::CopyCode { .. })
    }

    pub fn paste_box_contains(&self, px: f64, py: f64, w: f64, h: f64) -> bool {
        self.is_paste_open() && subview_box_rect(panel_rect(w, h)).contains(px, py)
    }

    /// Click at surface coords → action to execute, if any. A click on
    /// a button runs its action; only the Close button dismisses the
    /// panel. Resolution and the save/code/cloud data actions keep it
    /// open: resolution so its new label shows; the others so file
    /// pickers, the code/cloud dialogs, cancel, failure and status leave
    /// the player in the panel; a successful in-game import leaves for
    /// the title via the shell's own reload. A click elsewhere on the
    /// panel is swallowed; a click outside closes (except while a busy
    /// `Notice` is active, which requires clicking Cancel). Only
    /// meaningful while open.
    pub fn click(&mut self, px: f64, py: f64, w: f64, h: f64) -> Option<SettingsAction> {
        if !self.is_open() {
            return None;
        }
        let panel = panel_rect_for(&self.view, w, h);
        match &self.view {
            SettingsView::Main => {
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
            SettingsView::CopyCode { .. } => {
                if subview_button_rect(panel, 0, 2).contains(px, py) {
                    return Some(SettingsAction::CopyCodeAgain);
                }
                if subview_button_rect(panel, 1, 2).contains(px, py) {
                    self.view = SettingsView::Main;
                    return Some(SettingsAction::BackToMain);
                }
                if !panel.contains(px, py) {
                    self.close();
                    return Some(SettingsAction::Close);
                }
                None
            }
            SettingsView::PasteCode { .. } => {
                if subview_button_rect(panel, 0, 3).contains(px, py) {
                    return Some(SettingsAction::PasteFromClipboard);
                }
                if subview_button_rect(panel, 1, 3).contains(px, py) {
                    return Some(SettingsAction::ConfirmPasteImport);
                }
                if subview_button_rect(panel, 2, 3).contains(px, py) {
                    self.view = SettingsView::Main;
                    return Some(SettingsAction::BackToMain);
                }
                if !panel.contains(px, py) {
                    self.close();
                    return Some(SettingsAction::Close);
                }
                None
            }
            SettingsView::Notice { busy, .. } => {
                let is_busy = *busy;
                if subview_button_rect(panel, 0, 1).contains(px, py) {
                    self.view = SettingsView::Main;
                    return Some(SettingsAction::BackToMain);
                }
                if !panel.contains(px, py) {
                    if is_busy {
                        return None;
                    }
                    self.close();
                    return Some(SettingsAction::Close);
                }
                None
            }
            SettingsView::SlotPicker { flow, slots, .. } => {
                let is_title = matches!(flow, SlotPickerFlow::TitleLoad);
                let is_manage = matches!(flow, SlotPickerFlow::ManageLocal);
                let is_source_only = flow.is_source_only();
                for i in 0..3 {
                    let card = slot_card_rect(panel, i);
                    let occupied = slots[i].is_some();
                    if is_manage {
                        let (save_r, second_r) = slot_card_dual_buttons(card);
                        if save_r.contains(px, py) {
                            return Some(SettingsAction::SaveToSlot(i as u8));
                        }
                        if second_r.contains(px, py) {
                            return Some(if occupied {
                                SettingsAction::LoadFromSlot(i as u8)
                            } else {
                                SettingsAction::NewGameSlot(i as u8)
                            });
                        }
                    } else if is_source_only && !occupied {
                        continue;
                    } else if slot_card_primary_button(card).contains(px, py) {
                        if is_title {
                            return Some(if occupied {
                                SettingsAction::LoadFromSlot(i as u8)
                            } else {
                                SettingsAction::NewGameSlot(i as u8)
                            });
                        }
                        return Some(SettingsAction::PickSlot(i as u8));
                    }
                }
                if is_title {
                    if subview_button_rect(panel, 0, 2).contains(px, py) {
                        self.view = SettingsView::Main;
                        return Some(SettingsAction::OpenSettingsFromTitle);
                    }
                    if subview_button_rect(panel, 1, 2).contains(px, py) {
                        self.close();
                        return Some(SettingsAction::Close);
                    }
                    if !panel.contains(px, py) {
                        self.close();
                        return Some(SettingsAction::Close);
                    }
                } else {
                    if subview_button_rect(panel, 0, 1).contains(px, py) {
                        self.view = SettingsView::Main;
                        return Some(SettingsAction::BackToMain);
                    }
                    if !panel.contains(px, py) {
                        self.close();
                        return Some(SettingsAction::Close);
                    }
                }
                None
            }
            SettingsView::Compare { .. } => {
                if compare_use_button(compare_card_rect(panel, 0)).contains(px, py) {
                    return Some(SettingsAction::CompareKeepCurrent);
                }
                if compare_use_button(compare_card_rect(panel, 1)).contains(px, py) {
                    return Some(SettingsAction::CompareUseIncoming);
                }
                // Explicit choice required: outside clicks are ignored.
                None
            }
        }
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
        assert_eq!((p.w, p.h), (356.0, 324.0));
        assert!((p.x - (640.0 - p.w) / 2.0).abs() < 0.01);
        assert!((p.y - (480.0 - p.h) / 2.0).abs() < 0.01);
    }

    #[test]
    fn buttons_fit_inside_panel_and_hit_all_actions() {
        let mut s = Settings::new(true, "Dynamic");
        s.open();
        let p = panel_rect(640.0, 480.0);
        let all = rows("Dynamic");
        assert_eq!(all.len(), 9);
        for (i, (label, _)) in all.iter().enumerate() {
            let r = button_rect(p, i, all.len());
            assert!(
                r.x >= p.x && r.y >= p.y && r.x + r.w <= p.x + p.w && r.y + r.h <= p.y + p.h,
                "button {i} ({label}) escapes the panel: {r:?} in {p:?}"
            );
        }
        let slots = button_rect(p, 0, all.len());
        assert_eq!(
            s.click(slots.x + 1.0, slots.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::OpenSaveSlots)
        );
        // Resolution stays open; Close closes; outside click closes.
        let res = button_rect(p, 1, all.len());
        assert_eq!(
            s.click(res.x + 1.0, res.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::CycleResolution)
        );
        assert!(s.is_open());
        let close = button_rect(p, 8, all.len());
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
        // Rows 2..=7 are the save/code/cloud data actions (0 slots,
        // 1 resolution, 8 Close).
        let data_rows = [
            (2, SettingsAction::ExportSave),
            (3, SettingsAction::ImportSave),
            (4, SettingsAction::ExportCode),
            (5, SettingsAction::ImportCode),
            (6, SettingsAction::CloudUpload),
            (7, SettingsAction::CloudDownload),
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

    #[test]
    fn subviews_fit_and_route_clicks_and_back() {
        let mut s = Settings::new(true, "Dynamic");
        let p = panel_rect(640.0, 480.0);
        let box_r = subview_box_rect(p);
        assert_eq!(
            button_rect(p, 0, rows("Dynamic").len()).y,
            p.y + BODY_TOP_Y,
            "main Settings buttons start at BODY_TOP_Y (same top as Notice text)"
        );
        assert_eq!(
            box_r.y,
            p.y + BODY_TOP_Y,
            "subview box starts at BODY_TOP_Y"
        );
        assert!(
            box_r.x >= p.x
                && box_r.y >= p.y
                && box_r.x + box_r.w <= p.x + p.w
                && box_r.y + box_r.h <= p.y + p.h
        );
        for count in 1..=3 {
            for i in 0..count {
                let r = subview_button_rect(p, i, count);
                assert!(
                    r.x >= p.x && r.y >= p.y && r.x + r.w <= p.x + p.w && r.y + r.h <= p.y + p.h,
                    "subview button {i}/{count} escapes panel: {r:?} in {p:?}"
                );
            }
        }

        // CopyCode: Copy stays in CopyCode, Back returns to Main, outside closes.
        s.show_copy_code("CODE123", "Copied");
        assert!(s.is_copy_open());
        let b0 = subview_button_rect(p, 0, 2);
        assert_eq!(
            s.click(b0.x + 1.0, b0.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::CopyCodeAgain)
        );
        assert!(s.is_copy_open());
        let b1 = subview_button_rect(p, 1, 2);
        assert_eq!(
            s.click(b1.x + 1.0, b1.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::BackToMain)
        );
        assert_eq!(s.view, SettingsView::Main);
        assert!(s.is_open());

        s.show_copy_code("CODE123", "");
        assert_eq!(s.click(2.0, 2.0, 640.0, 480.0), Some(SettingsAction::Close));
        assert!(!s.is_open());

        // PasteCode: paste box hit-test, Paste/Import stay open, Back/Esc return to Main.
        s.show_paste_code("", "Ready");
        assert!(s.is_paste_open());
        assert!(s.paste_box_contains(box_r.x + 5.0, box_r.y + 5.0, 640.0, 480.0));
        assert!(!s.paste_box_contains(2.0, 2.0, 640.0, 480.0));
        s.set_paste_input("MSAV-ABC");
        assert_eq!(s.paste_input(), "MSAV-ABC");
        s.set_status("Checking");
        assert_eq!(
            s.view,
            SettingsView::PasteCode {
                input: "MSAV-ABC".into(),
                status: "Checking".into()
            }
        );
        let p0 = subview_button_rect(p, 0, 3);
        let p1 = subview_button_rect(p, 1, 3);
        assert_eq!(
            s.click(p0.x + 1.0, p0.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::PasteFromClipboard)
        );
        assert_eq!(
            s.click(p1.x + 1.0, p1.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::ConfirmPasteImport)
        );
        assert!(s.is_paste_open());
        assert!(s.back_or_close());
        assert_eq!(s.view, SettingsView::Main);
        assert!(!s.back_or_close());
        assert!(!s.is_open());

        // Busy Notice ignores outside clicks; Cancel button returns to Main.
        s.show_notice("Cloud", "Uploading...", true);
        assert_eq!(s.click(2.0, 2.0, 640.0, 480.0), None);
        assert!(s.is_open());
        let n0 = subview_button_rect(p, 0, 1);
        assert_eq!(
            s.click(n0.x + 1.0, n0.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::BackToMain)
        );
        assert_eq!(s.view, SettingsView::Main);

        // Non-busy Notice closes on outside click.
        s.show_notice("Export", "Done", false);
        assert_eq!(s.click(2.0, 2.0, 640.0, 480.0), Some(SettingsAction::Close));
        assert!(!s.is_open());
    }

    #[test]
    fn slot_picker_and_compare_geometry_and_modal_rules() {
        let mut s = Settings::new(true, "Dynamic");
        let sum = SaveSummary {
            name: "Alpha".into(),
            level: 10,
            mesos: 500,
            job: "Monkey".into(),
            exp: 120,
            room: 1,
            saved_at_ms: 1_000_000,
        };
        let slots = [Some(sum.clone()), None, None];

        // TitleLoad: occupied -> Load, empty -> New Game, footer -> Settings/Cloud & Cancel.
        s.show_slot_picker(SlotPickerFlow::TitleLoad, slots.clone(), 0, "", 2_000_000);
        let sp = panel_rect_for(&s.view, 640.0, 480.0);
        for i in 0..3 {
            let c = slot_card_rect(sp, i);
            assert!(
                c.x >= sp.x && c.y >= sp.y && c.x + c.w <= sp.x + sp.w && c.y + c.h <= sp.y + sp.h
            );
        }
        let b0 = slot_card_primary_button(slot_card_rect(sp, 0));
        let b1 = slot_card_primary_button(slot_card_rect(sp, 1));
        assert_eq!(
            s.click(b0.x + 1.0, b0.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::LoadFromSlot(0))
        );
        assert_eq!(
            s.click(b1.x + 1.0, b1.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::NewGameSlot(1))
        );
        let settings_btn = subview_button_rect(sp, 0, 2);
        assert_eq!(
            s.click(settings_btn.x + 1.0, settings_btn.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::OpenSettingsFromTitle)
        );
        assert_eq!(s.view, SettingsView::Main);

        // TitleLoad Esc closes.
        s.show_slot_picker(SlotPickerFlow::TitleLoad, slots.clone(), 0, "", 2_000_000);
        assert!(!s.back_or_close());
        assert!(!s.is_open());

        // ManageLocal: Save + Load on occupied, Save + New on empty.
        s.show_slot_picker(SlotPickerFlow::ManageLocal, slots.clone(), 0, "", 2_000_000);
        let (sv0, ld0) = slot_card_dual_buttons(slot_card_rect(sp, 0));
        let (sv1, nw1) = slot_card_dual_buttons(slot_card_rect(sp, 1));
        assert_eq!(
            s.click(sv0.x + 1.0, sv0.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::SaveToSlot(0))
        );
        assert_eq!(
            s.click(ld0.x + 1.0, ld0.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::LoadFromSlot(0))
        );
        assert_eq!(
            s.click(sv1.x + 1.0, sv1.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::SaveToSlot(1))
        );
        assert_eq!(
            s.click(nw1.x + 1.0, nw1.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::NewGameSlot(1))
        );

        // Source-only flow ignores empty slots.
        s.show_slot_picker(SlotPickerFlow::CloudDownloadSource, slots, 0, "", 2_000_000);
        assert_eq!(
            s.click(b0.x + 1.0, b0.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::PickSlot(0))
        );
        assert_eq!(s.click(b1.x + 1.0, b1.y + 1.0, 640.0, 480.0), None);
        assert!(s.back_or_close());
        assert_eq!(s.view, SettingsView::Main);

        // Compare ignores outside click and Esc; explicit buttons win.
        s.show_compare(0, "SAVE CODE", sum.clone(), sum, 2_000_000);
        let cp = panel_rect_for(&s.view, 640.0, 480.0);
        assert_eq!(s.click(2.0, 2.0, 640.0, 480.0), None);
        assert!(s.back_or_close());
        assert!(matches!(s.view, SettingsView::Compare { .. }));
        let keep = compare_use_button(compare_card_rect(cp, 0));
        let take = compare_use_button(compare_card_rect(cp, 1));
        assert_eq!(
            s.click(keep.x + 1.0, keep.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::CompareKeepCurrent)
        );
        assert_eq!(
            s.click(take.x + 1.0, take.y + 1.0, 640.0, 480.0),
            Some(SettingsAction::CompareUseIncoming)
        );
    }
}
