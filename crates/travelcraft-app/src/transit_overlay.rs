//! Transit overlay & click-a-stop departure board for TravelCraft's Street Map.
//!
//! Combines:
//! 1. Offline GTFS feeds loaded via `giscraft_core::transit` (colored route
//!    polylines, clickable stops, and instant offline scheduled departures).
//! 2. Live companion servers (`publictransport-mcp` / `gtfs-mcp`) for real-time
//!    departures & disruptions when configured under Settings -> Connections.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Stroke};
use giscraft_core::tiles;
use travelcraft_core::fleet::{transit_with, FleetBases, HttpFleet, TransitRequest};
use travelcraft_core::transit_map::{
    discover_local_gtfs_feeds, gtfs_feeds_dir, load_gtfs_overlay, TransitOverlay, TransitStop,
};

use crate::skins::palette_from_ui;

pub struct TransitMapState {
    pub enabled: bool,
    pub path_input: String,
    pub discovered: Vec<PathBuf>,
    discovered_once: bool,
    pub overlay: Option<TransitOverlay>,
    pub status: String,
    loading_feed: Option<Receiver<Result<TransitOverlay, String>>>,
    pub selected_stop_id: Option<String>,
    pub live_report: Option<String>,
    live_loading: Option<Receiver<Result<String, String>>>,
}

impl Default for TransitMapState {
    fn default() -> Self {
        Self {
            enabled: true,
            path_input: String::new(),
            discovered: Vec::new(),
            discovered_once: false,
            overlay: None,
            status: String::new(),
            loading_feed: None,
            selected_stop_id: None,
            live_report: None,
            live_loading: None,
        }
    }
}

impl TransitMapState {
    pub fn poll(&mut self, ctx: &egui::Context) {
        if !self.discovered_once {
            self.discovered_once = true;
            self.discovered = discover_local_gtfs_feeds();
        }
        if let Some(rx) = self.loading_feed.take() {
            match rx.try_recv() {
                Ok(Ok(ov)) => {
                    self.status = format!(
                        "Loaded {} ({} stops, {} routes, tz {})",
                        ov.feed_label,
                        ov.stops.len(),
                        ov.lines.len(),
                        ov.timezone
                    );
                    self.overlay = Some(ov);
                    self.selected_stop_id = None;
                    self.live_report = None;
                    ctx.request_repaint();
                }
                Ok(Err(e)) => {
                    self.status = format!("GTFS load failed: {e}");
                }
                Err(TryRecvError::Empty) => {
                    self.loading_feed = Some(rx);
                    ctx.request_repaint_after(std::time::Duration::from_millis(80));
                }
                Err(TryRecvError::Disconnected) => {
                    self.status = "GTFS loader stopped.".into();
                }
            }
        }
        if let Some(rx) = self.live_loading.take() {
            match rx.try_recv() {
                Ok(Ok(text)) => {
                    self.live_report = Some(text);
                    ctx.request_repaint();
                }
                Ok(Err(e)) => {
                    self.live_report = Some(format!("Live transit error: {e}"));
                }
                Err(TryRecvError::Empty) => {
                    self.live_loading = Some(rx);
                    ctx.request_repaint_after(std::time::Duration::from_millis(80));
                }
                Err(TryRecvError::Disconnected) => {
                    self.live_report = Some("Live transit worker stopped.".into());
                }
            }
        }
    }

    pub fn start_load_feed(&mut self, path: PathBuf) {
        if self.loading_feed.is_some() {
            return;
        }
        self.status = format!("Loading GTFS {}...", path.display());
        let (tx, rx) = mpsc::channel();
        self.loading_feed = Some(rx);
        std::thread::spawn(move || {
            let res = load_gtfs_overlay(&path).map_err(|e| e.to_string());
            let _ = tx.send(res);
        });
    }

    pub fn start_live_departures(&mut self, fleet: &FleetBases, stop: &TransitStop) {
        let has_live = fleet.url("publictransport").is_some();
        let has_gtfs = fleet.url("gtfs").is_some();
        if !has_live && !has_gtfs {
            self.live_report = None;
            return;
        }
        let op = if has_live { "live" } else { "departures" };
        let req = TransitRequest {
            operation: op.to_string(),
            query: Some(stop.name.clone()),
            stop_id: Some(stop.id.clone()),
            rbl: None,
            feed_id: None,
            limit: Some(8),
            sight_id: None,
        };
        let bases = fleet.clone();
        self.live_report = Some(format!("Fetching live departures for {}...", stop.name));
        let (tx, rx) = mpsc::channel();
        self.live_loading = Some(rx);
        std::thread::spawn(move || {
            let res = HttpFleet::new()
                .and_then(|http| transit_with(&req, &http, &bases))
                .map(|rep| {
                    serde_json::to_string_pretty(&rep).unwrap_or_else(|_| format!("{rep:?}"))
                })
                .map_err(|e| e.to_string());
            let _ = tx.send(res);
        });
    }
}

