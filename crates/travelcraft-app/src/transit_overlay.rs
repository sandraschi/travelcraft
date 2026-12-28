//! Transit overlay, point-to-point GTFS router, one-click feed downloader,
//! and click-a-stop departure board for TravelCraft's Street Map.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Stroke};
use giscraft_core::tiles;
use travelcraft_core::cities::CityPlace;
use travelcraft_core::fleet::{transit_with, FleetBases, HttpFleet, TransitRequest};
use travelcraft_core::transit_map::{
    discover_local_gtfs_feeds, download_gtfs_feed, fetch_live_stops_overlay, gtfs_feeds_dir,
    known_feed_for_city, load_gtfs_overlay, ActiveVehicle, PlannedTransitTrip, TransitOverlay,
    TransitStop,
};

use crate::skins::palette_from_ui;

pub struct TransitMapState {
    pub enabled: bool,
    pub show_vehicles: bool,
    pub last_vehicle_count: usize,
    pub path_input: String,
    pub discovered: Vec<PathBuf>,
    discovered_once: bool,
    pub overlay: Option<TransitOverlay>,
    pub status: String,
    loading_feed: Option<Receiver<Result<TransitOverlay, String>>>,
    downloading_feed: Option<Receiver<Result<PathBuf, String>>>,
    pub selected_stop_id: Option<String>,
    pub live_report: Option<String>,
    live_loading: Option<Receiver<Result<String, String>>>,
    // Point-to-point GTFS route planner
    pub route_from_id: String,
    pub route_to_id: String,
    pub planned_trip: Option<PlannedTransitTrip>,
    pub route_error: Option<String>,
}

impl Default for TransitMapState {
    fn default() -> Self {
        Self {
            enabled: true,
            show_vehicles: true,
            last_vehicle_count: 0,
            path_input: String::new(),
            discovered: Vec::new(),
            discovered_once: false,
            overlay: None,
            status: String::new(),
            loading_feed: None,
            downloading_feed: None,
            selected_stop_id: None,
            live_report: None,
            live_loading: None,
            route_from_id: String::new(),
            route_to_id: String::new(),
            planned_trip: None,
            route_error: None,
        }
    }
}

impl TransitMapState {
    pub fn has_bottom_card(&self) -> bool {
        self.selected_stop_id.is_some() || self.planned_trip.is_some() || self.route_error.is_some()
    }

