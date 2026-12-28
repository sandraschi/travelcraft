//! Rich Stay-Length Itinerary view: geographic day cards, leg-by-leg travel
//! times, cached Wikimedia waypoint thumbnails, and one-click teleport into
//! Virtual Travel ("Wander") or the street map.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use crate::photo_vault::{draw_photo_slot, PhotoVault};
use crate::skins::palette_from_ui;
use eframe::egui::{self, RichText, Vec2};
use travelcraft_baedeker::{ChronoWaypoint, CountryEdition, StayItinerary};
use travelcraft_core::i18n::AppLocale;
use travelcraft_core::i18n_pages::tr;
use travelcraft_core::planner::{
    enrich_itinerary_live_times, format_duration_minutes, LiveGoogleRoutesTransport,
};
use travelcraft_core::wander::LiveWanderTransport;
use travelcraft_core::TravelCraftEngine;

use crate::wander_view::decode_image_to_color;

pub enum ItineraryAction {
    StayDaysChanged(u32),
    ReplaceItinerary(Box<StayItinerary>),
    VisitVirtual { lat: f64, lon: f64, name: String },
    ShowOnMap { lat: f64, lon: f64, name: String },
}

type PhotoBatchRx = Receiver<Vec<(String, Result<Vec<u8>, String>)>>;
type LiveRoutesRx = Receiver<Result<(StayItinerary, usize), String>>;

#[derive(Default)]
pub struct ItineraryPhotoState {
    textures: HashMap<String, egui::TextureHandle>,
    failed: HashSet<String>,
    pending: Option<PhotoBatchRx>,
    pending_routes: Option<LiveRoutesRx>,
    loading: bool,
    loading_routes: bool,
    status: String,
}

