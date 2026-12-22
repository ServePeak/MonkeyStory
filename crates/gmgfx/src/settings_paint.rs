//! Settings panel paint (0.3.1), shared by the three shells.
//!
//! `gmrt::settings` owns state/geometry/actions (it cannot depend on
//! `gmgfx`); this module owns the pixels. Shells call
//! [`paint_settings`] after the sim frame, exactly like the message
//! box overlay — host paint, never sim ops, so a closed panel leaves
//! frames byte-identical.
//!
//! The panel is an **in-game message-style window** (user-directed
//! 2026-12-15; background corrected 2026-12-20): the generic
//! Load-save / NPC-chat scroll (`Dialoger`, slot 86) stretched to the
//! panel rect — the same stretch `draw_box`/`paint_box` apply to
//! `message_background` — with the label at the form's own 24/16
//! inset in the game's text font, and prompt-style buttons along the
//! bottom (`draw_box`'s button look: light face, dark edge, centred
//! caption). Fonts are picked the way the message host picks them —
//! by the style's face/size/bold against the game's font records — so
//! Settings text is the same text the Load/NPC prompt draws, not font
//! slot 0 by habit.
//!
//! The sim keeps running while the panel is open, so the game's
//! cursor object keeps following the mouse; shells re-blit it
//! ([`paint_cursor`]) *after* the panel so it stays on top (#6).

use crate::canvas::Canvas;
use crate::texture::{BackgroundTable, SpriteTable};
use gmdata::font::Font;
use gmrt::save::{latest_side, save_age_text, save_date_text};
use gmrt::settings::{
    button_rect, compare_card_rect, compare_use_button, panel_rect_for, rows,
    slot_card_dual_buttons, slot_card_primary_button, slot_card_rect, subview_box_rect,
    subview_button_rect, Rect, Settings, SettingsView, SlotPickerFlow, BODY_TOP_Y, BUTTON_H,
    BUTTON_STRIP_H, PANEL_BACKGROUND, TEXT_PAD_X, TEXT_PAD_Y,
};

/// GM button face/edge (`draw_box`'s constants, as BGRA).
const BORDER: [u8; 4] = [0x20, 0x20, 0x20, 255];
const BUTTON_FACE: [u8; 4] = [0xD8, 0xD8, 0xD8, 255];
const BUTTON_GREEN: [u8; 4] = [0xBE, 0xE2, 0xBF, 255];
const BUTTON_ORANGE: [u8; 4] = [0xA8, 0xCA, 0xED, 255];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];
const MUTED: [u8; 4] = [0x60, 0x60, 0x60, 255];
const LOCAL_CARD_FILL: [u8; 4] = [0xEC, 0xF4, 0xF8, 255];
const CLOUD_CARD_FILL: [u8; 4] = [0xF6, 0xF0, 0xE2, 255];
const LOCAL_BORDER: [u8; 4] = [0x38, 0x48, 0x58, 255];
const CLOUD_BORDER: [u8; 4] = [0x88, 0x6E, 0x18, 255];
const ACTIVE_GOLD: [u8; 4] = [0x20, 0xA8, 0xE8, 255];
const DATE_BAR_NAVY: [u8; 4] = [0x6E, 0x3C, 0x1E, 255];
const LATEST_TEXT: [u8; 4] = [0x00, 0x28, 0xA0, 255];
/// Flat fallback panel fill when the shell has no background table
/// (unit tests without game data): the Load form's light ground.
const FALLBACK_PANEL: [u8; 4] = [0xF0, 0xF0, 0xF0, 255];

/// Pick the game font the style would use for `face` at `size` with
/// `bold`: face+size+bold, then face+size, then face+bold, then
/// face, then size, then smallest (the Load prompt's Arial 10
/// record is face+size with several Arial records present, so size
/// must outrank bare face). Mirrors the message host's intent
/// without depending on a shell's `Shared`.
pub fn pick_font<'a>(
    fonts: &'a std::collections::BTreeMap<i32, std::sync::Arc<Font>>,
    face: &str,
    size: u32,
    bold: bool,
) -> Option<&'a Font> {
    let face_lc = face.to_ascii_lowercase();
    let is_face = |f: &&std::sync::Arc<Font>| f.face.eq_ignore_ascii_case(&face_lc);
    let is_bold = |f: &&std::sync::Arc<Font>| (f.bold != 0) == bold;
    let fits = |f: &&std::sync::Arc<Font>| f.size == size || (size == 0 && f.size != 0);
    fonts
        .values()
        .find(|f| is_face(f) && is_bold(f) && fits(f))
        .or_else(|| fonts.values().find(|f| is_face(f) && fits(f)))
        .or_else(|| fonts.values().find(|f| is_face(f) && is_bold(f)))
        .or_else(|| fonts.values().find(|f| is_face(f)))
        .or_else(|| {
            fonts
                .values()
                .filter(|f| f.size == size)
                .min_by_key(|f| f.size)
        })
        .or_else(|| fonts.values().min_by_key(|f| f.size))
        .map(|f| &**f)
}

