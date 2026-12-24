//! TravelCraft Welcome Screen (CRAFT_WELCOME_SCREEN_STANDARD.md 3-3-1 pattern).
//!
//! One line of identity with a vector emblem, three one-click starter cards,
//! three live readiness pills (no network calls), and a footer with
//! "Show on startup" persisted via `welcome_hide.flag` in `data_dir()`.

use std::path::PathBuf;

use eframe::egui::{self, Align2, Color32, CornerRadius, FontId, RichText, Stroke, Vec2};
use travelcraft_baedeker::{transmigrate_500, TRANSMIGRATE_TARGET};
use travelcraft_core::i18n::AppLocale;
use travelcraft_core::i18n_pages::tr;
use travelcraft_core::{data_dir, TravelCraftEngine};

const HIDE_FLAG_FILE: &str = "welcome_hide.flag";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WelcomeAction {
    OpenTransmigrate500,
    OpenVirtualTravel,
    OpenItineraries,
    OpenApiKeySetup,
    OpenHelp,
    EnterApp,
}

pub struct WelcomeState {
    pub open: bool,
    pub show_on_startup: bool,
    flag_path: Option<PathBuf>,
}

impl WelcomeState {
    /// Load startup visibility from `<data_dir>/welcome_hide.flag`.
    /// Pass `allow_open = false` for headless tests and `--smoke`.
    pub fn load(allow_open: bool) -> Self {
        let flag = data_dir().join(HIDE_FLAG_FILE);
        let hidden = flag.exists();
        Self {
            open: allow_open && !hidden,
            show_on_startup: !hidden,
            flag_path: Some(flag),
        }
    }

    #[cfg(test)]
    pub fn new_for_test(open: bool) -> Self {
        Self {
            open,
            show_on_startup: true,
            flag_path: None,
        }
    }