/// Compact transit overlay toolbar row for the Street Map.
pub fn ui_toolbar(ui: &mut egui::Ui, state: &mut TransitMapState, fleet: &FleetBases) {
    let pal = palette_from_ui(ui);
    state.poll(ui.ctx());

    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut state.enabled, "Transit overlay (GTFS)");

        if !state.discovered.is_empty() {
            let mut pick: Option<PathBuf> = None;
            egui::ComboBox::from_id_salt("street-map-gtfs-feeds")
                .selected_text(
                    state
                        .overlay
                        .as_ref()
                        .map(|o| o.feed_label.as_str())
                        .unwrap_or("Local GTFS feeds..."),
                )
                .show_ui(ui, |ui| {
                    for p in &state.discovered {
                        let lbl = p.file_name().and_then(|n| n.to_str()).unwrap_or("feed");
                        if ui.selectable_label(false, lbl).clicked() {
                            pick = Some(p.clone());
                        }
                    }
                });
            if let Some(p) = pick {
                state.path_input = p.display().to_string();
                state.start_load_feed(p);
            }
        }

        ui.add(
            egui::TextEdit::singleline(&mut state.path_input)
                .desired_width(220.0)
                .hint_text(format!(
                    "GTFS .zip or folder (or drop in {})",
                    gtfs_feeds_dir().display()
                )),
        );
        let busy = state.loading_feed.is_some();
        if ui
            .add_enabled(
                !busy && !state.path_input.trim().is_empty(),
                egui::Button::new("Load GTFS"),
            )
            .clicked()
        {
            let p = PathBuf::from(state.path_input.trim());
            state.start_load_feed(p);
        }
        if ui.small_button("Scan folder").clicked() {
            state.discovered = discover_local_gtfs_feeds();
            state.status = format!(
                "Found {} GTFS feed(s) in {}",
                state.discovered.len(),
                gtfs_feeds_dir().display()
            );
        }

        let live_ok = fleet.url("publictransport").is_some() || fleet.url("gtfs").is_some();
        if live_ok {
            ui.label(
                RichText::new("Live companion connected")
                    .small()
                    .color(pal.ok),
            );
        }
        if !state.status.is_empty() {
            ui.label(RichText::new(&state.status).small().color(pal.muted));
        }
    });
}

/// Paint GTFS route polylines and transit stops onto the Street Map painter.
/// Returns `true` if a transit stop was clicked (and selected).
#[allow(clippy::too_many_arguments)]
pub fn paint_overlay(
    painter: &egui::Painter,
    rect: Rect,
    cam_lng: f64,
    cam_lat: f64,
    cam_zoom: f32,
    state: &mut TransitMapState,
    fleet: &FleetBases,
    hover_pos: Option<Pos2>,
    clicked_pos: Option<Pos2>,
) -> bool {
    if !state.enabled {
        return false;
    }
    let Some(ref ov) = state.overlay else {
        return false;
    };
    let center = rect.center();
    let clip = painter.with_clip_rect(rect);

    // 1. Colored route polylines
    let line_width = ((cam_zoom - 10.0) * 0.45 + 2.0).clamp(1.8, 4.5);
    for line in &ov.lines {
        let [r, g, b] = line.color_rgb;
        let col = Color32::from_rgba_unmultiplied(r, g, b, 200);
        let pts: Vec<Pos2> = line
            .points
            .iter()
            .map(|&(lat, lon)| {
                let (x, y) =
                    tiles::project(lon, lat, cam_lng, cam_lat, cam_zoom, center.x, center.y);
                Pos2::new(x, y)
            })
            .collect();
        if pts.iter().any(|p| rect.contains(*p)) {
            clip.add(egui::Shape::line(pts, Stroke::new(line_width, col)));
        }
    }

    // 2. Transit stops (visible at zoom >= 12.2)
    let mut clicked_stop: Option<TransitStop> = None;
    let mut best_click_d2 = 14.0_f32 * 14.0_f32;
    let mut hover_stop: Option<(&TransitStop, Pos2)> = None;
    let mut best_hover_d2 = 12.0_f32 * 12.0_f32;

    if cam_zoom >= 12.2 {
        let radius = if cam_zoom >= 14.5 { 5.0 } else { 3.5 };
        for stop in &ov.stops {
            let (x, y) = tiles::project(
                stop.lon, stop.lat, cam_lng, cam_lat, cam_zoom, center.x, center.y,
            );
            let pos = Pos2::new(x, y);
            if !rect.contains(pos) {
                continue;
            }
            if let Some(cp) = clicked_pos {
                let d2 = pos.distance_sq(cp);
                if d2 < best_click_d2 {
                    best_click_d2 = d2;
                    clicked_stop = Some(stop.clone());
                }
            }
            if let Some(hp) = hover_pos {
                let d2 = pos.distance_sq(hp);
                if d2 < best_hover_d2 {
                    best_hover_d2 = d2;
                    hover_stop = Some((stop, pos));
                }
            }
            let is_sel = state.selected_stop_id.as_deref() == Some(stop.id.as_str());
            let [r, g, b] = stop.mode.default_rgb();
            let fill = Color32::from_rgb(r, g, b);
            clip.circle_filled(pos, if is_sel { radius + 2.5 } else { radius }, fill);
            clip.circle_stroke(
                pos,
                if is_sel { radius + 2.5 } else { radius },
                Stroke::new(if is_sel { 2.0 } else { 1.2 }, Color32::WHITE),
            );
            if is_sel || cam_zoom >= 15.2 {
                clip.text(
                    pos + egui::vec2(7.0, -7.0),
                    egui::Align2::LEFT_BOTTOM,
                    &stop.name,
                    FontId::proportional(11.5),
                    Color32::from_rgb(18, 22, 34),
                );
            }
        }
    }

    if let Some((stop, pos)) = hover_stop {
        let routes = if stop.route_names.is_empty() {
            String::new()
        } else {
            format!(" [{}]", stop.route_names.join(", "))
        };
        let label = format!("{}{routes}", stop.name);
        let galley = clip.layout_no_wrap(label, FontId::proportional(12.0), Color32::WHITE);
        let tip = Rect::from_min_size(
            pos + egui::vec2(10.0, -24.0),
            galley.size() + egui::vec2(10.0, 6.0),
        );
        clip.rect_filled(
            tip,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(15, 20, 32, 230),
        );
        clip.galley(tip.min + egui::vec2(5.0, 3.0), galley, Color32::WHITE);
    }

    if let Some(stop) = clicked_stop {
        state.selected_stop_id = Some(stop.id.clone());
        state.start_live_departures(fleet, &stop);
        return true;
    }
    false
}

