//! Dedicated "500 Places You Must See Before You Transmigrate" atlas page.
//!
//! Organized into 10 thematic wings (50 target slots each), synced directly
//! with `virtual_places` in SQLite for starring, 1-5 ranking, seen tracking,
//! and one-click teleportation into Virtual Travel (Street View / Pico VR).

use std::collections::HashMap;

use eframe::egui::{self, RichText, Vec2};
use travelcraft_baedeker::{
    transmigrate_500, TransmigratePlace, TRANSMIGRATE_TARGET, TRANSMIGRATE_WINGS,
};
use travelcraft_core::i18n::AppLocale;
use travelcraft_core::i18n_pages::tr;
use travelcraft_core::wander::{VirtualPlace, WanderFilter, WanderSort};
use travelcraft_core::TravelCraftEngine;

use crate::photo_vault::{draw_photo_slot, PhotoVault};
use crate::skins::palette_from_ui;

pub enum TransmigrateAction {
    Teleport(Box<VirtualPlace>),
    ShowOnMap { lat: f64, lon: f64, name: String },
}

pub struct TransmigratePanel {
    catalog: Vec<TransmigratePlace>,
    selected_wing: Option<String>,
    search: String,
    only_starred: bool,
    only_unseen: bool,
}

impl Default for TransmigratePanel {
    fn default() -> Self {
        Self {
            catalog: transmigrate_500(),
            selected_wing: None,
            search: String::new(),
            only_starred: false,
            only_unseen: false,
        }
    }
}