/// Paint the Settings panel when open. No-op when disabled or
/// closed — the parity/headless and in-game-menu cases.
///
/// `text_font` is the game's Arial-10 record (slot 3 in the shipped
/// data; shells pass their styled pick), `button_font` the same
/// record (the Load prompt sets one face for both). `backgrounds`
/// supplies the Dialoger message scroll ([`PANEL_BACKGROUND`]); `None`
/// fills the form's light ground.
pub fn paint_settings(
    canvas: &mut Canvas,
    text_font: &Font,
    button_font: &Font,
    settings: &Settings,
    backgrounds: Option<&BackgroundTable>,
) {
    if !settings.enabled || !settings.open {
        return;
    }
    let (w, h) = (canvas.width as f64, canvas.height as f64);
    let panel = panel_rect_for(&settings.view, w, h);
    paint_background(canvas, panel, backgrounds);
    match &settings.view {
        SettingsView::Main => {
            // Label at the form inset, like the Load prompt's "Username:".
            draw_text_at(
                canvas,
                text_font,
                "Settings",
                panel.x + TEXT_PAD_X,
                panel.y + TEXT_PAD_Y,
                BLACK,
            );
            // Prompt buttons along the bottom strip, `draw_box`'s look.
            let all = rows(&settings.res_label);
            for (i, (label, _)) in all.iter().enumerate() {
                let r = button_rect(panel, i, all.len());
                paint_prompt_button(canvas, button_font, r, label);
            }
        }
        SettingsView::CopyCode { code, status } => {
            draw_text_at(
                canvas,
                text_font,
                "Copy transfer code",
                panel.x + TEXT_PAD_X,
                panel.y + TEXT_PAD_Y,
                BLACK,
            );
            let box_r = subview_box_rect(panel);
            fill_rect(canvas, box_r, WHITE);
            stroke_rect(canvas, box_r, BORDER);
            let line_h = crate::text::line_height(text_font).max(12.0) + 2.0;
            let inner_w = (box_r.w - 12.0).max(16.0);
            let max_lines = (((box_r.h - 12.0) / line_h).floor() as usize).max(1);
            let mut lines = wrap_chars(text_font, code, inner_w);
            if lines.len() > max_lines {
                lines.truncate(max_lines);
                if let Some(last) = lines.last_mut() {
                    while !last.is_empty()
                        && crate::text::text_width(text_font, &format!("{last}...")) > inner_w
                    {
                        last.pop();
                    }
                    last.push_str("...");
                }
            }
            for (i, line) in lines.iter().enumerate() {
                draw_text_at(
                    canvas,
                    text_font,
                    line,
                    box_r.x + 6.0,
                    box_r.y + 6.0 + i as f64 * line_h,
                    BLACK,
                );
            }
            paint_status_lines(canvas, text_font, panel, box_r, status);
            for (i, label) in ["Copy", "Back"].iter().enumerate() {
                paint_prompt_button(canvas, button_font, subview_button_rect(panel, i, 2), label);
            }
        }
        SettingsView::PasteCode { input, status } => {
            draw_text_at(
                canvas,
                text_font,
                "Paste transfer code",
                panel.x + TEXT_PAD_X,
                panel.y + TEXT_PAD_Y,
                BLACK,
            );
            let box_r = subview_box_rect(panel);
            fill_rect(canvas, box_r, WHITE);
            stroke_rect(canvas, box_r, BORDER);
            let line_h = crate::text::line_height(text_font).max(12.0) + 2.0;
            let inner_w = (box_r.w - 12.0).max(16.0);
            let max_lines = (((box_r.h - 12.0) / line_h).floor() as usize).max(1);
            if input.is_empty() {
                draw_text_at(
                    canvas,
                    text_font,
                    "Ctrl+V / Cmd+V or click Paste",
                    box_r.x + 6.0,
                    box_r.y + 6.0,
                    MUTED,
                );
            } else {
                let with_caret = format!("{input}|");
                let lines = wrap_chars(text_font, &with_caret, inner_w);
                // Show the tail so newly typed/pasted characters and the caret stay visible.
                let start = lines.len().saturating_sub(max_lines);
                for (i, line) in lines[start..].iter().enumerate() {
                    draw_text_at(
                        canvas,
                        text_font,
                        line,
                        box_r.x + 6.0,
                        box_r.y + 6.0 + i as f64 * line_h,
                        BLACK,
                    );
                }
            }
            paint_status_lines(canvas, text_font, panel, box_r, status);
            for (i, label) in ["Paste", "Import", "Back"].iter().enumerate() {
                paint_prompt_button(canvas, button_font, subview_button_rect(panel, i, 3), label);
            }
        }
        SettingsView::Notice { title, body, busy } => {
            draw_text_at(
                canvas,
                text_font,
                title,
                panel.x + TEXT_PAD_X,
                panel.y + TEXT_PAD_Y,
                BLACK,
            );
            let line_h = crate::text::line_height(text_font).max(12.0) + 2.0;
            let max_w = (panel.w - 2.0 * TEXT_PAD_X).max(24.0);
            let top = panel.y + BODY_TOP_Y;
            let bottom = panel.y + panel.h - 20.0 - BUTTON_H - 8.0;
            let max_lines = (((bottom - top) / line_h).floor() as usize).max(1);
            let lines = wrap_words_with_char_break(text_font, body, max_w);
            for (i, line) in lines.iter().take(max_lines).enumerate() {
                draw_text_at(
                    canvas,
                    text_font,
                    line,
                    panel.x + TEXT_PAD_X,
                    top + i as f64 * line_h,
                    BLACK,
                );
            }
            let btn_label = if *busy { "Cancel" } else { "OK" };
            paint_prompt_button(
                canvas,
                button_font,
                subview_button_rect(panel, 0, 1),
                btn_label,
            );
        }
        SettingsView::SlotPicker {
            flow,
            slots,
            active_slot,
            status,
            now_ms,
        } => {
            paint_slot_picker(
                canvas,
                text_font,
                button_font,
                panel,
                flow,
                slots,
                *active_slot,
                status,
                *now_ms,
            );
        }
        SettingsView::Compare {
            slot,
            source,
            current,
            incoming,
            now_ms,
        } => {
            paint_compare(
                canvas,
                text_font,
                button_font,
                panel,
                *slot,
                source,
                current,
                incoming,
                *now_ms,
            );
        }
    }
    let _ = BUTTON_STRIP_H; // strip height is layout-owned by gmrt
}

/// Re-blit the game's cursor sprite (`cursorobject`, sprite 96)
/// over the panel at its screen position, so the cursor stays the
/// topmost thing drawn (#6) while the sim keeps running (#3).
pub fn paint_cursor(
    canvas: &mut Canvas,
    textures: &SpriteTable,
    sprite: i32,
    frame: usize,
    origin: (f64, f64),
    sx: f64,
    sy: f64,
) {
    let Some(frames) = textures.get(&sprite) else {
        return;
    };
    let Some(tex) = frames.get(frame) else { return };
    if tex.width == 0 || tex.height == 0 {
        return;
    }
    crate::draw::blit(
        canvas,
        tex,
        sx - origin.0,
        sy - origin.1,
        1.0,
        1.0,
        crate::draw::Blend::Normal,
    );
}

