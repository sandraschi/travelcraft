//! Multi-skin theming system for TravelCraft (matching the devcraft / Craft App
//! skin model).
//!
//! Every view draws strictly from `SkinPalette` (zero hardcoded dark/light RGBs)
//! and unit tests enforce >= 4.5:1 WCAG contrast for text on window and card
//! surfaces across all 11 skins.

use eframe::egui::{self, Color32, Stroke};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Skin {
    #[default]
    Obsidian,
    Daylight,
    Starship,
    Battle,
    Parchment,
    Forest,
    Nord,
    SolarizedDark,
    SolarizedLight,
    RosePine,
    HighContrast,
}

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

impl Skin {
    pub const ALL: &'static [Skin] = &[
        Skin::Obsidian,
        Skin::Daylight,
        Skin::Starship,
        Skin::Battle,
        Skin::Parchment,
        Skin::Forest,
        Skin::Nord,
        Skin::SolarizedDark,
        Skin::SolarizedLight,
        Skin::RosePine,
        Skin::HighContrast,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Skin::Obsidian => "obsidian",
            Skin::Daylight => "daylight",
            Skin::Starship => "starship",
            Skin::Battle => "battle",
            Skin::Parchment => "parchment",
            Skin::Forest => "forest",
            Skin::Nord => "nord",
            Skin::SolarizedDark => "solarized_dark",
            Skin::SolarizedLight => "solarized_light",
            Skin::RosePine => "rose_pine",
            Skin::HighContrast => "high_contrast",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Skin::Obsidian => "Obsidian (Dark)",
            Skin::Daylight => "Daylight (Light)",
            Skin::Starship => "Starship (LCARS Dark)",
            Skin::Battle => "Battle (Tactical Dark)",
            Skin::Parchment => "Parchment (Atlas Light)",
            Skin::Forest => "Forest (Alpine Dark)",
            Skin::Nord => "Nord (Arctic Dark)",
            Skin::SolarizedDark => "Solarized Dark",
            Skin::SolarizedLight => "Solarized Light",
            Skin::RosePine => "Rose Pine (Dark)",
            Skin::HighContrast => "High Contrast (Ink)",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "light" | "daylight" => Skin::Daylight,
            "starship" => Skin::Starship,
            "battle" => Skin::Battle,
            "parchment" => Skin::Parchment,
            "forest" => Skin::Forest,
            "nord" => Skin::Nord,
            "solarized_dark" => Skin::SolarizedDark,
            "solarized_light" => Skin::SolarizedLight,
            "rose_pine" => Skin::RosePine,
            "high_contrast" => Skin::HighContrast,
            _ => Skin::Obsidian,
        }
    }

    pub fn is_dark(self) -> bool {
        self.palette().dark
    }

    pub fn palette(self) -> SkinPalette {
        match self {
            Skin::Obsidian => SkinPalette {
                dark: true,
                window_bg: Color32::from_rgb(10, 14, 24),
                panel_bg: Color32::from_rgb(13, 19, 32),
                card_bg: Color32::from_rgb(20, 28, 46),
                input_bg: Color32::from_rgb(7, 10, 18),
                text: Color32::from_rgb(245, 248, 255),
                muted: Color32::from_rgb(184, 206, 236),
                accent: Color32::from_rgb(255, 205, 105),
                ok: Color32::from_rgb(110, 235, 190),
                warn: Color32::from_rgb(255, 186, 82),
                danger: Color32::from_rgb(255, 132, 132),
                border: Color32::from_rgb(76, 108, 156),
                sel_bg: Color32::from_rgb(245, 194, 86),
                sel_fg: Color32::from_rgb(10, 14, 24),
            },
            Skin::Daylight => SkinPalette {
                dark: false,
                window_bg: Color32::from_rgb(248, 250, 252),
                panel_bg: Color32::from_rgb(241, 245, 249),
                card_bg: Color32::from_rgb(255, 255, 255),
                input_bg: Color32::from_rgb(255, 255, 255),
                text: Color32::from_rgb(15, 23, 42),
                muted: Color32::from_rgb(64, 78, 100),
                accent: Color32::from_rgb(148, 76, 0),
                ok: Color32::from_rgb(12, 110, 68),
                warn: Color32::from_rgb(148, 76, 0),
                danger: Color32::from_rgb(176, 28, 28),
                border: Color32::from_rgb(148, 163, 184),
                sel_bg: Color32::from_rgb(24, 56, 118),
                sel_fg: Color32::from_rgb(255, 255, 255),
            },
            Skin::Starship => SkinPalette {
                dark: true,
                window_bg: Color32::from_rgb(8, 10, 18),
                panel_bg: Color32::from_rgb(14, 17, 28),
                card_bg: Color32::from_rgb(22, 26, 42),
                input_bg: Color32::from_rgb(6, 8, 14),
                text: Color32::from_rgb(248, 246, 255),
                muted: Color32::from_rgb(198, 192, 236),
                accent: Color32::from_rgb(255, 178, 86),
                ok: Color32::from_rgb(124, 224, 255),
                warn: Color32::from_rgb(255, 178, 86),
                danger: Color32::from_rgb(255, 122, 142),
                border: Color32::from_rgb(122, 108, 188),
                sel_bg: Color32::from_rgb(255, 178, 86),
                sel_fg: Color32::from_rgb(10, 10, 18),
            },
            Skin::Battle => SkinPalette {
                dark: true,
                window_bg: Color32::from_rgb(14, 12, 12),
                panel_bg: Color32::from_rgb(20, 17, 17),
                card_bg: Color32::from_rgb(30, 24, 24),
                input_bg: Color32::from_rgb(10, 8, 8),
                text: Color32::from_rgb(252, 244, 238),
                muted: Color32::from_rgb(212, 188, 176),
                accent: Color32::from_rgb(255, 166, 76),
                ok: Color32::from_rgb(132, 230, 148),
                warn: Color32::from_rgb(255, 190, 84),
                danger: Color32::from_rgb(255, 118, 118),
                border: Color32::from_rgb(140, 74, 62),
                sel_bg: Color32::from_rgb(255, 166, 76),
                sel_fg: Color32::from_rgb(16, 12, 12),
            },
            Skin::Parchment => SkinPalette {
                dark: false,
                window_bg: Color32::from_rgb(245, 238, 224),
                panel_bg: Color32::from_rgb(237, 228, 210),
                card_bg: Color32::from_rgb(252, 248, 238),
                input_bg: Color32::from_rgb(255, 252, 244),
                text: Color32::from_rgb(32, 24, 16),
                muted: Color32::from_rgb(84, 68, 50),
                accent: Color32::from_rgb(132, 58, 12),
                ok: Color32::from_rgb(22, 102, 58),
                warn: Color32::from_rgb(138, 68, 8),
                danger: Color32::from_rgb(162, 26, 26),
                border: Color32::from_rgb(166, 146, 116),
                sel_bg: Color32::from_rgb(92, 46, 16),
                sel_fg: Color32::from_rgb(255, 250, 240),
            },
            Skin::Forest => SkinPalette {
                dark: true,
                window_bg: Color32::from_rgb(11, 20, 16),
                panel_bg: Color32::from_rgb(15, 27, 21),
                card_bg: Color32::from_rgb(22, 38, 30),
                input_bg: Color32::from_rgb(8, 14, 11),
                text: Color32::from_rgb(240, 252, 244),
                muted: Color32::from_rgb(180, 214, 192),
                accent: Color32::from_rgb(240, 206, 106),
                ok: Color32::from_rgb(118, 236, 168),
                warn: Color32::from_rgb(246, 194, 92),
                danger: Color32::from_rgb(255, 136, 136),
                border: Color32::from_rgb(68, 118, 88),
                sel_bg: Color32::from_rgb(240, 206, 106),
                sel_fg: Color32::from_rgb(11, 20, 16),
            },
            Skin::Nord => SkinPalette {
                dark: true,
                window_bg: Color32::from_rgb(36, 42, 54),
                panel_bg: Color32::from_rgb(42, 49, 64),
                card_bg: Color32::from_rgb(50, 58, 74),
                input_bg: Color32::from_rgb(28, 33, 43),
                text: Color32::from_rgb(236, 239, 244),
                muted: Color32::from_rgb(198, 208, 224),
                accent: Color32::from_rgb(136, 192, 208),
                ok: Color32::from_rgb(163, 190, 140),
                warn: Color32::from_rgb(235, 203, 139),
                danger: Color32::from_rgb(236, 132, 142),
                border: Color32::from_rgb(94, 112, 142),
                sel_bg: Color32::from_rgb(136, 192, 208),
                sel_fg: Color32::from_rgb(28, 33, 43),
            },
            Skin::SolarizedDark => SkinPalette {
                dark: true,
                window_bg: Color32::from_rgb(0, 36, 46),
                panel_bg: Color32::from_rgb(4, 45, 56),
                card_bg: Color32::from_rgb(9, 56, 69),
                input_bg: Color32::from_rgb(0, 28, 36),
                text: Color32::from_rgb(238, 242, 232),
                muted: Color32::from_rgb(176, 198, 202),
                accent: Color32::from_rgb(230, 180, 62),
                ok: Color32::from_rgb(142, 212, 118),
                warn: Color32::from_rgb(238, 162, 74),
                danger: Color32::from_rgb(244, 124, 118),
                border: Color32::from_rgb(76, 126, 138),
                sel_bg: Color32::from_rgb(230, 180, 62),
                sel_fg: Color32::from_rgb(0, 32, 42),
            },
            Skin::SolarizedLight => SkinPalette {
                dark: false,
                window_bg: Color32::from_rgb(253, 246, 227),
                panel_bg: Color32::from_rgb(245, 238, 218),
                card_bg: Color32::from_rgb(255, 251, 240),
                input_bg: Color32::from_rgb(255, 253, 245),
                text: Color32::from_rgb(14, 42, 52),
                muted: Color32::from_rgb(62, 88, 96),
                accent: Color32::from_rgb(142, 72, 0),
                ok: Color32::from_rgb(38, 104, 24),
                warn: Color32::from_rgb(146, 68, 0),
                danger: Color32::from_rgb(174, 30, 28),
                border: Color32::from_rgb(164, 156, 134),
                sel_bg: Color32::from_rgb(18, 76, 108),
                sel_fg: Color32::from_rgb(253, 246, 227),
            },
            Skin::RosePine => SkinPalette {
                dark: true,
                window_bg: Color32::from_rgb(25, 23, 36),
                panel_bg: Color32::from_rgb(31, 29, 46),
                card_bg: Color32::from_rgb(38, 35, 58),
                input_bg: Color32::from_rgb(19, 17, 29),
                text: Color32::from_rgb(236, 234, 248),
                muted: Color32::from_rgb(190, 184, 218),
                accent: Color32::from_rgb(246, 193, 119),
                ok: Color32::from_rgb(156, 207, 216),
                warn: Color32::from_rgb(246, 193, 119),
                danger: Color32::from_rgb(235, 134, 162),
                border: Color32::from_rgb(104, 98, 138),
                sel_bg: Color32::from_rgb(246, 193, 119),
                sel_fg: Color32::from_rgb(25, 23, 36),
            },
            Skin::HighContrast => SkinPalette {
                dark: true,
                window_bg: Color32::from_rgb(0, 0, 0),
                panel_bg: Color32::from_rgb(6, 8, 14),
                card_bg: Color32::from_rgb(14, 18, 28),
                input_bg: Color32::from_rgb(0, 0, 0),
                text: Color32::from_rgb(255, 255, 255),
                muted: Color32::from_rgb(220, 232, 255),
                accent: Color32::from_rgb(255, 215, 0),
                ok: Color32::from_rgb(115, 255, 195),
                warn: Color32::from_rgb(255, 205, 80),
                danger: Color32::from_rgb(255, 120, 120),
                border: Color32::from_rgb(130, 165, 220),
                sel_bg: Color32::from_rgb(255, 215, 0),
                sel_fg: Color32::from_rgb(0, 0, 0),
            },
        }
    }

    /// Apply this skin cleanly to `egui::Context` so every native widget has high contrast.
    pub fn apply(self, ctx: &egui::Context) {
        let p = self.palette();
        let mut v = if p.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        v.override_text_color = Some(p.text);
        v.weak_text_color = Some(p.muted);
        v.panel_fill = p.panel_bg;
        v.window_fill = p.window_bg;
        v.extreme_bg_color = p.input_bg;
        v.code_bg_color = p.input_bg;
        v.faint_bg_color = p.card_bg;
        v.hyperlink_color = p.accent;
        v.warn_fg_color = p.warn;
        v.error_fg_color = p.danger;
        v.window_stroke = Stroke::new(1.5, p.border);
        v.selection.bg_fill = p.sel_bg;
        v.selection.stroke = Stroke::new(1.5, p.sel_fg);

        v.widgets.noninteractive.bg_fill = p.card_bg;
        v.widgets.noninteractive.weak_bg_fill = p.panel_bg;
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.5, p.text);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);

        v.widgets.inactive.bg_fill = p.card_bg;
        v.widgets.inactive.weak_bg_fill = p.card_bg;
        v.widgets.inactive.fg_stroke = Stroke::new(1.5, p.text);
        v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);

        v.widgets.hovered.bg_fill = p.sel_bg;
        v.widgets.hovered.weak_bg_fill = p.sel_bg;
        v.widgets.hovered.fg_stroke = Stroke::new(1.5, p.sel_fg);
        v.widgets.hovered.bg_stroke = Stroke::new(1.5, p.accent);

        v.widgets.active.bg_fill = p.sel_bg;
        v.widgets.active.weak_bg_fill = p.sel_bg;
        v.widgets.active.fg_stroke = Stroke::new(1.5, p.sel_fg);
        v.widgets.active.bg_stroke = Stroke::new(2.0, p.accent);

        v.widgets.open.bg_fill = p.card_bg;
        v.widgets.open.weak_bg_fill = p.card_bg;
        v.widgets.open.fg_stroke = Stroke::new(1.5, p.text);
        v.widgets.open.bg_stroke = Stroke::new(1.5, p.accent);

        ctx.set_visuals(v);
    }
}