    pub fn poll(&mut self, ctx: &egui::Context) {
        if !self.discovered_once {
            self.discovered_once = true;
            self.discovered = discover_local_gtfs_feeds();
        }
        if let Some(rx) = self.downloading_feed.take() {
            match rx.try_recv() {
                Ok(Ok(saved_path)) => {
                    self.discovered = discover_local_gtfs_feeds();
                    self.path_input = saved_path.display().to_string();
                    self.start_load_feed(saved_path);
                    ctx.request_repaint();
                }
                Ok(Err(e)) => {
                    self.status = format!("GTFS download failed: {e}");
                }
                Err(TryRecvError::Empty) => {
                    self.downloading_feed = Some(rx);
                    ctx.request_repaint_after(std::time::Duration::from_millis(120));
                }
                Err(TryRecvError::Disconnected) => {
                    self.status = "GTFS downloader stopped.".into();
                }
            }
        }
        if let Some(rx) = self.loading_feed.take() {
            match rx.try_recv() {
                Ok(Ok(ov)) => {
                    let router_tag = if ov.supports_routing() {
                        "routing ready"
                    } else {
                        "stops only"
                    };
                    self.status = format!(
                        "Loaded {} ({} stops, {} routes, {router_tag})",
                        ov.feed_label,
                        ov.stops.len(),
                        ov.lines.len(),
                    );
                    self.overlay = Some(ov);
                    self.selected_stop_id = None;
                    self.live_report = None;
                    self.planned_trip = None;
                    self.route_error = None;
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

    pub fn start_download_feed(&mut self, url: &'static str, filename: &'static str, label: &str) {
        if self.downloading_feed.is_some() || self.loading_feed.is_some() {
            return;
        }
        self.status = format!("Downloading {label} GTFS...");
        let (tx, rx) = mpsc::channel();
        self.downloading_feed = Some(rx);
        std::thread::spawn(move || {
            let res = download_gtfs_feed(url, filename).map_err(|e| e.to_string());
            let _ = tx.send(res);
        });
    }

    pub fn start_live_stops(&mut self, fleet: &FleetBases, city_title: &str) {
        if self.loading_feed.is_some() {
            return;
        }
        let bases = fleet.clone();
        let query = city_title.to_string();
        self.status = format!("Querying gtfs-mcp stops for {query}...");
        let (tx, rx) = mpsc::channel();
        self.loading_feed = Some(rx);
        std::thread::spawn(move || {
            let res = fetch_live_stops_overlay(&bases, &query).map_err(|e| e.to_string());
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

/// Compact transit overlay toolbar + A-to-B GTFS router row for the Street Map.
pub fn ui_toolbar(
    ui: &mut egui::Ui,
    state: &mut TransitMapState,
    fleet: &FleetBases,
    city_id: &str,
    city_title: &str,
    places: &[CityPlace],
) {
    let pal = palette_from_ui(ui);
    state.poll(ui.ctx());

    let busy = state.loading_feed.is_some() || state.downloading_feed.is_some();

    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut state.enabled, "Transit overlay (GTFS)");
        if state.overlay.is_some() {
            ui.checkbox(
                &mut state.show_vehicles,
                format!("Live vehicles ({})", state.last_vehicle_count),
            );
        }

        if let Some(known) = known_feed_for_city(city_id) {
            let target = gtfs_feeds_dir().join(known.filename);
            if target.exists() {
                let loaded = state
                    .overlay
                    .as_ref()
                    .is_some_and(|o| o.feed_label == known.filename);
                if !loaded
                    && ui
                        .add_enabled(!busy, egui::Button::new(format!("Load {}", known.label)))
                        .clicked()
                {
                    state.path_input = target.display().to_string();
                    state.start_load_feed(target);
                }
            } else if ui
                .add_enabled(
                    !busy,
                    egui::Button::new(format!("Download {} GTFS", known.label)),
                )
                .clicked()
            {
                state.start_download_feed(known.url, known.filename, known.label);
            }
        }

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
                .desired_width(190.0)
                .hint_text(format!("GTFS .zip ({})", gtfs_feeds_dir().display())),
        );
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
        if ui.small_button("Scan").clicked() {
            state.discovered = discover_local_gtfs_feeds();
            state.status = format!(
                "Found {} GTFS feed(s) in {}",
                state.discovered.len(),
                gtfs_feeds_dir().display()
            );
        }
        if fleet.url("gtfs").is_some()
            && ui
                .add_enabled(!busy, egui::Button::new("Live Stops (gtfs-mcp)"))
                .clicked()
        {
            state.start_live_stops(fleet, city_title);
        }
        if !state.status.is_empty() {
            ui.label(RichText::new(&state.status).small().color(pal.muted));
        }
    });

    // Point-to-point GTFS transit route planner (shown whenever an offline GTFS router is loaded)
    let can_route = state
        .overlay
        .as_ref()
        .is_some_and(TransitOverlay::supports_routing);
    if can_route && places.len() >= 2 {
        if !places.iter().any(|p| p.id == state.route_from_id) {
            state.route_from_id = places[0].id.clone();
        }
        if !places.iter().any(|p| p.id == state.route_to_id) {
            state.route_to_id = places[1].id.clone();
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Transit route:")
                    .small()
                    .strong()
                    .color(pal.accent),
            );
            let from_name = places
                .iter()
                .find(|p| p.id == state.route_from_id)
                .map(|p| p.name.as_str())
                .unwrap_or("From...");
            egui::ComboBox::from_id_salt("transit-route-from")
                .selected_text(from_name)
                .show_ui(ui, |ui| {
                    for p in places {
                        ui.selectable_value(&mut state.route_from_id, p.id.clone(), &p.name);
                    }
                });
            ui.label("->");
            let to_name = places
                .iter()
                .find(|p| p.id == state.route_to_id)
                .map(|p| p.name.as_str())
                .unwrap_or("To...");
            egui::ComboBox::from_id_salt("transit-route-to")
                .selected_text(to_name)
                .show_ui(ui, |ui| {
                    for p in places {
                        ui.selectable_value(&mut state.route_to_id, p.id.clone(), &p.name);
                    }
                });
            if ui.button("Plan Transit").clicked() {
                if let (Some(a), Some(b), Some(ov)) = (
                    places.iter().find(|p| p.id == state.route_from_id),
                    places.iter().find(|p| p.id == state.route_to_id),
                    state.overlay.as_ref(),
                ) {
                    match ov.plan_trip(&a.name, a.lat, a.lon, &b.name, b.lat, b.lon, None) {
                        Ok(trip) => {
                            state.planned_trip = Some(trip);
                            state.route_error = None;
                        }
                        Err(e) => {
                            state.planned_trip = None;
                            state.route_error = Some(e.to_string());
                        }
                    }
                }
            }
            if (state.planned_trip.is_some() || state.route_error.is_some())
                && ui.small_button("Clear route").clicked()
            {
                state.planned_trip = None;
                state.route_error = None;
            }
        });
    }
}

/// Paint GTFS route polylines, planned A-to-B trip legs, and clickable stops.
/// Returns `true` if a transit stop was clicked (and selected).
#[allow(clippy::too_many_arguments)]
pub fn paint_overlay(
    ctx: &egui::Context,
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

    // 1. Background GTFS route polylines (dimmed slightly when a planned trip is highlighted)
    let base_alpha = if state.planned_trip.is_some() {
        90
    } else {
        195
    };
    let line_width = ((cam_zoom - 10.0) * 0.45 + 2.0).clamp(1.8, 4.5);
    for line in &ov.lines {
        let [r, g, b] = line.color_rgb;
        let col = Color32::from_rgba_unmultiplied(r, g, b, base_alpha);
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

    // 2. Highlighted planned transit trip (bold colored ride legs with white casing)
    if let Some(ref trip) = state.planned_trip {
        for leg in &trip.legs {
            let pts: Vec<Pos2> = leg
                .points_lat_lon
                .iter()
                .map(|&(lat, lon)| {
                    let (x, y) =
                        tiles::project(lon, lat, cam_lng, cam_lat, cam_zoom, center.x, center.y);
                    Pos2::new(x, y)
                })
                .collect();
            if pts.len() < 2 {
                continue;
            }
            if leg.is_walk {
                clip.add(egui::Shape::line(
                    pts,
                    Stroke::new(3.0, Color32::from_rgba_unmultiplied(70, 82, 102, 220)),
                ));
            } else {
                let [r, g, b] = leg.color_rgb;
                clip.add(egui::Shape::line(
                    pts.clone(),
                    Stroke::new(7.5, Color32::WHITE),
                ));
                clip.add(egui::Shape::line(
                    pts,
                    Stroke::new(5.0, Color32::from_rgb(r, g, b)),
                ));
            }
        }
    }

    // 3. Transit stops (visible at zoom >= 12.2)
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

    // 4. Near-real-time interpolated GTFS vehicles (smoothly gliding toward next station)
    let mut hover_vehicle: Option<(ActiveVehicle, Pos2)> = None;
    let mut best_veh_d2 = 16.0_f32 * 16.0_f32;
    if state.show_vehicles {
        let (west, north) = tiles::unproject(
            rect.min.x, rect.min.y, cam_lng, cam_lat, cam_zoom, center.x, center.y,
        );
        let (east, south) = tiles::unproject(
            rect.max.x, rect.max.y, cam_lng, cam_lat, cam_zoom, center.x, center.y,
        );
        let now_secs = ov.current_local_secs_f64();
        let vehicles = ov.active_vehicles(now_secs, Some((south, north, west, east)), 180);
        state.last_vehicle_count = vehicles.len();
        if !vehicles.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_secs(1));
        }

        for veh in vehicles {
            let (x, y) = tiles::project(
                veh.lon, veh.lat, cam_lng, cam_lat, cam_zoom, center.x, center.y,
            );
            let pos = Pos2::new(x, y);
            if !rect.contains(pos) {
                continue;
            }
            let [r, g, b] = veh.color_rgb;
            let fill = Color32::from_rgb(r, g, b);

            // Directional pointer tip in travel direction
            let dir = egui::vec2(veh.bearing_rad.sin(), -veh.bearing_rad.cos());
            let perp = egui::vec2(-dir.y, dir.x);
            let tip = pos + dir * 13.0;
            let base_l = pos + dir * 4.0 + perp * 4.5;
            let base_r = pos + dir * 4.0 - perp * 4.5;
            clip.add(egui::Shape::convex_polygon(
                vec![tip, base_l, base_r],
                fill,
                Stroke::new(1.0, Color32::WHITE),
            ));

            // Compact line badge pill
            let short: String = veh.route_name.chars().take(5).collect();
            let galley = clip.layout_no_wrap(short, FontId::proportional(10.5), Color32::WHITE);
            let pill_size = galley.size() + egui::vec2(8.0, 4.0);
            let pill_rect = Rect::from_center_size(pos, pill_size);
            clip.rect_filled(pill_rect, CornerRadius::same(5), fill);
            clip.rect_stroke(
                pill_rect,
                CornerRadius::same(5),
                Stroke::new(1.5, Color32::WHITE),
                egui::StrokeKind::Outside,
            );
            clip.galley(pill_rect.min + egui::vec2(4.0, 2.0), galley, Color32::WHITE);

            if let Some(hp) = hover_pos {
                let d2 = pos.distance_sq(hp);
                if d2 < best_veh_d2 {
                    best_veh_d2 = d2;
                    hover_vehicle = Some((veh, pos));
                }
            }
        }
    } else {
        state.last_vehicle_count = 0;
    }

    if let Some((veh, pos)) = hover_vehicle {
        let eta = if veh.secs_to_next_stop >= 60 {
            format!(
                "{}m {:02}s",
                veh.secs_to_next_stop / 60,
                veh.secs_to_next_stop % 60
            )
        } else {
            format!("{}s", veh.secs_to_next_stop)
        };
        let label = format!(
            "{} -> {} | Next: {} in {eta} ({})",
            veh.route_name, veh.headsign, veh.next_stop_name, veh.next_arrival_hhmm
        );
        let galley = clip.layout_no_wrap(label, FontId::proportional(12.0), Color32::WHITE);
        let tip = Rect::from_min_size(
            pos + egui::vec2(12.0, -28.0),
            galley.size() + egui::vec2(10.0, 6.0),
        );
        clip.rect_filled(
            tip,
            CornerRadius::same(4),
            Color32::from_rgba_unmultiplied(12, 18, 30, 240),
        );
        clip.galley(tip.min + egui::vec2(5.0, 3.0), galley, Color32::WHITE);
    } else if let Some((stop, pos)) = hover_stop {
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

/// Render the planned A-to-B transit trip card and/or clicked stop departure board.
pub fn ui_bottom_cards(ui: &mut egui::Ui, state: &mut TransitMapState, fleet: &FleetBases) {
    let pal = palette_from_ui(ui);

    if let Some(ref err) = state.route_error {
        ui.label(RichText::new(err).small().color(pal.danger));
    }

    if let Some(trip) = state.planned_trip.clone() {
        egui::Frame::NONE
            .fill(pal.card_bg)
            .stroke(Stroke::new(1.5, pal.ok))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(10.0)
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} -> {} | {} - {} ({} min)",
                            trip.from_label,
                            trip.to_label,
                            trip.depart_hhmm,
                            trip.arrive_hhmm,
                            trip.total_minutes
                        ))
                        .strong()
                        .size(15.0)
                        .color(pal.ok),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("Close route").clicked() {
                            state.planned_trip = None;
                        }
                    });
                });
                for leg in &trip.legs {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(
                            RichText::new(format!("{} - {}", leg.depart_hhmm, leg.arrive_hhmm))
                                .monospace()
                                .small()
                                .color(pal.muted),
                        );
                        let col = if leg.is_walk {
                            pal.muted
                        } else {
                            let [r, g, b] = leg.color_rgb;
                            Color32::from_rgb(r, g, b)
                        };
                        ui.label(RichText::new(&leg.label).strong().color(col));
                        ui.label(RichText::new(&leg.detail).small().color(pal.text));
                    });
                }
            });
    }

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

    ui.add_space(4.0);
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