/// Install the injected Settings menu entry's own relabeled button art.
///
/// The cloned `Keyconfiggg` Draw event draws the native blue menu buttons
/// (743 normal / 745 hover / 744 pressed) with "KEY CONFIG" baked into the
/// pixels; `gmrt` rewrites that Draw event to the custom ids
/// (`MENU_ENTRY_ART_MAP`). This generates those textures by copying each
/// native 83×27 frame, erasing the baked caption/halo band (`x=9..=62`,
/// `y=8..=19`) from the clean reference gradient column (`x=70`), and
/// rendering `"SETTINGS"` in the native 7px pixel font at `(12, 10)` with
/// its 1px 2-tone halo across normal, hover, and pressed states. The outer
/// chrome, multi-band horizontal blue gradient, bottom dither row, and left
/// rounded vertical pill icon are preserved pixel-for-pixel.
///
/// Interactive shells call this once after building their sprite table;
/// headless/parity shells never do, so their frames and fingerprints stay
/// byte-identical. No-op when the native sprites are absent.
pub fn install_menu_entry_art(table: &mut SpriteTable) {
    for &(native, custom) in gmrt::settings::MENU_ENTRY_ART_MAP {
        let Some(src) = table.get(&native).and_then(|f| f.first()).cloned() else {
            continue;
        };
        let palette = menu_button_palette(custom);
        let tex = relabel_menu_button(&src, palette);
        table.insert(custom, vec![tex]);
    }
}

/// Exact BGRA `[b, g, r, a]` text and 2-tone halo palette for one native
/// menu button state, measured directly from `Quiterr` (570), `Quitover`
/// (571), and `Quitclick` (572).
#[derive(Clone, Copy)]
struct MenuButtonPalette {
    text: [u8; 4],
    halo_4: [u8; 4],
    halo_diag: [u8; 4],
}

fn menu_button_palette(custom_id: i32) -> MenuButtonPalette {
    match custom_id {
        gmrt::settings::MENU_ENTRY_ART_HOVER => MenuButtonPalette {
            text: [0xFF, 0xFF, 0xFF, 0xFF],      // RGB(255, 255, 255)
            halo_4: [0xC8, 0x80, 0x00, 0xFF],    // RGB(0, 128, 200)
            halo_diag: [0xDE, 0x9A, 0x00, 0xFF], // RGB(0, 154, 222)
        },
        gmrt::settings::MENU_ENTRY_ART_PRESSED => MenuButtonPalette {
            text: [0xFF, 0xEF, 0xCE, 0xFF],      // RGB(206, 239, 255)
            halo_4: [0x9C, 0x6C, 0x10, 0xFF],    // RGB(16, 108, 156)
            halo_diag: [0xA5, 0x75, 0x10, 0xFF], // RGB(16, 117, 165)
        },
        _ => MenuButtonPalette {
            // MENU_ENTRY_ART_NORMAL
            text: [0xFF, 0xEF, 0xCE, 0xFF],      // RGB(206, 239, 255)
            halo_4: [0xAD, 0x8A, 0x21, 0xFF],    // RGB(33, 138, 173)
            halo_diag: [0xBD, 0x8A, 0x21, 0xFF], // RGB(33, 138, 189)
        },
    }
}

/// 7px-tall pixel glyphs matching the baked `QUIT GAME` (570/571/572) and
/// `KEY CONFIG` (743/745/744) button captions pixel-for-pixel.
fn menu_glyph(ch: char) -> &'static [&'static str] {
    match ch {
        'S' => &[".##.", "#..#", "#...", ".##.", "...#", "#..#", ".##."],
        'E' => &["####", "#...", "#...", "###.", "#...", "#...", "####"],
        'T' => &["###", ".#.", ".#.", ".#.", ".#.", ".#.", ".#."],
        'I' => &["#", "#", "#", "#", "#", "#", "#"],
        'N' => &["#..#", "#..#", "##.#", "#.##", "#..#", "#..#", "#..#"],
        'G' => &[".##.", "#..#", "#...", "#.##", "#..#", "#..#", ".##."],
        _ => &[],
    }
}

/// Copy one native 83×27 menu button, erase its baked caption/halo band
/// from clean column `x=70` (preserving the left pill, borders, top gloss,
/// multi-band gradient, and `y=20` dither row), and render `"SETTINGS"` at
/// `(12, 10)` in the native 7px pixel font with a 1px 8-connected 2-tone
/// halo.
fn relabel_menu_button(
    src: &crate::texture::Texture,
    palette: MenuButtonPalette,
) -> crate::texture::Texture {
    if src.width < 72 || src.height < 22 {
        return src.clone();
    }
    let (w, h) = (src.width as usize, src.height as usize);
    let src_px = src.pixels();
    let mut pixels = src_px.to_vec();

    // Scanline erase across x=9..=62, y=8..=19 using clean column x=70.
    // Preserves the left vertical pill (x=4..=8), outer chrome, and y=20 dither.
    let ref_x = 70usize;
    for y in 8usize..=19 {
        let ref_at = (y * w + ref_x) * 4;
        let bg = [
            src_px[ref_at],
            src_px[ref_at + 1],
            src_px[ref_at + 2],
            src_px[ref_at + 3],
        ];
        for x in 9usize..=62 {
            let at = (y * w + x) * 4;
            pixels[at..at + 4].copy_from_slice(&bg);
        }
    }

    // Rasterize "SETTINGS" starting at (12, 10) with 1px inter-letter spacing.
    let mut lit = vec![false; w * h];
    let mut cx = 12usize;
    let cy = 10usize;
    for ch in "SETTINGS".chars() {
        let rows = menu_glyph(ch);
        let gw = rows.first().map(|r| r.len()).unwrap_or(0);
        for (dy, row) in rows.iter().enumerate() {
            for (dx, byte) in row.bytes().enumerate() {
                if byte == b'#' {
                    let x = cx + dx;
                    let y = cy + dy;
                    if x < w && y < h {
                        lit[y * w + x] = true;
                    }
                }
            }
        }
        cx += gw + 1;
    }

    let is_lit = |x: isize, y: isize| -> bool {
        if x < 0 || y < 0 || x >= w as isize || y >= h as isize {
            return false;
        }
        lit[y as usize * w + x as usize]
    };

    // Pass 1: diagonal-only 8-connected halo.
    for y in 0..h {
        for x in 0..w {
            if lit[y * w + x] {
                continue;
            }
            let (xi, yi) = (x as isize, y as isize);
            let diag = is_lit(xi - 1, yi - 1)
                || is_lit(xi + 1, yi - 1)
                || is_lit(xi - 1, yi + 1)
                || is_lit(xi + 1, yi + 1);
            if diag {
                let at = (y * w + x) * 4;
                pixels[at..at + 4].copy_from_slice(&palette.halo_diag);
            }
        }
    }
    // Pass 2: 4-connected halo (overrides diagonal where both apply).
    for y in 0..h {
        for x in 0..w {
            if lit[y * w + x] {
                continue;
            }
            let (xi, yi) = (x as isize, y as isize);
            let card = is_lit(xi - 1, yi)
                || is_lit(xi + 1, yi)
                || is_lit(xi, yi - 1)
                || is_lit(xi, yi + 1);
            if card {
                let at = (y * w + x) * 4;
                pixels[at..at + 4].copy_from_slice(&palette.halo_4);
            }
        }
    }
    // Pass 3: lit glyph pixels.
    for y in 0..h {
        for x in 0..w {
            if lit[y * w + x] {
                let at = (y * w + x) * 4;
                pixels[at..at + 4].copy_from_slice(&palette.text);
            }
        }
    }

    crate::texture::Texture::raw(
        src.width,
        src.height,
        std::sync::Arc::from(pixels.into_boxed_slice()),
    )
}

