//! Full editorial Waypoint Dossier page.
//!
//! Renders a structured, magazine-style view for any `ChronoWaypoint`:
//! hero photo (Wikimedia/Wikipedia, cached in SQLite), era & GPS pills,
//! full narrative + optional Wikipedia essay, 2x2 detail cards (Sensory
//! Atmosphere, Transit & Nearby Stops, Visitor Practicals, Culinary Heritage),
//! and one-click actions (Virtual Travel, Map, Sight Chat, Nearby).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke, Vec2};
use travelcraft_baedeker::{transit_blob_for_sight, ChronoWaypoint};
use travelcraft_core::i18n::AppLocale;
use travelcraft_core::i18n_pages::tr;
use travelcraft_core::planner::{estimate_leg, format_duration_minutes};
use travelcraft_core::wander::LiveWanderTransport;
use travelcraft_core::TravelCraftEngine;

use crate::wander_view::decode_image_to_color;

use crate::skins::{palette_from_ui, SkinPalette};

pub enum WaypointDossierAction {
    ShowOnMap,
    VisitVirtual { lat: f64, lon: f64, name: String },
    OpenSightChat,
    OpenNearby,
    SelectWaypoint(String),
}

type EnrichRx = Receiver<(String, Result<(Vec<u8>, String), String>)>;

#[derive(Default)]
pub struct WaypointDossierState {
    photos: HashMap<String, egui::TextureHandle>,
    wiki_essays: HashMap<String, String>,
    pending: Option<EnrichRx>,
    loading_for: Option<String>,
    status: String,
}

impl WaypointDossierState {
    fn poll(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.pending.take() else {
            return;
        };
        match rx.try_recv() {
            Ok((wp_id, Ok((bytes, extract)))) => {
                self.loading_for = None;
                if let Ok(img) = decode_image_to_color(&bytes) {
                    let handle = ctx.load_texture(
                        format!("wp-hero-{wp_id}"),
                        img,
                        egui::TextureOptions::LINEAR,
                    );
                    self.photos.insert(wp_id.clone(), handle);
                }
                if !extract.trim().is_empty() {
                    self.wiki_essays.insert(wp_id, extract);
                }
                self.status =
                    "Loaded Wikimedia hero photo & Wikipedia essay (cached locally).".into();
            }
            Ok((_wp_id, Err(e))) => {
                self.loading_for = None;
                self.status = format!("Could not load photo/essay: {e}");
            }
            Err(TryRecvError::Empty) => {
                self.pending = Some(rx);
                ctx.request_repaint_after(std::time::Duration::from_millis(80));
            }
            Err(TryRecvError::Disconnected) => {
                self.loading_for = None;
                self.status = "Media loader disconnected.".into();
            }
        }
    }

    fn start_enrich(&mut self, engine: &TravelCraftEngine, wp: &ChronoWaypoint) {
        if self.loading_for.is_some() {
            return;
        }
        let db_path = engine.db_path().map(PathBuf::from);
        let wp_id = wp.id.clone();
        let wp_name = wp.name.clone();
        let lat = wp.lat;
        let lon = wp.lon;
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        self.loading_for = Some(wp_id.clone());
        self.status = format!("Fetching Wikimedia photo & Wikipedia background for {wp_name}...");
        std::thread::spawn(move || {
            let res = (|| -> Result<(Vec<u8>, String), String> {
                let eng = match db_path {
                    Some(p) => TravelCraftEngine::open(p).map_err(|e| e.to_string())?,
                    None => TravelCraftEngine::new_in_memory().map_err(|e| e.to_string())?,
                };
                let transport = LiveWanderTransport::new().map_err(|e| e.to_string())?;
                match eng
                    .fetch_place_photo_with(&wp_id, &wp_name, lat, lon, &transport)
                    .map_err(|e| e.to_string())?
                {
                    Some((bytes, _mime, extract)) => Ok((bytes, extract)),
                    None => Err("No Wikimedia photo found for this landmark.".into()),
                }
            })();
            let _ = tx.send((wp_id, res));
        });
    }
}

fn format_year(year_ad: i32) -> String {
    if year_ad < 0 {
        format!("{} BC", -year_ad)
    } else {
        format!("{year_ad} AD")
    }
}

