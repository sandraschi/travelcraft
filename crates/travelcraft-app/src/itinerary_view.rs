//! Rich Stay-Length Itinerary view: geographic day cards, leg-by-leg travel
//! times, cached Wikimedia waypoint thumbnails, and one-click teleport into
//! Virtual Travel ("Wander") or the street map.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use eframe::egui::{self, Color32, RichText, Vec2};
use travelcraft_baedeker::{ChronoWaypoint, CountryEdition, StayItinerary};
use travelcraft_core::planner::format_duration_minutes;
use travelcraft_core::wander::LiveWanderTransport;
use travelcraft_core::TravelCraftEngine;

use crate::wander_view::decode_image_to_color;

const CARD_BG: Color32 = Color32::from_rgb(14, 20, 34);
const GOLD: Color32 = Color32::from_rgb(255, 205, 105);
const TEAL: Color32 = Color32::from_rgb(130, 245, 210);
const MIST: Color32 = Color32::from_rgb(208, 228, 252);

pub enum ItineraryAction {
    StayDaysChanged(u32),
    VisitVirtual { lat: f64, lon: f64, name: String },
    ShowOnMap { lat: f64, lon: f64, name: String },
}

type PhotoBatchRx = Receiver<Vec<(String, Result<Vec<u8>, String>)>>;

#[derive(Default)]
pub struct ItineraryPhotoState {
    textures: HashMap<String, egui::TextureHandle>,
    failed: HashSet<String>,
    pending: Option<PhotoBatchRx>,
    loading: bool,
    status: String,
}