fn paint_background(canvas: &mut Canvas, panel: Rect, backgrounds: Option<&BackgroundTable>) {
    let tex = backgrounds
        .and_then(|t| t.get(&PANEL_BACKGROUND))
        .filter(|t| t.width > 0 && t.height > 0);
    let Some(tex) = tex else {
        fill_rect(canvas, panel, FALLBACK_PANEL);
        stroke_rect(canvas, panel, BORDER);
        return;
    };
    // Like the message box: the named background over the frame, no
    // invented ground or border — transparent texels keep the game.
    let px = tex.pixels();
    let (tw, th) = (tex.width as f64, tex.height as f64);
    let (x0, y0) = (panel.x as i64, panel.y as i64);
    let (x1, y1) = (x0 + panel.w as i64, y0 + panel.h as i64);
    for y in y0..y1 {
        let ty = (((y - y0) as f64 / panel.h.max(1.0)) * th) as i64;
        let ty = ty.clamp(0, tex.height as i64 - 1);
        let row = (ty as usize) * tex.width as usize * 4;
        for x in x0..x1 {
            let tx = (((x - x0) as f64 / panel.w.max(1.0)) * tw) as i64;
            let tx = tx.clamp(0, tex.width as i64 - 1);
            let at = row + tx as usize * 4;
            if at + 4 <= px.len() && px[at + 3] != 0 {
                canvas.set(x, y, [px[at], px[at + 1], px[at + 2], 255]);
            }
        }
    }
}

/// One `draw_box` prompt button at `r` with its centred caption.
fn paint_prompt_button(canvas: &mut Canvas, font: &Font, r: Rect, label: &str) {
    paint_prompt_button_tinted(canvas, font, r, label, BUTTON_FACE);
}

fn paint_prompt_button_tinted(
    canvas: &mut Canvas,
    font: &Font,
    r: Rect,
    label: &str,
    face: [u8; 4],
) {
    let (x0, y0) = (r.x as i64, r.y as i64);
    let (x1, y1) = (x0 + r.w as i64, y0 + r.h as i64);
    for y in y0..y1 {
        for x in x0..x1 {
            let edge = x < x0 + 2 || y < y0 + 2 || x + 2 >= x1 || y + 2 >= y1;
            canvas.set(x, y, if edge { BORDER } else { face });
        }
    }
    paint_centered(canvas, font, r, label, BLACK);
}

fn stroke_rect_thick(canvas: &mut Canvas, r: Rect, edge: [u8; 4], thick: i64) {
    let (x0, y0) = (r.x as i64, r.y as i64);
    let (x1, y1) = (x0 + r.w as i64, y0 + r.h as i64);
    for t in 0..thick {
        for x in x0..x1 {
            canvas.set(x, y0 + t, edge);
            canvas.set(x, y1 - 1 - t, edge);
        }
        for y in y0..y1 {
            canvas.set(x0 + t, y, edge);
            canvas.set(x1 - 1 - t, y, edge);
        }
    }
}

fn truncate_to_width(font: &Font, text: &str, max_w: f64) -> String {
    if crate::text::text_width(font, text) <= max_w {
        return text.to_string();
    }
    let ellipsis = "...";
    let mut out = String::new();
    for ch in text.chars() {
        let mut next = out.clone();
        next.push(ch);
        if crate::text::text_width(font, &format!("{next}{ellipsis}")) > max_w {
            break;
        }
        out.push(ch);
    }
    out.push_str(ellipsis);
    out
}