pub fn ui_waypoint_dossier(
    ui: &mut egui::Ui,
    engine: &TravelCraftEngine,
    wp: &ChronoWaypoint,
    all_waypoints: &[ChronoWaypoint],
    state: &mut WaypointDossierState,
    locale: AppLocale,
) -> Option<WaypointDossierAction> {
    state.poll(ui.ctx());
    let pal = palette_from_ui(ui);
    let mut action: Option<WaypointDossierAction> = None;

    egui::ScrollArea::vertical()
        .id_salt("waypoint_dossier_scroll")
        .show(ui, |ui| {
            // 1. Hero Header Card
            egui::Frame::NONE
                .fill(pal.card_bg)
                .stroke(Stroke::new(1.5, pal.accent))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(16.0)
                .show(ui, |ui| {
                    ui.horizontal_top(|ui| {
                        // Hero photo slot (left)
                        let photo_size = Vec2::new(260.0, 174.0);
                        if let Some(tex) = state.photos.get(&wp.id) {
                            ui.add(
                                egui::Image::new((tex.id(), photo_size))
                                    .corner_radius(CornerRadius::same(8)),
                            );
                        } else {
                            let (rect, _) =
                                ui.allocate_exact_size(photo_size, egui::Sense::hover());
                            ui.painter().rect_filled(
                                rect,
                                CornerRadius::same(8),
                                pal.input_bg,
                            );
                            ui.painter().rect_stroke(
                                rect,
                                CornerRadius::same(8),
                                Stroke::new(1.0, pal.border),
                                egui::StrokeKind::Inside,
                            );
                            ui.painter().text(
                                rect.center(),
                                egui::Align2::CENTER_CENTER,
                                if state.loading_for.as_deref() == Some(wp.id.as_str()) {
                                    "Loading Wikimedia photo..."
                                } else {
                                    "No photo cached yet\nClick 'Load Photo & Essay'"
                                },
                                egui::FontId::proportional(13.0),
                                pal.muted,
                            );
                        }

                        ui.add_space(14.0);

                        // Title, metadata pills, and primary actions (right)
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&wp.name).size(26.0).strong().color(pal.accent));
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                pill(ui, &pal, &format_year(wp.year_ad), pal.accent);
                                pill(ui, &pal, &wp.region, pal.ok);
                                pill(
                                    ui,
                                    &pal,
                                    &format!("{:.4} N, {:.4} E", wp.lat, wp.lon),
                                    pal.muted,
                                );
                                pill(ui, &pal, &wp.sensory_profile.architectural_era, pal.warn);
                            });

                            ui.add_space(10.0);
                            ui.horizontal_wrapped(|ui| {
                                if ui
                                    .button(tr(
                                        "Visit in Virtual Travel (Street View / VR)",
                                        locale,
                                    ))
                                    .clicked()
                                {
                                    action = Some(WaypointDossierAction::VisitVirtual {
                                        lat: wp.lat,
                                        lon: wp.lon,
                                        name: wp.name.clone(),
                                    });
                                }
                                if ui.button(tr("Show on Map", locale)).clicked() {
                                    action = Some(WaypointDossierAction::ShowOnMap);
                                }
                                if ui.button(tr("Ask Sight Chat", locale)).clicked() {
                                    action = Some(WaypointDossierAction::OpenSightChat);
                                }
                                if ui.button(tr("Nearby (OSM)", locale)).clicked() {
                                    action = Some(WaypointDossierAction::OpenNearby);
                                }
                            });
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                let is_loading = state.loading_for.is_some();
                                if ui
                                    .add_enabled(
                                        !is_loading,
                                        egui::Button::new(if is_loading {
                                            "Loading Wikimedia photo & essay..."
                                        } else {
                                            tr("Load Photo & Wikipedia Essay", locale)
                                        }),
                                    )
                                    .clicked()
                                {
                                    state.start_enrich(engine, wp);
                                }
                                if !state.status.is_empty() {
                                    ui.label(RichText::new(&state.status).small().color(pal.ok));
                                }
                            });
                        });
                    });
                });

            ui.add_space(12.0);

            // 2. Editorial Historical Narrative + Wikipedia Essay
            section_card(
                ui,
                &pal,
                tr("Historical Narrative & Chrono Context", locale),
                pal.accent,
                |ui| {
                ui.label(
                    RichText::new(&wp.historic_narrative)
                        .size(16.0)
                        .color(pal.text),
                );

                // Chronological context within edition
                let mut sorted: Vec<&ChronoWaypoint> = all_waypoints.iter().collect();
                sorted.sort_by_key(|w| w.year_ad);
                if let Some(pos) = sorted.iter().position(|w| w.id == wp.id) {
                    ui.add_space(8.0);
                    let rank_note = format!(
                        "Chronological order in this edition: #{} of {} ({}).",
                        pos + 1,
                        sorted.len(),
                        format_year(wp.year_ad)
                    );
                    ui.label(RichText::new(rank_note).small().color(pal.ok));
                }

                if let Some(essay) = state.wiki_essays.get(&wp.id) {
                    ui.add_space(10.0);
                    ui.separator();
                    ui.label(
                        RichText::new(tr("Encyclopedic Background (Wikipedia)", locale))
                            .strong()
                            .color(pal.ok),
                    );
                    ui.add_space(4.0);
                    ui.label(RichText::new(essay).size(15.0).color(pal.muted));
                }
            });

            ui.add_space(12.0);

            // 3. 2x2 Detail Grid: Sensory Atmosphere | Transit & Connections
            ui.columns(2, |cols| {
                section_card(
                    &mut cols[0],
                    &pal,
                    tr("Sensory Atmosphere Profile", locale),
                    pal.ok,
                    |ui| {
                        kv_row(
                            ui,
                            &pal,
                            tr("Architectural Era", locale),
                            &wp.sensory_profile.architectural_era,
                        );
                        kv_row(
                            ui,
                            &pal,
                            tr("Acoustic Profile", locale),
                            &wp.sensory_profile.acoustic_profile,
                        );
                        kv_row(
                            ui,
                            &pal,
                            tr("Olfactory Notes", locale),
                            &wp.sensory_profile.olfactory_notes,
                        );
                        kv_row(
                            ui,
                            &pal,
                            tr("Light Condition", locale),
                            &wp.sensory_profile.light_condition,
                        );
                    },
                );

                section_card(
                    &mut cols[1],
                    &pal,
                    tr("Getting There & Nearby Waypoints", locale),
                    pal.accent,
                    |ui| {
                        let transit = transit_blob_for_sight(&wp.id);
                        ui.label(
                            RichText::new(tr("Transit orientation:", locale))
                                .strong()
                                .color(pal.ok),
                        );
                        ui.label(RichText::new(transit).small().color(pal.muted));
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new(tr("Nearest edition waypoints:", locale))
                                .strong()
                                .color(pal.ok),
                        );

                    let mut neighbors: Vec<(&ChronoWaypoint, f64, u32, String)> = all_waypoints
                        .iter()
                        .filter(|other| other.id != wp.id)
                        .map(|other| {
                            let leg = estimate_leg(wp, other);
                            (other, leg.distance_km, leg.duration_minutes, leg.mode)
                        })
                        .collect();
                    neighbors.sort_by(|a, b| a.1.total_cmp(&b.1));

                    for (other, km, mins, mode) in neighbors.into_iter().take(4) {
                        ui.horizontal_wrapped(|ui| {
                            if ui.small_button(&other.name).clicked() {
                                action = Some(WaypointDossierAction::SelectWaypoint(
                                    other.id.clone(),
                                ));
                            }
                            ui.label(
                                RichText::new(format!(
                                    "~{km:.1} km (~{} by {mode})",
                                    format_duration_minutes(mins)
                                ))
                                .small()
                                .color(pal.muted),
                            );
                        });
                    }
                });
            });

            ui.add_space(12.0);

            // 4. 2x2 Detail Grid (Row 2): Visitor Practicals | Culinary Heritage
            ui.columns(2, |cols| {
                section_card(
                    &mut cols[0],
                    &pal,
                    tr("Visitor Practicals & Timing", locale),
                    pal.warn,
                    |ui| {
                        ui.label(RichText::new(&wp.visitor_info).size(15.0).color(pal.text));
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Tip: Check seasonal hours locally; click 'Nearby (OSM)' above for live cafes, pharmacies, and drinking water around this coordinate.",
                            )
                            .small()
                            .color(pal.muted),
                        );
                    },
                );

                section_card(
                    &mut cols[1],
                    &pal,
                    tr("Culinary Heritage & Local Table", locale),
                    pal.accent,
                    |ui| {
                    if wp.culinary_specialty.is_empty() {
                        ui.label(RichText::new("No specialties catalogued yet.").color(pal.muted));
                    } else {
                        for dish in &wp.culinary_specialty {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("*").strong().color(pal.accent));
                                ui.label(RichText::new(dish).size(15.0).color(pal.text));
                            });
                        }
                    }
                });
            });
        });

    action
}

fn pill(ui: &mut egui::Ui, pal: &SkinPalette, text: &str, color: Color32) {
    egui::Frame::NONE
        .fill(pal.card_bg)
        .stroke(Stroke::new(1.0, color))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).small().color(color));
        });
}

fn section_card(
    ui: &mut egui::Ui,
    pal: &SkinPalette,
    title: &str,
    accent: Color32,
    body: impl FnOnce(&mut egui::Ui),
) {
    egui::Frame::NONE
        .fill(pal.card_bg)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(14.0)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new(title).size(16.0).strong().color(accent));
            ui.add_space(6.0);
            body(ui);
        });
}

fn kv_row(ui: &mut egui::Ui, pal: &SkinPalette, key: &str, val: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(format!("{key}:")).strong().color(pal.accent));
        ui.label(RichText::new(val).color(pal.muted));
    });
    ui.add_space(3.0);
}
