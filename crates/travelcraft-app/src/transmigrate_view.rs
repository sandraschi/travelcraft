//! Dedicated "500 Places You Must See Before You Transmigrate" atlas page.
//!
//! Organized into 10 thematic wings (50 target slots each), synced directly
//! with `virtual_places` in SQLite for starring, 1-5 ranking, seen tracking,
//! and one-click teleportation into Virtual Travel (Street View / Pico VR).

use std::collections::HashMap;

use eframe::egui::{self, Color32, RichText};
use travelcraft_baedeker::{
    transmigrate_500, TransmigratePlace, TRANSMIGRATE_TARGET, TRANSMIGRATE_WINGS,
};
use travelcraft_core::wander::{VirtualPlace, WanderFilter, WanderSort};
use travelcraft_core::TravelCraftEngine;

const CARD_BG: Color32 = Color32::from_rgb(14, 20, 34);
const GOLD: Color32 = Color32::from_rgb(255, 205, 105);
const TEAL: Color32 = Color32::from_rgb(130, 245, 210);
const MIST: Color32 = Color32::from_rgb(208, 228, 252);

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
) -> Option<TransmigrateAction> {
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
        RichText::new("500 Places You Must See Before You Transmigrate")
            .strong()
            .size(22.0)
            .color(GOLD),
    );
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(format!(
                "Atlas progress: {stocked} / {TRANSMIGRATE_TARGET} stocked (Complete Atlas)  |  Seen: {seen_count}  |  Starred: {starred_count}"
            ))
            .color(TEAL)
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
        ui.label("Search:");
        ui.add(
            egui::TextEdit::singleline(&mut panel.search)
                .desired_width(240.0)
                .hint_text("Versailles, Fuji, Grossglockner, caldera..."),
        );
        ui.checkbox(&mut panel.only_starred, "Starred only");
        ui.checkbox(&mut panel.only_unseen, "Unseen only");
        if ui.button("Random Pick").clicked() {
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
                format!("All Wings ({stocked})"),
            )
            .clicked()
        {
            panel.selected_wing = None;
        }
        for wing in TRANSMIGRATE_WINGS {
            let count = panel.catalog.iter().filter(|p| p.wing == *wing).count();
            let active = panel.selected_wing.as_deref() == Some(*wing);
            if ui
                .selectable_label(active, format!("{wing} ({count}/50)"))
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
        ui.label(RichText::new("No matching places for the current filter.").color(MIST));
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
                    .fill(CARD_BG)
                    .stroke(egui::Stroke::new(
                        1.0,
                        if is_starred {
                            GOLD
                        } else {
                            Color32::from_rgb(52, 74, 108)
                        },
                    ))
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!("#{}", item.rank))
                                    .strong()
                                    .size(16.0)
                                    .color(GOLD),
                            );
                            ui.label(RichText::new(&item.name).strong().size(16.0));
                            ui.label(
                                RichText::new(format!(
                                    "| {} | {} | {:.4}, {:.4}",
                                    item.country, item.wing, item.lat, item.lon
                                ))
                                .small()
                                .color(TEAL),
                            );
                            if visits > 0 {
                                ui.label(
                                    RichText::new(format!("[Seen x{visits}]"))
                                        .small()
                                        .color(GOLD),
                                );
                            }
                        });

                        ui.label(RichText::new(&item.description).color(MIST));
                        ui.add_space(4.0);

                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Teleport (Street View / VR)").clicked() {
                                if let Ok(vp) = engine.wander_record_visit(&item.id) {
                                    action = Some(TransmigrateAction::Teleport(Box::new(vp)));
                                }
                            }
                            if ui.button("Show on Map").clicked() {
                                action = Some(TransmigrateAction::ShowOnMap {
                                    lat: item.lat,
                                    lon: item.lon,
                                    name: item.name.clone(),
                                });
                            }
                            let star_lbl = if is_starred { "Unstar" } else { "Star" };
                            if ui.button(star_lbl).clicked() {
                                let _ = engine.wander_star(&item.id, !is_starred);
                            }
                            ui.label("Rank:");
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
                            if visits == 0 && ui.small_button("Mark Seen").clicked() {
                                let _ = engine.wander_record_visit(&item.id);
                            }
                        });
                    });
                ui.add_space(6.0);
            }
        });

    action
}