#[allow(clippy::too_many_arguments)]
fn paint_slot_picker(
    canvas: &mut Canvas,
    text_font: &Font,
    button_font: &Font,
    panel: Rect,
    flow: &SlotPickerFlow,
    slots: &[Option<gmrt::save::SaveSummary>; 3],
    active_slot: u8,
    status: &str,
    now_ms: u64,
) {
    let is_cloud = flow.is_cloud();
    let is_source_only = flow.is_source_only();
    let is_manage = matches!(flow, SlotPickerFlow::ManageLocal);
    let is_title = matches!(flow, SlotPickerFlow::TitleLoad);

    let title = match flow {
        SlotPickerFlow::TitleLoad => "Load Save Slot",
        SlotPickerFlow::ManageLocal => "Save Slots",
        SlotPickerFlow::ExportFile => "Export Save - Choose Local Slot",
        SlotPickerFlow::ExportCode => "Export Code - Choose Local Slot",
        SlotPickerFlow::ImportDest { .. } => "Import - Choose Destination Slot",
        SlotPickerFlow::CloudUploadLocal => "Cloud Upload - Local Slot",
        SlotPickerFlow::CloudUploadTarget { .. } => "Cloud Upload - Cloud Slot",
        SlotPickerFlow::CloudDownloadSource => "Cloud Download - Cloud Slot",
    };
    draw_text_at(
        canvas,
        text_font,
        title,
        panel.x + 28.0,
        panel.y + 18.0,
        BLACK,
    );

    let default_sub = match flow {
        SlotPickerFlow::TitleLoad => "Choose a slot to load or start a new game.".to_string(),
        SlotPickerFlow::ManageLocal => format!("Active autosave slot: Slot {}", active_slot + 1),
        SlotPickerFlow::ImportDest { source } => format!("Incoming: {source}"),
        SlotPickerFlow::CloudUploadLocal => "Step 1 of 2: Pick a local save to upload.".to_string(),
        SlotPickerFlow::CloudUploadTarget {
            local_slot,
            local_summary,
        } => format!("From Local Slot {}: {local_summary}", local_slot + 1),
        SlotPickerFlow::CloudDownloadSource => {
            "Google Drive - 3 independent cloud slots".to_string()
        }
        SlotPickerFlow::ExportFile | SlotPickerFlow::ExportCode => {
            "Pick an occupied local slot to export.".to_string()
        }
    };
    let sub = if status.is_empty() {
        default_sub.as_str()
    } else {
        status
    };
    let sub_line = truncate_to_width(text_font, sub, (panel.w - 56.0).max(40.0));
    draw_text_at(
        canvas,
        text_font,
        &sub_line,
        panel.x + 28.0,
        panel.y + 49.0,
        MUTED,
    );

    for (i, slot_sum) in slots.iter().enumerate() {
        let card = slot_card_rect(panel, i);
        let is_active = !is_cloud && i as u8 == active_slot;
        let fill = if is_cloud {
            CLOUD_CARD_FILL
        } else {
            LOCAL_CARD_FILL
        };
        let border = if is_active {
            ACTIVE_GOLD
        } else if is_cloud {
            CLOUD_BORDER
        } else {
            LOCAL_BORDER
        };
        fill_rect(canvas, card, fill);
        stroke_rect_thick(canvas, card, border, if is_active { 3 } else { 2 });

        let head = if is_cloud {
            format!("Cloud Slot {}", i + 1)
        } else if is_active {
            format!("Slot {} (Active)", i + 1)
        } else {
            format!("Slot {}", i + 1)
        };
        draw_text_at(canvas, text_font, &head, card.x + 12.0, card.y + 7.0, BLACK);

        let right_reserve = if is_manage { 166.0 } else { 116.0 };
        let text_w = (card.w - 12.0 - right_reserve).max(40.0);

        match slot_sum {
            Some(sum) => {
                let stats = truncate_to_width(text_font, &sum.short_stats(), text_w);
                draw_text_at(
                    canvas,
                    text_font,
                    &stats,
                    card.x + 12.0,
                    card.y + 24.0,
                    BLACK,
                );
                let age = format!("Saved {}", save_age_text(sum.saved_at_ms, now_ms));
                draw_text_at(
                    canvas,
                    text_font,
                    &truncate_to_width(text_font, &age, text_w),
                    card.x + 12.0,
                    card.y + 41.0,
                    MUTED,
                );
            }
            None => {
                let empty_label = if is_cloud {
                    "Empty cloud slot"
                } else {
                    "Empty slot"
                };
                draw_text_at(
                    canvas,
                    text_font,
                    empty_label,
                    card.x + 12.0,
                    card.y + 24.0,
                    MUTED,
                );
                if is_source_only {
                    let hint = if matches!(flow, SlotPickerFlow::CloudDownloadSource) {
                        "(no cloud save)"
                    } else {
                        "(no save to select)"
                    };
                    draw_text_at(canvas, text_font, hint, card.x + 12.0, card.y + 41.0, MUTED);
                }
            }
        }

        if is_manage {
            let (save_r, second_r) = slot_card_dual_buttons(card);
            paint_prompt_button_tinted(canvas, button_font, save_r, "Save", BUTTON_FACE);
            let label = if slot_sum.is_some() { "Load" } else { "New" };
            paint_prompt_button_tinted(canvas, button_font, second_r, label, BUTTON_GREEN);
        } else if !(is_source_only && slot_sum.is_none()) {
            let btn_r = slot_card_primary_button(card);
            let (label, tint) = match (flow, slot_sum.is_some()) {
                (SlotPickerFlow::TitleLoad, true) => ("Load", BUTTON_GREEN),
                (SlotPickerFlow::TitleLoad, false) => ("New Game", BUTTON_GREEN),
                (SlotPickerFlow::ExportFile | SlotPickerFlow::ExportCode, true) => {
                    ("Export", BUTTON_GREEN)
                }
                (SlotPickerFlow::ImportDest { .. }, true) => ("Use slot", BUTTON_GREEN),
                (SlotPickerFlow::ImportDest { .. }, false) => ("Import here", BUTTON_GREEN),
                (SlotPickerFlow::CloudUploadLocal, true) => ("Back up", BUTTON_GREEN),
                (SlotPickerFlow::CloudUploadTarget { .. }, true) => ("Overwrite", BUTTON_ORANGE),
                (SlotPickerFlow::CloudUploadTarget { .. }, false) => ("Upload here", BUTTON_GREEN),
                (SlotPickerFlow::CloudDownloadSource, true) => ("Download", BUTTON_GREEN),
                _ => ("Select", BUTTON_FACE),
            };
            paint_prompt_button_tinted(canvas, button_font, btn_r, label, tint);
        }
    }

    if is_title {
        paint_prompt_button(
            canvas,
            button_font,
            subview_button_rect(panel, 0, 2),
            "Settings / Cloud",
        );
        paint_prompt_button(
            canvas,
            button_font,
            subview_button_rect(panel, 1, 2),
            "Cancel",
        );
    } else {
        let back_label = if matches!(flow, SlotPickerFlow::ImportDest { .. }) {
            "Cancel"
        } else {
            "Back"
        };
        paint_prompt_button(
            canvas,
            button_font,
            subview_button_rect(panel, 0, 1),
            back_label,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_compare(
    canvas: &mut Canvas,
    text_font: &Font,
    button_font: &Font,
    panel: Rect,
    slot: u8,
    source: &str,
    current: &gmrt::save::SaveSummary,
    incoming: &gmrt::save::SaveSummary,
    now_ms: u64,
) {
    draw_text_at(
        canvas,
        text_font,
        "Choose a Save",
        panel.x + 28.0,
        panel.y + 18.0,
        BLACK,
    );
    let sub = format!(
        "Slot {} already has a save. Choose which to keep:",
        slot + 1
    );
    draw_text_at(
        canvas,
        text_font,
        &truncate_to_width(text_font, &sub, (panel.w - 56.0).max(40.0)),
        panel.x + 28.0,
        panel.y + 49.0,
        MUTED,
    );

    let newer = latest_side(current.saved_at_ms, incoming.saved_at_ms);
    let titles = [
        format!("This Device / Slot {}", slot + 1),
        source.to_string(),
    ];
    let saves = [current, incoming];
    let btn_labels = ["Keep Current", "Use Incoming"];

    for i in 0..2 {
        let card = compare_card_rect(panel, i);
        let s = saves[i];
        let is_newer = newer == Some(i);
        fill_rect(canvas, card, LOCAL_CARD_FILL);
        stroke_rect_thick(
            canvas,
            card,
            if is_newer { ACTIVE_GOLD } else { LOCAL_BORDER },
            if is_newer { 3 } else { 2 },
        );

        let max_inner = (card.w - 20.0).max(40.0);
        draw_text_at(
            canvas,
            text_font,
            &truncate_to_width(text_font, &titles[i], max_inner),
            card.x + 10.0,
            card.y + 10.0,
            BLACK,
        );

        // Date bar (matches HunterStory compare card styling).
        let bar = Rect {
            x: card.x + 8.0,
            y: card.y + 30.0,
            w: (card.w - 16.0).max(24.0),
            h: 20.0,
        };
        fill_rect(canvas, bar, DATE_BAR_NAVY);
        let age = save_age_text(s.saved_at_ms, now_ms);
        let age_line = format!("Saved {age}");
        draw_text_at(
            canvas,
            text_font,
            &truncate_to_width(text_font, &age_line, bar.w - 12.0),
            bar.x + 6.0,
            bar.y + 4.0,
            WHITE,
        );

        let date = save_date_text(s.saved_at_ms);
        if age != date {
            draw_text_at(
                canvas,
                text_font,
                &truncate_to_width(text_font, &date, max_inner),
                card.x + 10.0,
                card.y + 56.0,
                MUTED,
            );
        }

        let name_line = format!("{} ({})", s.name, s.job);
        draw_text_at(
            canvas,
            text_font,
            &truncate_to_width(text_font, &name_line, max_inner),
            card.x + 10.0,
            card.y + 80.0,
            BLACK,
        );
        let stats_line = format!("Lv.{} - {} mesos", s.level, s.mesos);
        draw_text_at(
            canvas,
            text_font,
            &truncate_to_width(text_font, &stats_line, max_inner),
            card.x + 10.0,
            card.y + 98.0,
            BLACK,
        );
        let exp_line = format!("{} EXP", s.exp);
        draw_text_at(
            canvas,
            text_font,
            &truncate_to_width(text_font, &exp_line, max_inner),
            card.x + 10.0,
            card.y + 116.0,
            MUTED,
        );

        if is_newer {
            let badge = Rect {
                x: card.x + card.w - 98.0,
                y: card.y + 136.0,
                w: 90.0,
                h: 18.0,
            };
            fill_rect(canvas, badge, ACTIVE_GOLD);
            paint_centered(canvas, text_font, badge, "Latest Save", LATEST_TEXT);
        }

        let btn_r = compare_use_button(card);
        paint_prompt_button_tinted(canvas, button_font, btn_r, btn_labels[i], BUTTON_GREEN);
    }
}

fn paint_status_lines(canvas: &mut Canvas, font: &Font, panel: Rect, box_r: Rect, status: &str) {
    if status.is_empty() {
        return;
    }
    let line_h = crate::text::line_height(font).max(12.0) + 2.0;
    let max_w = (panel.w - 2.0 * TEXT_PAD_X).max(24.0);
    let y0 = box_r.y + box_r.h + 6.0;
    for (i, line) in wrap_words_with_char_break(font, status, max_w)
        .iter()
        .take(2)
        .enumerate()
    {
        draw_text_at(
            canvas,
            font,
            line,
            panel.x + TEXT_PAD_X,
            y0 + i as f64 * line_h,
            BLACK,
        );
    }
}

/// Break text strictly by character width (respecting `\n`, stripping `\r`)
/// for unbroken transfer codes.
fn wrap_chars(font: &Font, text: &str, max_width: f64) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let para = para.trim_end_matches('\r');
        if para.is_empty() {
            out.push(String::new());
            continue;
        }
        let mut line = String::new();
        for ch in para.chars() {
            let mut next = line.clone();
            next.push(ch);
            if !line.is_empty() && crate::text::text_width(font, &next) > max_width {
                out.push(std::mem::take(&mut line));
            }
            line.push(ch);
        }
        if !line.is_empty() {
            out.push(line);
        }
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

/// Word-wrap respecting `\n`, falling back to character breaks for single
/// tokens wider than `max_width` (e.g. long filenames or URLs).
fn wrap_words_with_char_break(font: &Font, text: &str, max_width: f64) -> Vec<String> {
    let mut out = Vec::new();
    for para in text.split('\n') {
        let para = para.trim_end_matches('\r');
        if para.is_empty() {
            out.push(String::new());
            continue;
        }
        let mut line = String::new();
        for word in para.split(' ') {
            if word.is_empty() {
                continue;
            }
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if crate::text::text_width(font, &candidate) <= max_width {
                line = candidate;
            } else {
                if !line.is_empty() {
                    out.push(std::mem::take(&mut line));
                }
                if crate::text::text_width(font, word) <= max_width {
                    line = word.to_string();
                } else {
                    let mut chunks = wrap_chars(font, word, max_width);
                    if let Some(last) = chunks.pop() {
                        out.extend(chunks);
                        line = last;
                    }
                }
            }
        }
        if !line.is_empty() {
            out.push(line);
        }
    }
    if out.is_empty() {
        out.push(String::new());
    }
    out
}

fn fill_rect(canvas: &mut Canvas, r: Rect, fill: [u8; 4]) {
    let (x0, y0) = (r.x as i64, r.y as i64);
    let (x1, y1) = (x0 + r.w as i64, y0 + r.h as i64);
    for y in y0..y1 {
        for x in x0..x1 {
            canvas.set(x, y, fill);
        }
    }
}

fn stroke_rect(canvas: &mut Canvas, r: Rect, edge: [u8; 4]) {
    let (x0, y0) = (r.x as i64, r.y as i64);
    let (x1, y1) = (x0 + r.w as i64 - 1, y0 + r.h as i64 - 1);
    for x in x0..=x1 {
        canvas.set(x, y0, edge);
        canvas.set(x, y1, edge);
    }
    for y in y0..=y1 {
        canvas.set(x0, y, edge);
        canvas.set(x1, y, edge);
    }
}

fn draw_text_at(canvas: &mut Canvas, font: &Font, text: &str, x: f64, y: f64, colour: [u8; 4]) {
    // Compensate for the first glyph's GDI left bearing so stacked Settings
    // rows line up at the exact same visual left edge regardless of whether a
    // row starts with 'S' (+1), 'A' (0), or 'j' (-1).
    let lead_shift = text
        .bytes()
        .next()
        .filter(|&b| (b as u32) >= font.first_char && (b as u32) <= font.last_char)
        .map(|b| crate::text::Table::of(font, crate::text::Table::Bearing, b) as i32 as f64)
        .unwrap_or(0.0);
    crate::text::draw_text(canvas, font, text, x - lead_shift, y, colour);
}

fn paint_centered(canvas: &mut Canvas, font: &Font, r: Rect, text: &str, colour: [u8; 4]) {
    let tw = crate::text::text_width(font, text);
    let th = crate::text::line_height(font);
    let x = r.x + ((r.w - tw) / 2.0).max(0.0);
    let y = r.y + ((r.h - th) / 2.0).max(0.0);
    crate::text::draw_text(canvas, font, text, x, y, colour);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn test_font() -> Font {
        Font {
            name: "test".into(),
            face: "test".into(),
            size: 12,
            bold: 0,
            italic: 0,
            first_char: 32,
            last_char: 32,
            tables: vec![vec![0; 256]; 6],
            atlas: gmdata::sprite::Bitmap::raw(1, 1, std::sync::Arc::from([0u8].as_slice())),
        }
    }
    #[test]
    fn disabled_or_closed_paints_nothing() {
        let font = test_font();
        let mut canvas = Canvas::new(640, 480);
        paint_settings(&mut canvas, &font, &font, &Settings::new(false, "1x"), None);
        assert!(canvas.pixels.iter().all(|&b| b == 0), "disabled: untouched");
        paint_settings(&mut canvas, &font, &font, &Settings::new(true, "1x"), None);
        assert!(
            canvas.pixels.iter().all(|&b| b == 0),
            "closed: untouched (no floating button)"
        );
        let mut s = Settings::new(true, "Dynamic");
        s.open();
        paint_settings(&mut canvas, &font, &font, &s, None);
        assert!(canvas.pixels.iter().any(|&b| b != 0), "open: panel painted");
    }

    #[test]
    fn open_panel_has_load_ground_and_border() {
        let font = test_font();
        let mut canvas = Canvas::new(640, 480);
        let mut s = Settings::new(true, "Dynamic");
        s.open();
        paint_settings(&mut canvas, &font, &font, &s, None);
        let p = panel_rect_for(&s.view, 640.0, 480.0);
        assert_eq!((p.w, p.h), (356.0, 324.0));
        let corner = canvas.get(p.x as i64, p.y as i64);
        assert_eq!(corner, BORDER, "panel border is the form edge");
        let inside = canvas.get(p.x as i64 + 30, p.y as i64 + 30);
        assert_eq!(
            inside, FALLBACK_PANEL,
            "fallback ground matches the form fill"
        );
    }

    #[test]
    fn pick_font_prefers_face_and_bold() {
        use std::collections::BTreeMap;
        use std::sync::Arc;
        let mut regular = test_font();
        regular.face = "Arial".into();
        regular.size = 12;
        let mut bold = test_font();
        bold.face = "Arial".into();
        bold.size = 14;
        bold.bold = 1;
        let mut small = test_font();
        small.face = "Arial".into();
        small.size = 10;
        let fonts: BTreeMap<i32, Arc<Font>> = BTreeMap::from([
            (0, Arc::new(regular)),
            (2, Arc::new(bold)),
            (3, Arc::new(small)),
        ]);
        // Arial 10 regular (the Load prompt's record) -> slot 3.
        let got = pick_font(&fonts, "Arial", 10, false).unwrap();
        assert_eq!(got.size, 10);
        // Arial bold -> slot 2.
        let got = pick_font(&fonts, "Arial", 14, true).unwrap();
        assert_eq!(got.bold, 1);
    }

    fn make_synthetic_menu_button(
        w: u32,
        h: u32,
        pill: [u8; 4],
        dirty: [u8; 4],
        gloss: [u8; 4],
        dither: [u8; 4],
    ) -> crate::texture::Texture {
        let mut px = vec![0u8; (w * h * 4) as usize];
        let set = |px: &mut [u8], x: u32, y: u32, c: [u8; 4]| {
            let at = ((y * w + x) * 4) as usize;
            px[at..at + 4].copy_from_slice(&c);
        };
        for y in 0..h {
            // Distinct per-row gradient so any flat-fill regression fails.
            let row_bg = [
                200u8.wrapping_sub(y as u8 * 3),
                120 + y as u8 * 4,
                y as u8 * 2,
                255,
            ];
            for x in 0..w {
                set(&mut px, x, y, row_bg);
            }
        }
        if h > 2 {
            for x in 0..w {
                set(&mut px, x, 2, gloss);
            }
        }
        if h > 20 {
            for x in 0..w {
                set(&mut px, x, 20, dither);
            }
        }
        // Left vertical pill at x=4..=8, y=9..=17.
        for y in 9..=17.min(h.saturating_sub(1)) {
            for x in 4..=8.min(w.saturating_sub(1)) {
                set(&mut px, x, y, pill);
            }
        }
        // Simulated baked "KEY CONFIG" pixels inside x=12..=58, y=9..=18.
        for y in 9..=18.min(h.saturating_sub(1)) {
            for x in 12..=58.min(w.saturating_sub(1)) {
                set(&mut px, x, y, dirty);
            }
        }
        crate::texture::Texture::raw(w, h, std::sync::Arc::from(px.into_boxed_slice()))
    }

    fn px_at(tex: &crate::texture::Texture, x: u32, y: u32) -> [u8; 4] {
        let px = tex.pixels();
        let at = ((y * tex.width + x) * 4) as usize;
        [px[at], px[at + 1], px[at + 2], px[at + 3]]
    }

    #[test]
    fn menu_entry_art_preserves_pill_gradient_and_draws_pixel_settings() {
        use gmrt::settings as st;
        let dirty = [1, 2, 3, 255];
        let gloss = [250, 240, 230, 255];
        let dither = [10, 20, 30, 255];
        let sky_pill = [255, 200, 150, 255];
        let white_pill = [255, 255, 255, 255];

        let mut table = SpriteTable::new();
        table.insert(
            st::MENU_ENTRY_SPRITE_NORMAL,
            vec![make_synthetic_menu_button(
                83, 27, sky_pill, dirty, gloss, dither,
            )],
        );
        table.insert(
            st::MENU_ENTRY_SPRITE_HOVER,
            vec![make_synthetic_menu_button(
                83, 27, white_pill, dirty, gloss, dither,
            )],
        );
        table.insert(
            st::MENU_ENTRY_SPRITE_PRESSED,
            vec![make_synthetic_menu_button(
                83, 27, sky_pill, dirty, gloss, dither,
            )],
        );

        install_menu_entry_art(&mut table);

        let expected = [
            (st::MENU_ENTRY_ART_NORMAL, sky_pill),
            (st::MENU_ENTRY_ART_HOVER, white_pill),
            (st::MENU_ENTRY_ART_PRESSED, sky_pill),
        ];
        for (custom_id, expected_pill) in expected {
            let tex = table
                .get(&custom_id)
                .and_then(|f| f.first())
                .expect("custom art installed");
            assert_eq!((tex.width, tex.height), (83, 27));
            assert_eq!(px_at(tex, 6, 13), expected_pill, "left pill preserved");
            assert_eq!(px_at(tex, 30, 2), gloss, "top gloss preserved");
            assert_eq!(px_at(tex, 30, 20), dither, "y=20 dither row preserved");

            // Erased area past "SETTINGS" matches reference gradient column x=70 per row.
            for y in 8..=19 {
                let want_bg = px_at(tex, 70, y);
                assert_eq!(
                    px_at(tex, 55, y),
                    want_bg,
                    "row {y} gradient preserved without dirty residue"
                );
            }

            let pal = menu_button_palette(custom_id);
            assert_eq!(px_at(tex, 13, 10), pal.text, "'S' lit pixel colour");
            assert_eq!(px_at(tex, 13, 9), pal.halo_4, "4-connected halo colour");
            assert_eq!(px_at(tex, 12, 9), pal.halo_diag, "diagonal halo colour");
        }
    }

    #[test]
    fn menu_entry_art_noop_when_missing_and_clones_small_textures() {
        use gmrt::settings as st;
        let mut empty = SpriteTable::new();
        install_menu_entry_art(&mut empty);
        assert!(empty.get(&st::MENU_ENTRY_ART_NORMAL).is_none());

        let small = make_synthetic_menu_button(
            40,
            20,
            [255, 255, 255, 255],
            [9, 9, 9, 255],
            [8, 8, 8, 255],
            [7, 7, 7, 255],
        );
        let mut table = SpriteTable::new();
        table.insert(st::MENU_ENTRY_SPRITE_NORMAL, vec![small.clone()]);
        install_menu_entry_art(&mut table);
        let out = table
            .get(&st::MENU_ENTRY_ART_NORMAL)
            .and_then(|f| f.first())
            .expect("small texture cloned");
        assert_eq!((out.width, out.height), (40, 20));
        assert_eq!(out.pixels(), small.pixels());
    }

    #[test]
    fn subviews_paint_cleanly_for_copy_paste_and_notice() {
        let font = test_font();
        let p = panel_rect_for(&SettingsView::Main, 640.0, 480.0);
        let box_r = subview_box_rect(p);

        // CopyCode with a very long string (truncation branch).
        let mut canvas = Canvas::new(640, 480);
        let mut s = Settings::new(true, "Dynamic");
        s.show_copy_code("A".repeat(2000), "Copied to clipboard!");
        paint_settings(&mut canvas, &font, &font, &s, None);
        assert_eq!(
            canvas.get(box_r.x as i64 + 1, box_r.y as i64 + 1),
            WHITE,
            "CopyCode paints white box interior"
        );
        let cb = subview_button_rect(p, 0, 2);
        assert_eq!(canvas.get(cb.x as i64, cb.y as i64), BORDER);

        // PasteCode empty + populated (tail branch).
        for input in ["", &"B".repeat(2000)] {
            let mut canvas = Canvas::new(640, 480);
            s.show_paste_code(input, "Press Ctrl+V / Cmd+V");
            paint_settings(&mut canvas, &font, &font, &s, None);
            assert_eq!(canvas.get(box_r.x as i64 + 1, box_r.y as i64 + 1), WHITE);
            let pb = subview_button_rect(p, 2, 3);
            assert_eq!(canvas.get(pb.x as i64, pb.y as i64), BORDER);
        }

        // Notice busy & non-busy.
        for busy in [true, false] {
            let mut canvas = Canvas::new(640, 480);
            s.show_notice(
                "Cloud upload",
                "Uploading save to Google Drive...\nPlease wait for sign-in.",
                busy,
            );
            paint_settings(&mut canvas, &font, &font, &s, None);
            let nb = subview_button_rect(p, 0, 1);
            assert_eq!(canvas.get(nb.x as i64, nb.y as i64), BORDER);
        }
    }

    #[test]
    fn slot_picker_and_compare_views_paint_cleanly() {
        let font = test_font();
        let mut s = Settings::new(true, "Dynamic");
        let cur = gmrt::save::SaveSummary {
            name: "LocalHero".into(),
            level: 15,
            mesos: 1200,
            job: "Brigand".into(),
            exp: 400,
            room: 1,
            saved_at_ms: 1_000_000,
        };
        let inc = gmrt::save::SaveSummary {
            name: "CloudHero".into(),
            level: 30,
            mesos: 9000,
            job: "Hero".into(),
            exp: 5000,
            room: 2,
            saved_at_ms: 2_000_000,
        };
        for flow in [
            SlotPickerFlow::TitleLoad,
            SlotPickerFlow::ManageLocal,
            SlotPickerFlow::CloudUploadTarget {
                local_slot: 0,
                local_summary: "LocalHero - Lv.15".into(),
            },
            SlotPickerFlow::CloudDownloadSource,
        ] {
            let is_cloud = flow.is_cloud();
            let mut canvas = Canvas::new(640, 480);
            s.show_slot_picker(
                flow,
                [Some(cur.clone()), None, Some(inc.clone())],
                0,
                "",
                3_000_000,
            );
            paint_settings(&mut canvas, &font, &font, &s, None);
            let sp = panel_rect_for(&s.view, 640.0, 480.0);
            let c0 = slot_card_rect(sp, 0);
            let want_fill = if is_cloud {
                CLOUD_CARD_FILL
            } else {
                LOCAL_CARD_FILL
            };
            assert_eq!(canvas.get(c0.x as i64 + 6, c0.y as i64 + 6), want_fill);
        }

        let mut canvas = Canvas::new(640, 480);
        s.show_compare(0, "CLOUD SLOT 1", cur, inc, 3_000_000);
        paint_settings(&mut canvas, &font, &font, &s, None);
        let cp = panel_rect_for(&s.view, 640.0, 480.0);
        let right = compare_card_rect(cp, 1);
        assert_eq!(
            canvas.get(right.x as i64, right.y as i64),
            ACTIVE_GOLD,
            "newer side gets gold border"
        );
    }
}