impl ItineraryPhotoState {
    fn poll(&mut self, ctx: &egui::Context) -> Option<StayItinerary> {
        let mut updated_itin = None;
        if let Some(rx) = self.pending_routes.take() {
            match rx.try_recv() {
                Ok(Ok((itin, count))) => {
                    self.loading_routes = false;
                    self.status = format!(
                        "Updated {count} leg(s) with live Google Transit/Walk times (in-memory)."
                    );
                    updated_itin = Some(itin);
                }
                Ok(Err(e)) => {
                    self.loading_routes = false;
                    self.status = format!("Live routes failed: {e}");
                }
                Err(TryRecvError::Empty) => {
                    self.pending_routes = Some(rx);
                    ctx.request_repaint_after(std::time::Duration::from_millis(80));
                }
                Err(TryRecvError::Disconnected) => {
                    self.loading_routes = false;
                    self.status = "Live routes worker stopped.".into();
                }
            }
        }
        let Some(rx) = self.pending.take() else {
            return updated_itin;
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
        updated_itin
    }

    fn start_live_routes(&mut self, api_key: String, itin: StayItinerary, edition: CountryEdition) {
        if self.loading_routes {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.pending_routes = Some(rx);
        self.loading_routes = true;
        self.status = "Fetching live Google Transit/Walk times...".into();
        std::thread::spawn(move || {
            let res = LiveGoogleRoutesTransport::new()
                .and_then(|t| enrich_itinerary_live_times(&itin, &edition, &api_key, &t))
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
        });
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

#[allow(clippy::too_many_arguments)]
pub fn ui_itineraries_tab(
    ui: &mut egui::Ui,
    engine: &TravelCraftEngine,
    edition: Option<&CountryEdition>,
    itinerary: Option<&StayItinerary>,
    stay_days: u32,
    photos: &mut ItineraryPhotoState,
    vault: &mut PhotoVault,
    locale: AppLocale,
) -> Option<ItineraryAction> {
    let pal = palette_from_ui(ui);
    let mut action: Option<ItineraryAction> = photos
        .poll(ui.ctx())
        .map(|it| ItineraryAction::ReplaceItinerary(Box::new(it)));

    ui.label(
        RichText::new(tr("Stay-Length Itineraries", locale))
            .strong()
            .size(22.0)
            .color(pal.accent),
    );
    ui.label(
        RichText::new(tr(
            "Geographically clustered days (max 25 km radius per day), leg-by-leg travel times, Wikimedia photos, and direct Virtual Travel previews.",
            locale,
        ))
        .color(pal.muted),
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
                .color(pal.accent),
        );
        ui.separator();
        if ui
            .add_enabled(
                !photos.loading && !all_stops.is_empty(),
                egui::Button::new(if photos.loading {
                    "Loading photos..."
                } else {
                    tr("Load Waypoint Photos (Wikimedia)", locale)
                }),
            )
            .clicked()
        {
            photos.start_load_photos(engine, all_stops.clone());
        }
        let google_key = engine.google_maps_api_key();
        if ui
            .add_enabled(
                !photos.loading_routes
                    && google_key.is_some()
                    && itinerary.is_some()
                    && edition.is_some(),
                egui::Button::new(if photos.loading_routes {
                    "Fetching live times..."
                } else if google_key.is_some() {
                    tr("Live Transit/Walk Times (Google)", locale)
                } else {
                    "Live Transit Times (needs Google key)"
                }),
            )
            .clicked()
        {
            if let (Some(key), Some(it), Some(ed)) = (google_key, itinerary, edition) {
                photos.start_live_routes(key, it.clone(), ed.clone());
            }
        }
        if !photos.status.is_empty() {
            ui.label(RichText::new(&photos.status).small().color(pal.ok));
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
            .color(pal.ok),
    );
    if !itin.coverage_note.is_empty() {
        ui.label(RichText::new(&itin.coverage_note).color(pal.accent));
    }
    ui.add_space(4.0);

    egui::ScrollArea::vertical()
        .id_salt("itinerary_days_scroll")
        .show(ui, |ui| {
            for day in &itin.days {
                egui::Frame::NONE
                    .fill(pal.card_bg)
                    .stroke(egui::Stroke::new(1.0, pal.border))
                    .inner_margin(10.0)
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(&day.title)
                                    .size(18.0)
                                    .strong()
                                    .color(pal.accent),
                            );
                            if day.transfer_km > 0.5 {
                                ui.label(
                                    RichText::new(format!(
                                        "| Transfer: ~{:.1} km (~{})",
                                        day.transfer_km,
                                        format_duration_minutes(day.transfer_minutes)
                                    ))
                                    .color(pal.ok),
                                );
                            }
                        });
                        ui.label(RichText::new(&day.note).size(14.0).color(pal.muted));
                        ui.add_space(6.0);

                        for (idx, wp_id) in day.waypoint_ids.iter().enumerate() {
                            if let Some(w) = all_stops.iter().find(|s| &s.id == wp_id) {
                                ui.horizontal_top(|ui| {
                                    let size = Vec2::new(112.0, 74.0);
                                    let visible = ui.is_rect_visible(egui::Rect::from_min_size(
                                        ui.cursor().min,
                                        size,
                                    ));
                                    let tex =
                                        photos.textures.get(&w.id).map(|t| t.id()).or_else(|| {
                                            if visible {
                                                vault.ensure(
                                                    ui.ctx(),
                                                    engine,
                                                    &w.id,
                                                    &w.name,
                                                    w.lat,
                                                    w.lon,
                                                )
                                            } else {
                                                None
                                            }
                                        });
                                    draw_photo_slot(ui, tex, vault.is_loading(&w.id), size, &pal);
                                    ui.add_space(8.0);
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
                                            if ui
                                                .small_button(tr("Visit in Virtual Travel", locale))
                                                .clicked()
                                            {
                                                action = Some(ItineraryAction::VisitVirtual {
                                                    lat: w.lat,
                                                    lon: w.lon,
                                                    name: w.name.clone(),
                                                });
                                            }
                                            if ui.small_button(tr("Show on Map", locale)).clicked()
                                            {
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
                                                    .color(pal.muted),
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
                                    .color(pal.ok),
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
                    .color(pal.muted),
                );
            }
            ui.add_space(6.0);
            ui.label(
                RichText::new(tr("Practical", locale))
                    .size(15.0)
                    .strong()
                    .color(pal.accent),
            );
            let practical_text = travelcraft_baedeker::pack_i18n::localized_practical(
                &itin.country_code,
                locale.code(),
            )
            .unwrap_or(&itin.practical_tip);
            ui.label(practical_text);
        });

    action
}
