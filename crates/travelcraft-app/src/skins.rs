//! Multi-skin theming adapter over `craft_biz_ui::skins` for TravelCraft.
//!
//! All UI colors flow from `craft_biz_ui::skins::SkinPalette` with zero
//! hardcoded UI `Color32::from_rgb(...)` values.

use std::cell::RefCell;

pub use craft_biz_ui::skins::{
    paint_backdrop, skin_card, skin_settings_card, skin_toolbar_controls, status_led,
    BackdropStyle, CardDecorStyle, SkinId, SkinPalette as BizSkinPalette, SkinState,
    FROZEN_BACKDROP_TIME,
};
use eframe::egui::{self, Color32};

/// Compatibility palette derived directly from `craft_biz_ui::skins::SkinPalette`.
#[derive(Debug, Clone, Copy)]
pub struct SkinPalette {
    pub dark: bool,
    pub window_bg: Color32,
    pub panel_bg: Color32,
    pub card_bg: Color32,
    pub input_bg: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub danger: Color32,
    pub border: Color32,
    pub sel_bg: Color32,
    pub sel_fg: Color32,
}

thread_local! {
    static ACTIVE_BIZ_PALETTE: RefCell<Option<BizSkinPalette>> = const { RefCell::new(None) };
}

/// Set the frame-active `craft_biz_ui::skins::SkinPalette` so child views calling
/// `palette_from_ui` or `card` stay synchronized with the active skin.
pub fn set_active_palette(p: BizSkinPalette) {
    ACTIVE_BIZ_PALETTE.with(|cell| {
        *cell.borrow_mut() = Some(p);
    });
}

/// Return the frame-active `craft_biz_ui::skins::SkinPalette` (falling back to the default skin).
#[must_use]
pub fn active_biz_palette() -> BizSkinPalette {
    ACTIVE_BIZ_PALETTE
        .with(|cell| *cell.borrow())
        .unwrap_or_else(|| SkinState::default().palette())
}

/// Derive a `SkinPalette` directly from `craft_biz_ui::skins::SkinPalette`.
#[must_use]
pub fn palette_from_skin(p: &BizSkinPalette) -> SkinPalette {
    SkinPalette {
        dark: !p.is_light,
        window_bg: p.canvas,
        panel_bg: p.chassis,
        card_bg: p.card_fill,
        input_bg: p.canvas,
        text: p.text_primary,
        muted: p.text_secondary,
        accent: p.accent_a,
        ok: p.accent_ok,
        warn: p.accent_warn,
        danger: p.accent_warn,
        border: p.card_border,
        sel_bg: p.accent_a,
        sel_fg: p.canvas,
    }
}

/// Derive a `SkinPalette` from the frame-active `craft_biz_ui::skins::SkinPalette`
/// (or from `egui::Visuals` if called in an isolated unit test).
#[must_use]
pub fn palette_from_ui(ui: &egui::Ui) -> SkinPalette {
    if let Some(biz) = ACTIVE_BIZ_PALETTE.with(|cell| *cell.borrow()) {
        return palette_from_skin(&biz);
    }
    let v = ui.visuals();
    SkinPalette {
        dark: v.dark_mode,
        window_bg: v.window_fill(),
        panel_bg: v.panel_fill,
        card_bg: v.faint_bg_color,
        input_bg: v.extreme_bg_color,
        text: v.text_color(),
        muted: v.weak_text_color(),
        accent: v.hyperlink_color,
        ok: v.hyperlink_color,
        warn: v.warn_fg_color,
        danger: v.error_fg_color,
        border: v.widgets.noninteractive.bg_stroke.color,
        sel_bg: v.selection.bg_fill,
        sel_fg: v.selection.stroke.color,
    }
}

/// Render a themed card using `craft_biz_ui::skins::skin_card` with the frame-active palette.
pub fn card(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    let biz = active_biz_palette();
    skin_card(ui, &biz, add_contents);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_from_skin_covers_all_craft_biz_skins() {
        for &id in SkinId::ALL {
            let biz = id.palette(CardDecorStyle::Minimal);
            let pal = palette_from_skin(&biz);
            assert_eq!(pal.dark, !biz.is_light);
            assert_eq!(pal.accent, biz.accent_a);
            assert_eq!(pal.ok, biz.accent_ok);
        }
    }
}