/// Derive a `SkinPalette` directly from the active `egui::Visuals` so any child view
/// can stay skin-aware without needing to pass `Skin` through every helper.
pub fn palette_from_ui(ui: &egui::Ui) -> SkinPalette {
    let v = ui.visuals();
    let dark = v.dark_mode;
    SkinPalette {
        dark,
        window_bg: v.window_fill(),
        panel_bg: v.panel_fill,
        card_bg: v.faint_bg_color,
        input_bg: v.extreme_bg_color,
        text: v.text_color(),
        muted: v.weak_text_color(),
        accent: v.hyperlink_color,
        ok: if dark {
            Color32::from_rgb(110, 235, 190)
        } else {
            Color32::from_rgb(12, 110, 68)
        },
        warn: v.warn_fg_color,
        danger: v.error_fg_color,
        border: v.widgets.noninteractive.bg_stroke.color,
        sel_bg: v.selection.bg_fill,
        sel_fg: v.selection.stroke.color,
    }
}

#[cfg(test)]
mod tests {
    use super::Skin;
    use eframe::egui::Color32;

    fn rel_lum(c: Color32) -> f64 {
        let ch = |v: u8| {
            let s = f64::from(v) / 255.0;
            if s <= 0.03928 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
    }

    fn contrast(a: Color32, b: Color32) -> f64 {
        let la = rel_lum(a);
        let lb = rel_lum(b);
        let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
        (hi + 0.05) / (lo + 0.05)
    }

    #[test]
    fn all_11_skins_meet_wcag_aa_contrast() {
        assert_eq!(Skin::ALL.len(), 11);
        for &skin in Skin::ALL {
            let p = skin.palette();
            for (name, fg, bg) in [
                ("text on window", p.text, p.window_bg),
                ("text on panel", p.text, p.panel_bg),
                ("text on card", p.text, p.card_bg),
                ("muted on card", p.muted, p.card_bg),
                ("accent on card", p.accent, p.card_bg),
                ("ok on card", p.ok, p.card_bg),
                ("sel_fg on sel_bg", p.sel_fg, p.sel_bg),
            ] {
                let ratio = contrast(fg, bg);
                assert!(
                    ratio >= 4.5,
                    "{} failed WCAG AA on {name}: {ratio:.2}:1",
                    skin.label()
                );
            }
        }
    }
}