impl ItineraryPhotoState {
    fn poll(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.pending.take() else {
            return;
        };
        match rx.try_recv() {
            Ok(results) => {
                self.loading = false;
                let mut loaded = 0usize;
                for (id, res) in results {
                    match res.and_then(|bytes| decode_image_to_color(&bytes)) {
                        Ok(img) => {
                            let handle = ctx.load_texture(
                                format!("itin-photo-{id}"),
                                img,
                                egui::TextureOptions::LINEAR,
                            );
                            self.textures.insert(id, handle);
                            loaded += 1;
                        }
                        Err(_) => {
                            self.failed.insert(id);
                        }
                    }
                }
                self.status = format!("Loaded {loaded} waypoint photo(s) from Wikimedia cache.");
            }
            Err(TryRecvError::Empty) => {
                self.pending = Some(rx);
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
            Err(TryRecvError::Disconnected) => {
                self.loading = false;
                self.status = "Photo loader stopped.".into();
            }
        }
    }

    fn start_load_photos(&mut self, engine: &TravelCraftEngine, stops: Vec<ChronoWaypoint>) {
        if self.loading || stops.is_empty() {
            return;
        }
        let db_path = engine.db_path().map(PathBuf::from);
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.loading = true;
        self.status = format!("Fetching photos for {} stop(s)...", stops.len());
        std::thread::spawn(move || {
            let eng = match db_path {
                Some(p) => TravelCraftEngine::open(p).ok(),
                None => TravelCraftEngine::new_in_memory().ok(),
            };
            let transport = LiveWanderTransport::new().ok();
            let mut out = Vec::new();
            if let (Some(eng), Some(transport)) = (eng, transport) {
                for w in stops {
                    let res = eng
                        .fetch_place_photo_with(&w.id, &w.name, w.lat, w.lon, &transport)
                        .map_err(|e| e.to_string())
                        .and_then(|opt| {
                            opt.map(|(b, _, _)| b).ok_or_else(|| "no photo".to_string())
                        });
                    out.push((w.id, res));
                }
            }
            let _ = tx.send(out);
        });
    }
}

pub fn ui_itineraries_tab(
    ui: &mut egui::Ui,
    engine: &TravelCraftEngine,
    edition: Option<&CountryEdition>,
    itinerary: Option<&StayItinerary>,
    stay_days: u32,
    photos: &mut ItineraryPhotoState,
) -> Option<ItineraryAction> {
    photos.poll(ui.ctx());
    let mut action: Option<ItineraryAction> = None;

    ui.label(
        RichText::new("Stay-Length Itineraries")
            .strong()
            .size(22.0)
            .color(GOLD),
    );
    ui.label(
        RichText::new(
            "Geographically clustered days (max 25 km radius per day), leg-by-leg travel times, Wikimedia photos, and direct Virtual Travel previews.",
        )
        .color(MIST),
    );

    let all_stops: Vec<ChronoWaypoint> = edition
        .map(|ed| {
            ed.curated_routes
                .iter()
                .flat_map(|r| r.waypoints.iter().cloned())
                .collect()
        })
        .unwrap_or_default();

    ui.horizontal_wrapped(|ui| {
        for d in [1u32, 2, 3, 5, 7, 14] {
            if ui
                .selectable_label(stay_days == d, format!("{d}d"))
                .clicked()
            {
                action = Some(ItineraryAction::StayDaysChanged(d));
            }
        }
        ui.label(
            RichText::new(format!("{stay_days}-day pace"))
                .size(16.0)
                .color(GOLD),
        );
        ui.separator();
        if ui
            .add_enabled(
                !photos.loading && !all_stops.is_empty(),
                egui::Button::new(if photos.loading {
                    "Loading photos..."
                } else {
                    "Load Waypoint Photos (Wikimedia)"
                }),
            )
            .clicked()
        {
            photos.start_load_photos(engine, all_stops.clone());
        }
        if !photos.status.is_empty() {
            ui.label(RichText::new(&photos.status).small().color(TEAL));
        }
    });
    ui.add_space(6.0);

    let Some(itin) = itinerary else {
        ui.label("No itinerary. Select an edition first.");
        return action;
    };

    ui.label(
        RichText::new(&itin.pace_label)
            .size(15.0)
            .strong()
            .color(TEAL),
    );
    if !itin.coverage_note.is_empty() {
        ui.label(RichText::new(&itin.coverage_note).color(GOLD));
    }
    ui.add_space(4.0);

    egui::ScrollArea::vertical()
        .id_salt("itinerary_days_scroll")
        .show(ui, |ui| {
            for day in &itin.days {
                egui::Frame::NONE
                    .fill(CARD_BG)
                    .stroke(egui::Stroke::new(1.0, Color32::from_rgb(56, 82, 120)))
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(&day.title).size(18.0).strong().color(GOLD));
                            if day.transfer_km > 0.5 {
                                ui.label(
                                    RichText::new(format!(
                                        "| Transfer: ~{:.1} km (~{})",
                                        day.transfer_km,
                                        format_duration_minutes(day.transfer_minutes)
                                    ))
                                    .color(TEAL),
                                );
                            }
                        });
                        ui.label(RichText::new(&day.note).size(14.0).color(MIST));
                        ui.add_space(6.0);

                        for (idx, wp_id) in day.waypoint_ids.iter().enumerate() {
                            if let Some(w) = all_stops.iter().find(|s| &s.id == wp_id) {
                                ui.horizontal_top(|ui| {
                                    if let Some(tex) = photos.textures.get(&w.id) {
                                        let size = Vec2::new(112.0, 74.0);
                                        ui.add(
                                            egui::Image::new((tex.id(), size)).corner_radius(4.0),
                                        );
                                    }
                                    ui.vertical(|ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "{}. {} ({}, {} AD)",
                                                    idx + 1,
                                                    w.name,
                                                    w.region,
                                                    w.year_ad
                                                ))
                                                .strong()
                                                .size(15.0),
                                            );
                                            if ui.small_button("Visit in Virtual Travel").clicked()
                                            {
                                                action = Some(ItineraryAction::VisitVirtual {
                                                    lat: w.lat,
                                                    lon: w.lon,
                                                    name: w.name.clone(),
                                                });
                                            }
                                            if ui.small_button("Show on Map").clicked() {
                                                action = Some(ItineraryAction::ShowOnMap {
                                                    lat: w.lat,
                                                    lon: w.lon,
                                                    name: w.name.clone(),
                                                });
                                            }
                                        });
                                        if !w.historic_narrative.is_empty() {
                                            ui.label(
                                                RichText::new(&w.historic_narrative)
                                                    .small()
                                                    .color(MIST),
                                            );
                                        }
                                    });
                                });
                            } else {
                                ui.label(format!("- {wp_id}"));
                            }

                            if let Some(leg) = day.legs.get(idx) {
                                ui.label(
                                    RichText::new(format!(
                                        "    --> {} by {} (~{:.1} km, {})",
                                        format_duration_minutes(leg.duration_minutes),
                                        leg.mode,
                                        leg.distance_km,
                                        leg.source
                                    ))
                                    .small()
                                    .color(TEAL),
                                );
                            }
                            ui.add_space(4.0);
                        }
                    });
                ui.add_space(8.0);
            }

            if !itin.left_out.is_empty() {
                ui.label(
                    RichText::new(format!(
                        "Omitted to keep days realistic ({}): {}",
                        itin.left_out.len(),
                        itin.left_out.join(", ")
                    ))
                    .small()
                    .color(MIST),
                );
            }
            ui.add_space(6.0);
            ui.label(RichText::new("Practical").size(15.0).strong().color(GOLD));
            ui.label(&itin.practical_tip);
        });

    action
}