/// Render the departure board card for the currently selected transit stop.
pub fn ui_stop_popup(ui: &mut egui::Ui, state: &mut TransitMapState, fleet: &FleetBases) {
    let Some(ref stop_id) = state.selected_stop_id.clone() else {
        return;
    };
    let (stop, tz, deps) = {
        let Some(ref ov) = state.overlay else {
            return;
        };
        let Some(stop) = ov.stops.iter().find(|s| &s.id == stop_id).cloned() else {
            return;
        };
        let now_secs = ov.current_local_secs();
        let deps = ov.next_departures(&stop.id, now_secs, 6);
        (stop, ov.timezone.clone(), deps)
    };
    let pal = palette_from_ui(ui);

    egui::Frame::NONE
        .fill(pal.card_bg)
        .stroke(Stroke::new(1.5, pal.accent))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(10.0)
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("{} ({})", stop.name, stop.mode.label()))
                        .strong()
                        .size(15.0)
                        .color(pal.accent),
                );
                if !stop.route_names.is_empty() {
                    ui.label(
                        RichText::new(format!("Lines: {}", stop.route_names.join(", ")))
                            .small()
                            .color(pal.ok),
                    );
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.small_button("Close").clicked() {
                        state.selected_stop_id = None;
                        state.live_report = None;
                    }
                    let has_live =
                        fleet.url("publictransport").is_some() || fleet.url("gtfs").is_some();
                    if has_live && ui.small_button("Refresh live").clicked() {
                        state.start_live_departures(fleet, &stop);
                    }
                });
            });

            if deps.is_empty() {
                ui.label(
                    RichText::new("No scheduled GTFS departures found for this stop.")
                        .small()
                        .color(pal.muted),
                );
            } else {
                ui.label(
                    RichText::new(format!("Offline GTFS Schedule ({tz}):"))
                        .small()
                        .strong()
                        .color(pal.text),
                );
                for d in &deps {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(&d.departure_hhmm)
                                .monospace()
                                .strong()
                                .color(pal.accent),
                        );
                        ui.label(RichText::new(&d.route_name).strong().color(pal.ok));
                        ui.label(RichText::new(format!("-> {}", d.headsign)).color(pal.text));
                        ui.label(
                            RichText::new(format!("(in {} min)", d.minutes_away))
                                .small()
                                .color(pal.muted),
                        );
                    });
                }
            }

            if let Some(ref live) = state.live_report {
                ui.separator();
                ui.label(
                    RichText::new("Live Companion Departures:")
                        .small()
                        .strong()
                        .color(pal.ok),
                );
                egui::ScrollArea::vertical()
                    .id_salt("stop_live_departures_scroll")
                    .max_height(110.0)
                    .show(ui, |ui| {
                        ui.label(RichText::new(live).monospace().small().color(pal.text));
                    });
            }
        });
}