    fn persist_preference(&self) {
        let Some(ref path) = self.flag_path else {
            return;
        };
        if self.show_on_startup {
            let _ = std::fs::remove_file(path);
        } else {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(path, b"hide\n");
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadinessPill {
    pub text: String,
    pub ok: bool,
    pub opens_key_setup: bool,
}

#[derive(Debug, Clone)]
pub struct WelcomeReadiness {
    pub atlas_count: usize,
    pub has_google_maps_key: bool,
    pub persistent_db: bool,
}

impl WelcomeReadiness {
    pub fn from_engine(engine: &TravelCraftEngine) -> Self {
        Self {
            atlas_count: transmigrate_500().len(),
            has_google_maps_key: engine.has_google_maps_api_key(),
            persistent_db: engine.is_persistent(),
        }
    }

    pub fn pills(&self) -> Vec<ReadinessPill> {
        let atlas_ok = self.atlas_count >= TRANSMIGRATE_TARGET;
        let atlas_pill = ReadinessPill {
            text: format!(
                "Atlas: {} / {} curated places",
                self.atlas_count, TRANSMIGRATE_TARGET
            ),
            ok: atlas_ok,
            opens_key_setup: false,
        };
        let sv_pill = if self.has_google_maps_key {
            ReadinessPill {
                text: "Google Street View: API key configured".to_string(),
                ok: true,
                opens_key_setup: true,
            }
        } else {
            ReadinessPill {
                text: "Google Street View: no API key (using keyless fallback - click to set up)"
                    .to_string(),
                ok: false,
                opens_key_setup: true,
            }
        };
        let db_pill = if self.persistent_db {
            ReadinessPill {
                text: "Storage: local SQLite journal ready".to_string(),
                ok: true,
                opens_key_setup: false,
            }
        } else {
            ReadinessPill {
                text: "Storage: in-memory session (not persisted)".to_string(),
                ok: false,
                opens_key_setup: false,
            }
        };
        vec![atlas_pill, sv_pill, db_pill]
    }
}

/// Draw the welcome overlay if `state.open` is true. Returns the triggered action, if any.
pub fn draw(
    ctx: &egui::Context,
    state: &mut WelcomeState,
    readiness: &WelcomeReadiness,
    locale: AppLocale,
) -> Option<WelcomeAction> {
    if !state.open {
        return None;
    }

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.open = false;
        return Some(WelcomeAction::EnterApp);
    }

    let mut action: Option<WelcomeAction> = None;

    // Dim backdrop over the app
    let screen = ctx.viewport_rect();
    egui::Area::new(egui::Id::unique("travelcraft_welcome_backdrop"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            let (_rect, resp) = ui.allocate_exact_size(screen.size(), egui::Sense::click());
            ui.painter()
                .rect_filled(screen, 0.0, Color32::from_black_alpha(165));
            if resp.clicked() {
                state.open = false;
                action = Some(WelcomeAction::EnterApp);
            }
        });

    let style = ctx.global_style();
    let visuals = &style.visuals;
    let window_bg = visuals.window_fill();
    let card_bg = visuals.extreme_bg_color;
    let text_col = visuals.text_color();
    let muted_col = visuals.weak_text_color();
    let accent_col = visuals.hyperlink_color;
    let warn_col = visuals.warn_fg_color;
    let ok_col = if visuals.dark_mode {
        Color32::from_rgb(110, 230, 180)
    } else {
        Color32::from_rgb(16, 120, 74)
    };
    let border_col = visuals.widgets.noninteractive.bg_stroke.color;

    egui::Window::new("Welcome to TravelCraft")
        .id(egui::Id::unique("travelcraft_welcome_modal"))
        .order(egui::Order::Foreground)
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size(Vec2::new(760.0, 440.0))
        .frame(
            egui::Frame::window(&style)
                .fill(window_bg)
                .stroke(Stroke::new(1.5, border_col))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(20.0),
        )
        .show(ctx, |ui| {
            // 1. Identity line + vector compass emblem
            ui.horizontal(|ui| {
                draw_compass_emblem(ui, accent_col, text_col);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(format!("TravelCraft v{}", env!("CARGO_PKG_VERSION")))
                            .size(22.0)
                            .strong()
                            .color(text_col),
                    );
                    ui.label(
                        RichText::new(tr(
                            "Offline-first travel atlas, Virtual Travel (Street View + Pico VR), and geographic itinerary planner.",
                            locale,
                        ))
                        .color(muted_col),
                    );
                });
            });

            ui.add_space(12.0);

            // 2. Three starter cards (one click each)
            ui.columns(3, |cols| {
                draw_starter_card(
                    &mut cols[0],
                    card_bg,
                    border_col,
                    accent_col,
                    text_col,
                    muted_col,
                    tr("500 Places Atlas", locale),
                    tr(
                        "Explore 500 curated wonders across 10 wings: Versailles, Angkor Wat, Mount Fuji, Grossglockner, active volcano calderas, and sensational interiors.",
                        locale,
                    ),
                    tr("Open 500 Places", locale),
                    || action = Some(WelcomeAction::OpenTransmigrate500),
                );
                draw_starter_card(
                    &mut cols[1],
                    card_bg,
                    border_col,
                    accent_col,
                    text_col,
                    muted_col,
                    tr("Virtual Travel (Wander)", locale),
                    tr(
                        "Teleport to any preset or arbitrary address (e.g. Hollabrunn Pfarrgasse 4). Works keyless via KartaView/Wikimedia, or with Google Street View + Pico VR.",
                        locale,
                    ),
                    tr("Start Wandering", locale),
                    || action = Some(WelcomeAction::OpenVirtualTravel),
                );
                draw_starter_card(
                    &mut cols[2],
                    card_bg,
                    border_col,
                    accent_col,
                    text_col,
                    muted_col,
                    tr("Real Itineraries", locale),
                    tr(
                        "Geographically clustered day plans (max 25 km/day) with leg-by-leg travel times, cached Wikimedia photos, and direct Virtual Travel previews.",
                        locale,
                    ),
                    tr("Plan an Itinerary", locale),
                    || action = Some(WelcomeAction::OpenItineraries),
                );
            });

            ui.add_space(14.0);

            // 3. Three live readiness pills
            ui.horizontal_wrapped(|ui| {
                for pill in readiness.pills() {
                    let col = if pill.ok { ok_col } else { warn_col };
                    let frame = egui::Frame::NONE
                        .fill(card_bg)
                        .stroke(Stroke::new(1.0, col))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(egui::Margin::symmetric(8, 4));
                    frame.show(ui, |ui| {
                        if pill.opens_key_setup {
                            if ui
                                .add(
                                    egui::Button::new(RichText::new(&pill.text).small().color(col))
                                        .frame(false),
                                )
                                .clicked()
                            {
                                action = Some(WelcomeAction::OpenApiKeySetup);
                            }
                        } else {
                            ui.label(RichText::new(&pill.text).small().color(col));
                        }
                    });
                }
            });

            ui.add_space(6.0);
            ui.label(
                RichText::new(tr(
                    "Press Esc to close anytime. Reopen via Help -> Welcome Screen...",
                    locale,
                ))
                .small()
                .color(muted_col),
            );
            ui.separator();

            // 4. Footer
            ui.horizontal(|ui| {
                if ui
                    .checkbox(
                        &mut state.show_on_startup,
                        tr("Show this welcome screen on startup", locale),
                    )
                    .changed()
                {
                    state.persist_preference();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(tr("Enter TravelCraft", locale)).clicked() {
                        action = Some(WelcomeAction::EnterApp);
                    }
                    if ui.button(tr("Google API Key Guide", locale)).clicked() {
                        action = Some(WelcomeAction::OpenApiKeySetup);
                    }
                    if ui.button(tr("Help", locale)).clicked() {
                        action = Some(WelcomeAction::OpenHelp);
                    }
                });
            });
        });

    if action.is_some() {
        state.open = false;
    }
    action
}