pub fn ui_transmigrate_tab(
    ui: &mut egui::Ui,
    engine: &TravelCraftEngine,
    panel: &mut TransmigratePanel,
    vault: &mut PhotoVault,
    locale: AppLocale,
) -> Option<TransmigrateAction> {
    let pal = palette_from_ui(ui);
    let mut action: Option<TransmigrateAction> = None;

    let saved: HashMap<String, VirtualPlace> = engine
        .wander_list(WanderFilter::All, WanderSort::Name)
        .unwrap_or_default()
        .into_iter()
        .map(|p| (p.id.clone(), p))
        .collect();

    let stocked = panel.catalog.len();
    let seen_count = panel
        .catalog
        .iter()
        .filter(|c| saved.get(&c.id).is_some_and(|s| s.visit_count > 0))
        .count();
    let starred_count = panel
        .catalog
        .iter()
        .filter(|c| saved.get(&c.id).is_some_and(|s| s.starred))
        .count();

    ui.label(
        RichText::new(tr(
            "500 Places You Must See Before You Transmigrate",
            locale,
        ))
        .strong()
        .size(22.0)
        .color(pal.accent),
    );
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(format!(
                "Atlas progress: {stocked} / {TRANSMIGRATE_TARGET} stocked (Complete Atlas)  |  Seen: {seen_count}  |  Starred: {starred_count}"
            ))
            .color(pal.ok)
            .strong(),
        );
    });
    let frac = (stocked as f32) / (TRANSMIGRATE_TARGET as f32);
    ui.add(
        egui::ProgressBar::new(frac)
            .desired_width(360.0)
            .text(format!("{stocked} / {TRANSMIGRATE_TARGET} curated places")),
    );
    ui.add_space(4.0);

    // Search + toggles
    ui.horizontal_wrapped(|ui| {
        ui.label(tr("Search:", locale));
        ui.add(
            egui::TextEdit::singleline(&mut panel.search)
                .desired_width(240.0)
                .hint_text("Versailles, Fuji, Grossglockner, caldera..."),
        );
        ui.checkbox(&mut panel.only_starred, tr("Starred only", locale));
        ui.checkbox(&mut panel.only_unseen, tr("Unseen only", locale));
        if ui.button(tr("Random Pick", locale)).clicked() {
            if let Ok(p) = engine.wander_random(None) {
                action = Some(TransmigrateAction::Teleport(Box::new(p)));
            }
        }
    });

    // Wing filter bar
    ui.horizontal_wrapped(|ui| {
        if ui
            .selectable_label(
                panel.selected_wing.is_none(),
                format!("{} ({stocked})", tr("All", locale)),
            )
            .clicked()
        {
            panel.selected_wing = None;
        }
        for wing in TRANSMIGRATE_WINGS {
            let count = panel.catalog.iter().filter(|p| p.wing == *wing).count();
            let active = panel.selected_wing.as_deref() == Some(*wing);
            let wing_lbl = tr(wing, locale);
            if ui
                .selectable_label(active, format!("{wing_lbl} ({count}/50)"))
                .clicked()
            {
                panel.selected_wing = Some((*wing).to_string());
            }
        }
    });
    ui.separator();

    let q = panel.search.trim().to_ascii_lowercase();
    let filtered: Vec<&TransmigratePlace> = panel
        .catalog
        .iter()
        .filter(|p| {
            if let Some(ref w) = panel.selected_wing {
                if &p.wing != w {
                    return false;
                }
            }
            if !q.is_empty() {
                let hay = format!("{} {} {} {}", p.name, p.country, p.wing, p.description)
                    .to_ascii_lowercase();
                if !hay.contains(&q) {
                    return false;
                }
            }
            let st = saved.get(&p.id);
            if panel.only_starred && !st.is_some_and(|s| s.starred) {
                return false;
            }
            if panel.only_unseen && st.is_some_and(|s| s.visit_count > 0) {
                return false;
            }
            true
        })
        .collect();

    if filtered.is_empty() {
        ui.label(
            RichText::new(tr("No matching places for the current filter.", locale))
                .color(pal.muted),
        );
        return action;
    }

    egui::ScrollArea::vertical()
        .id_salt("transmigrate_500_scroll")
        .show(ui, |ui| {
            for item in filtered {
                let state = saved.get(&item.id);
                let is_starred = state.is_some_and(|s| s.starred);
                let rating = state.map_or(0, |s| s.rating);
                let visits = state.map_or(0, |s| s.visit_count);

                egui::Frame::NONE
                    .fill(pal.card_bg)
                    .stroke(egui::Stroke::new(
                        1.0,
                        if is_starred { pal.accent } else { pal.border },
                    ))
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        ui.horizontal_top(|ui| {
                            let thumb_size = Vec2::new(144.0, 96.0);
                            let visible = ui.is_rect_visible(egui::Rect::from_min_size(
                                ui.cursor().min,
                                thumb_size,
                            ));
                            let tex = if visible {
                                vault.ensure(
                                    ui.ctx(),
                                    engine,
                                    &item.id,
                                    &item.name,
                                    item.lat,
                                    item.lon,
                                )
                            } else {
                                None
                            };
                            draw_photo_slot(ui, tex, vault.is_loading(&item.id), thumb_size, &pal);
                            ui.add_space(10.0);
                            ui.vertical(|ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(
                                        RichText::new(format!("#{}", item.rank))
                                            .strong()
                                            .size(16.0)
                                            .color(pal.accent),
                                    );
                                    ui.label(
                                        RichText::new(&item.name)
                                            .strong()
                                            .size(16.0)
                                            .color(pal.text),
                                    );
                                    ui.label(
                                        RichText::new(format!(
                                            "| {} | {} | {:.4}, {:.4}",
                                            item.country, item.wing, item.lat, item.lon
                                        ))
                                        .small()
                                        .color(pal.ok),
                                    );
                                    if visits > 0 {
                                        ui.label(
                                            RichText::new(format!("[Seen x{visits}]"))
                                                .small()
                                                .color(pal.accent),
                                        );
                                    }
                                });

                                ui.label(RichText::new(&item.description).color(pal.muted));
                                ui.add_space(4.0);

                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .button(tr("Teleport (Street View / VR)", locale))
                                        .clicked()
                                    {
                                        if let Ok(vp) = engine.wander_record_visit(&item.id) {
                                            action =
                                                Some(TransmigrateAction::Teleport(Box::new(vp)));
                                        }
                                    }
                                    if ui.button(tr("Show on Map", locale)).clicked() {
                                        action = Some(TransmigrateAction::ShowOnMap {
                                            lat: item.lat,
                                            lon: item.lon,
                                            name: item.name.clone(),
                                        });
                                    }
                                    let star_lbl = if is_starred {
                                        tr("Unstar", locale)
                                    } else {
                                        tr("Star", locale)
                                    };
                                    if ui.button(star_lbl).clicked() {
                                        let _ = engine.wander_star(&item.id, !is_starred);
                                    }
                                    ui.label(tr("Rank:", locale));
                                    for r in 1..=5u8 {
                                        let lbl = if r <= rating {
                                            format!("[{r}*]")
                                        } else {
                                            format!("{r}")
                                        };
                                        if ui.small_button(lbl).clicked() {
                                            let _ = engine.wander_rate(&item.id, r);
                                        }
                                    }
                                    if visits == 0
                                        && ui.small_button(tr("Mark Seen", locale)).clicked()
                                    {
                                        let _ = engine.wander_record_visit(&item.id);
                                    }
                                });
                            });
                        });
                    });
                ui.add_space(6.0);
            }
        });

    action
}