fn draw_compass_emblem(ui: &mut egui::Ui, accent: Color32, stroke_col: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(38.0), egui::Sense::hover());
    let p = ui.painter();
    let c = rect.center();
    let r = 16.0;
    p.circle_stroke(c, r, Stroke::new(1.8, accent));
    p.line_segment(
        [
            egui::pos2(c.x, c.y - r + 2.0),
            egui::pos2(c.x, c.y + r - 2.0),
        ],
        Stroke::new(1.2, stroke_col),
    );
    p.line_segment(
        [
            egui::pos2(c.x - r + 2.0, c.y),
            egui::pos2(c.x + r - 2.0, c.y),
        ],
        Stroke::new(1.2, stroke_col),
    );
    let north = vec![
        egui::pos2(c.x, c.y - r + 3.0),
        egui::pos2(c.x - 4.0, c.y),
        egui::pos2(c.x + 4.0, c.y),
    ];
    p.add(egui::Shape::convex_polygon(north, accent, Stroke::NONE));
    p.text(
        egui::pos2(c.x, c.y + r + 5.0),
        Align2::CENTER_CENTER,
        "N",
        FontId::proportional(9.0),
        accent,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_starter_card(
    ui: &mut egui::Ui,
    bg: Color32,
    border: Color32,
    accent: Color32,
    text_col: Color32,
    muted_col: Color32,
    title: &str,
    desc: &str,
    btn_label: &str,
    mut on_click: impl FnMut(),
) {
    egui::Frame::NONE
        .fill(bg)
        .stroke(Stroke::new(1.0, border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(12.0)
        .show(ui, |ui| {
            ui.set_min_height(195.0);
            let (bar_rect, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 3.0), egui::Sense::hover());
            ui.painter().rect_filled(bar_rect, 1.5, accent);
            ui.add_space(6.0);
            ui.label(RichText::new(title).size(15.0).strong().color(text_col));
            ui.add_space(4.0);
            ui.label(RichText::new(desc).small().color(muted_col));
            ui.add_space(10.0);
            if ui.button(btn_label).clicked() {
                on_click();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::{draw, WelcomeReadiness, WelcomeState};

    #[test]
    fn pills_reflect_google_key_and_atlas_state() {
        let without_key = WelcomeReadiness {
            atlas_count: 500,
            has_google_maps_key: false,
            persistent_db: true,
        };
        let pills = without_key.pills();
        assert_eq!(pills.len(), 3);
        assert!(pills[0].ok && pills[0].text.contains("500 / 500"));
        assert!(!pills[1].ok && pills[1].text.contains("no API key"));
        assert!(pills[2].ok);

        let with_key = WelcomeReadiness {
            atlas_count: 500,
            has_google_maps_key: true,
            persistent_db: true,
        };
        assert!(with_key.pills()[1].ok);
    }

    #[test]
    fn welcome_draws_in_dark_and_light_themes() {
        let readiness = WelcomeReadiness {
            atlas_count: 500,
            has_google_maps_key: false,
            persistent_db: true,
        };
        for dark in [true, false] {
            let ctx = egui::Context::default();
            ctx.set_visuals(if dark {
                egui::Visuals::dark()
            } else {
                egui::Visuals::light()
            });
            let mut state = WelcomeState::new_for_test(true);
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let _ = draw(
                    ui.ctx(),
                    &mut state,
                    &readiness,
                    travelcraft_core::i18n::AppLocale::En,
                );
            });
            out.textures_delta.clear();
            assert!(state.open);
        }
    }
}
