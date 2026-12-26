//! Real OpenStreetMap slippy-tile Chrono-Map for historical waypoints.
//!
//! Replaces the old stick-figure vector outline with live keyless OSM tiles
//! (cached on disk by `giscraft-core`), clean chronological route lines,
//! era-colored pins, click-to-select, and one-click Virtual Travel teleport.

use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use eframe::egui::{self, Color32, FontId, Pos2, Rect, RichText, Sense, Stroke, StrokeKind};
use giscraft_core::tiles::{self, Tile};
use travelcraft_baedeker::ChronoWaypoint;
use travelcraft_core::i18n::AppLocale;
use travelcraft_core::i18n_pages::tr;

const PAPER_BG: Color32 = Color32::from_rgb(232, 226, 214);
const GOLD: Color32 = Color32::from_rgb(255, 205, 105);
use crate::skins::palette_from_ui;
const MIST: Color32 = Color32::from_rgb(208, 228, 252);
const HUD_BG: Color32 = Color32::from_rgba_premultiplied(10, 16, 28, 225);

#[derive(Clone, Copy)]
struct Camera {
    lng: f64,
    lat: f64,
    zoom: f32,
}

struct PendingTile {
    key: String,
    rx: Receiver<Result<Vec<u8>, String>>,
}

pub enum ChronoMapAction {
    SelectWaypoint(String),
    VisitVirtual { lat: f64, lon: f64, name: String },
}

pub struct ChronoMapCanvas {
    /// Whole-country views, keyed by upper-case country code. Set from the
    /// country cartridge; AT and JP have a built-in fallback.
    homes: HashMap<String, Camera>,
    cams: HashMap<String, Camera>,
    /// City shortcuts per country: title and home view.
    cities: HashMap<String, Vec<(String, Camera)>>,
    textures: HashMap<String, egui::TextureHandle>,
    failed: HashSet<String>,
    fetching: Option<PendingTile>,
    tiles_blocked: bool,
    tile_note: String,
}

const WORLD: Camera = Camera {
    lng: 0.0,
    lat: 20.0,
    zoom: 5.0,
};

impl Default for ChronoMapCanvas {
    fn default() -> Self {
        let mut homes = HashMap::new();
        homes.insert(
            "AT".to_string(),
            Camera {
                lng: 14.3,
                lat: 47.7,
                zoom: 7.2,
            },
        );
        homes.insert(
            "JP".to_string(),
            Camera {
                lng: 137.4,
                lat: 35.4,
                zoom: 6.4,
            },
        );
        Self {
            homes,
            cams: HashMap::new(),
            cities: HashMap::new(),
            textures: HashMap::new(),
            failed: HashSet::new(),
            fetching: None,
            tiles_blocked: false,
            tile_note: String::new(),
        }
    }
}

impl ChronoMapCanvas {
    fn home(&self, country_code: &str) -> Camera {
        self.homes
            .get(&country_code.to_ascii_uppercase())
            .copied()
            .unwrap_or(WORLD)
    }

    fn cam_mut(&mut self, country_code: &str) -> &mut Camera {
        let home = self.home(country_code);
        self.cams
            .entry(country_code.to_ascii_uppercase())
            .or_insert(home)
    }

    /// Whole-country view and city shortcuts from the cartridges.
    pub fn set_country_extent(
        &mut self,
        country_code: &str,
        home: (f64, f64, f32),
        cities: Vec<(String, (f64, f64, f32))>,
    ) {
        let key = country_code.to_ascii_uppercase();
        let cam = |(lng, lat, zoom): (f64, f64, f32)| Camera {
            lng,
            lat,
            zoom: zoom.clamp(5.0, 16.0),
        };
        self.homes.insert(key.clone(), cam(home));
        self.cities
            .insert(key, cities.into_iter().map(|(t, h)| (t, cam(h))).collect());
    }

    pub fn center_on(&mut self, country_code: &str, lat: f64, lon: f64, zoom: f32) {
        let cam = self.cam_mut(country_code);
        cam.lat = lat;
        cam.lng = lon;
        cam.zoom = zoom.clamp(5.0, 16.0);
    }

    pub fn reset_country(&mut self, country_code: &str) {
        let home = self.home(country_code);
        self.cams.insert(country_code.to_ascii_uppercase(), home);
    }
}

fn format_year(year_ad: i32) -> String {
    if year_ad < 0 {
        format!("{} BC", -year_ad)
    } else {
        format!("{year_ad} AD")
    }
}

fn era_color(year_ad: i32) -> Color32 {
    if year_ad < 500 {
        Color32::from_rgb(214, 92, 68) // Ancient terracotta
    } else if year_ad < 1500 {
        Color32::from_rgb(66, 135, 245) // Medieval sapphire
    } else if year_ad < 1850 {
        Color32::from_rgb(46, 184, 134) // Early modern emerald
    } else {
        Color32::from_rgb(235, 175, 45) // Modern gold
    }
}

pub fn ui_chrono_map_tab(
    ui: &mut egui::Ui,
    canvas: &mut ChronoMapCanvas,
    country_code: &str,
    waypoints: &[ChronoWaypoint],
    selected_waypoint_id: Option<&str>,
    locale: AppLocale,
) -> Option<ChronoMapAction> {
    let pal = palette_from_ui(ui);
    let mut action: Option<ChronoMapAction> = None;

    ui.label(
        RichText::new(tr("Chrono-Cartographic Map (OpenStreetMap)", locale))
            .strong()
            .size(20.0)
            .color(pal.accent),
    );
    ui.label(
        RichText::new(tr(
            "Real OpenStreetMap tiles with chronological route corridors and era-colored waypoints. Drag to pan, scroll to zoom, click any pin to inspect.",
            locale,
        ))
        .color(pal.muted),
    );
    ui.add_space(4.0);

    let selected_wp = selected_waypoint_id
        .and_then(|id| waypoints.iter().find(|w| w.id == id))
        .or_else(|| waypoints.first());

    // Toolbar
    ui.horizontal_wrapped(|ui| {
        if ui.button("Zoom -").clicked() {
            let cam = canvas.cam_mut(country_code);
            cam.zoom = (cam.zoom - 1.0).clamp(5.0, 16.0);
        }
        if ui.button(tr("Fit Country", locale)).clicked() {
            canvas.reset_country(country_code);
        }
        if ui.button("Zoom +").clicked() {
            let cam = canvas.cam_mut(country_code);
            cam.zoom = (cam.zoom + 1.0).clamp(5.0, 16.0);
        }
        let z_now = canvas.cam_mut(country_code).zoom;
        ui.label(
            RichText::new(format!("Zoom {z_now:.1}"))
                .size(14.0)
                .color(pal.accent),
        );
        ui.separator();
        let shortcuts = canvas
            .cities
            .get(&country_code.to_ascii_uppercase())
            .cloned()
            .unwrap_or_default();
        for (title, cam) in shortcuts {
            if ui.button(title).clicked() {
                canvas.center_on(country_code, cam.lat, cam.lng, cam.zoom);
            }
        }
        if ui.button("Whole country").clicked() {
            canvas.reset_country(country_code);
        }
        if let Some(w) = selected_wp {
            ui.separator();
            if ui
                .button(tr("Visit Selected in Virtual Travel", locale))
                .clicked()
            {
                action = Some(ChronoMapAction::VisitVirtual {
                    lat: w.lat,
                    lon: w.lon,
                    name: w.name.clone(),
                });
            }
        }
    });

    ui.add_space(4.0);

    // Slippy map viewport
    let height = (ui.available_height() - 88.0).clamp(360.0, 560.0);
    let (response, painter) = ui.allocate_painter(
        egui::vec2(ui.available_width().max(320.0), height),
        Sense::click_and_drag(),
    );
    let rect = response.rect;
    painter.rect_filled(rect, 4.0, PAPER_BG);

    let mut cam = *canvas.cam_mut(country_code);
    let (scroll, zoom_factor, hover) = ui.input(|i| {
        (
            i.smooth_scroll_delta.y,
            i.zoom_delta(),
            i.pointer.hover_pos(),
        )
    });
    if response.hovered() {
        let anchor = hover.unwrap_or(rect.center());
        let target = if (zoom_factor - 1.0).abs() > 1e-4 {
            Some(cam.zoom + zoom_factor.log2().clamp(-2.0, 2.0))
        } else if scroll != 0.0 {
            Some(cam.zoom + scroll * 0.004)
        } else {
            None
        };
        if let Some(target) = target {
            let center = rect.center();
            let (glng, glat) = tiles::unproject(
                anchor.x, anchor.y, cam.lng, cam.lat, cam.zoom, center.x, center.y,
            );
            cam.zoom = target.clamp(5.0, 16.0);
            let (lng, lat) =
                tiles::recenter(glng, glat, anchor.x, anchor.y, center.x, center.y, cam.zoom);
            cam.lng = lng;
            cam.lat = lat;
        }
    }
    if response.dragged() {
        let d = response.drag_delta();
        let center = rect.center();
        let (lng, lat) = tiles::unproject(
            center.x - d.x,
            center.y - d.y,
            cam.lng,
            cam.lat,
            cam.zoom,
            center.x,
            center.y,
        );
        cam.lng = lng;
        cam.lat = lat;
    }

    paint_tiles(ui, canvas, &painter, rect, cam);

    // Project waypoints onto real OSM coordinates
    let center = rect.center();
    let projected: Vec<(&ChronoWaypoint, Pos2)> = waypoints
        .iter()
        .map(|w| {
            let (x, y) =
                tiles::project(w.lon, w.lat, cam.lng, cam.lat, cam.zoom, center.x, center.y);
            (w, egui::pos2(x, y))
        })
        .collect();

    // Clean route polyline (dark casing + gold inner line)
    if projected.len() >= 2 {
        let pts: Vec<Pos2> = projected.iter().map(|(_, p)| *p).collect();
        painter.add(egui::Shape::line(
            pts.clone(),
            Stroke::new(5.0, Color32::from_rgba_unmultiplied(12, 18, 30, 185)),
        ));
        painter.add(egui::Shape::line(
            pts,
            Stroke::new(2.5, Color32::from_rgb(235, 170, 40)),
        ));
    }

    // Hover & click detection
    let mut hovered_wp: Option<&ChronoWaypoint> = None;
    if let Some(pos) = hover {
        hovered_wp = projected
            .iter()
            .filter(|(_, p)| rect.contains(*p) && (*p - pos).length() <= 18.0)
            .min_by(|(_, a), (_, b)| (*a - pos).length().total_cmp(&(*b - pos).length()))
            .map(|(w, _)| *w);
    }
    if response.clicked() {
        if let Some(pos) = response.interact_pointer_pos() {
            if let Some((w, _)) = projected
                .iter()
                .filter(|(_, p)| rect.contains(*p) && (*p - pos).length() <= 20.0)
                .min_by(|(_, a), (_, b)| (*a - pos).length().total_cmp(&(*b - pos).length()))
            {
                action = Some(ChronoMapAction::SelectWaypoint(w.id.clone()));
            }
        }
    }

    // Draw chrono pins & readable dark capsules
    for (w, p) in &projected {
        if !rect.contains(*p) {
            continue;
        }
        let is_sel = selected_waypoint_id == Some(w.id.as_str());
        let is_hov = hovered_wp.is_some_and(|h| h.id == w.id);
        let col = if is_sel { GOLD } else { era_color(w.year_ad) };
        let r = if is_sel || is_hov { 9.5 } else { 7.0 };

        if is_sel || is_hov {
            painter.circle_filled(
                *p,
                r + 6.0,
                Color32::from_rgba_unmultiplied(255, 205, 105, 95),
            );
        }
        painter.circle_filled(*p, r, col);
        painter.circle_stroke(*p, r, Stroke::new(2.0, Color32::WHITE));

        // Label capsule
        let label = format!("[{}] {}", format_year(w.year_ad), w.name);
        let galley = painter.layout_no_wrap(label, FontId::proportional(12.0), Color32::WHITE);
        let l_center = *p + egui::vec2(0.0, -(r + 14.0));
        let l_rect = Rect::from_center_size(l_center, galley.size() + egui::vec2(10.0, 4.0));
        painter.rect_filled(l_rect, 4.0, HUD_BG);
        painter.rect_stroke(l_rect, 4.0, Stroke::new(1.2, col), StrokeKind::Inside);
        painter.galley(l_rect.min + egui::vec2(5.0, 2.0), galley, Color32::WHITE);
    }

    // Top-left cursor coordinates HUD
    if let Some(pos) = hover.filter(|p| rect.contains(*p)) {
        let (lon, lat) =
            tiles::unproject(pos.x, pos.y, cam.lng, cam.lat, cam.zoom, center.x, center.y);
        let hud = if let Some(w) = hovered_wp {
            format!(
                "{:.4} N, {:.4} E | {} ({}, {})",
                lat,
                lon,
                w.name,
                w.region,
                format_year(w.year_ad)
            )
        } else {
            format!("{:.4} N, {:.4} E", lat, lon)
        };
        let galley = painter.layout_no_wrap(hud, FontId::proportional(12.0), GOLD);
        let hud_rect = Rect::from_min_size(
            rect.min + egui::vec2(10.0, 10.0),
            galley.size() + egui::vec2(14.0, 6.0),
        );
        painter.rect_filled(hud_rect, 4.0, HUD_BG);
        painter.galley(hud_rect.min + egui::vec2(7.0, 3.0), galley, GOLD);
    }

    // Bottom-right OSM attribution
    let attr = if canvas.tile_note.is_empty() {
        "Map data: OpenStreetMap contributors (cached locally)"
    } else {
        canvas.tile_note.as_str()
    };
    let a_galley = painter.layout_no_wrap(attr.to_string(), FontId::proportional(11.0), MIST);
    let a_rect = Rect::from_min_size(
        egui::pos2(
            rect.max.x - a_galley.size().x - 16.0,
            rect.max.y - a_galley.size().y - 10.0,
        ),
        a_galley.size() + egui::vec2(10.0, 4.0),
    );
    painter.rect_filled(a_rect, 3.0, HUD_BG);
    painter.galley(a_rect.min + egui::vec2(5.0, 2.0), a_galley, MIST);

    *canvas.cam_mut(country_code) = cam;

    // Selected waypoint compact footer
    if let Some(w) = selected_wp {
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!(
                    "{} ({}, {})",
                    w.name,
                    w.region,
                    format_year(w.year_ad)
                ))
                .strong()
                .color(pal.accent),
            );
            ui.label(
                RichText::new(format!("| {}", w.historic_narrative))
                    .small()
                    .color(pal.muted),
            );
        });
    }

    action
}

fn paint_tiles(
    ui: &mut egui::Ui,
    canvas: &mut ChronoMapCanvas,
    painter: &egui::Painter,
    rect: Rect,
    cam: Camera,
) {
    poll_fetch(ui, canvas);
    let template = tiles::tile_url_template();
    let tile_z = (cam.zoom.floor() as i64).clamp(0, 19) as u8;
    let center = rect.center();
    let (west, north) = tiles::unproject(
        rect.min.x, rect.min.y, cam.lng, cam.lat, cam.zoom, center.x, center.y,
    );
    let (east, south) = tiles::unproject(
        rect.max.x, rect.max.y, cam.lng, cam.lat, cam.zoom, center.x, center.y,
    );
    let list = match tiles::bbox_to_tiles(west, south, east, north, tile_z) {
        Ok(list) => list,
        Err(err) => {
            canvas.tile_note = format!("Tiles: {err}");
            return;
        }
    };
    let mut started = false;
    for tile in list {
        let key = format!(
            "{}:{}:{}:{}",
            tiles::template_key(&template),
            tile.z,
            tile.x,
            tile.y
        );
        if !canvas.textures.contains_key(&key) {
            if let Some(png) = read_cached_tile(tile, &template) {
                store_png(ui, canvas, &key, tile, &png);
            }
        }
        if let Some(handle) = canvas.textures.get(&key) {
            paint_one(painter, rect, cam, tile, handle);
            continue;
        }
        if canvas.failed.contains(&key)
            || canvas.tiles_blocked
            || started
            || canvas.fetching.is_some()
        {
            continue;
        }
        start_fetch(canvas, tile, &key, &template);
        started = true;
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(80));
    }
}

fn poll_fetch(ui: &mut egui::Ui, canvas: &mut ChronoMapCanvas) {
    let Some(pending) = canvas.fetching.take() else {
        return;
    };
    match pending.rx.try_recv() {
        Ok(Ok(png)) => {
            store_png(ui, canvas, &pending.key, tile_from_key(&pending.key), &png);
            ui.ctx().request_repaint();
        }
        Ok(Err(err)) => {
            canvas.failed.insert(pending.key);
            canvas.tiles_blocked = true;
            canvas.tile_note = format!("OSM tiles offline ({err}).");
        }
        Err(TryRecvError::Empty) => {
            canvas.fetching = Some(pending);
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(80));
        }
        Err(TryRecvError::Disconnected) => {
            canvas.tiles_blocked = true;
            canvas.tile_note = "Tile worker stopped.".into();
        }
    }
}

fn start_fetch(canvas: &mut ChronoMapCanvas, tile: Tile, key: &str, template: &str) {
    let (tx, rx) = mpsc::channel();
    let template = template.to_string();
    std::thread::spawn(move || {
        let res = tiles::fetch_tile_png_as(tile, &template).map_err(|e| e.to_string());
        let _ = tx.send(res);
    });
    canvas.fetching = Some(PendingTile {
        key: key.to_string(),
        rx,
    });
}

fn store_png(ui: &mut egui::Ui, canvas: &mut ChronoMapCanvas, key: &str, tile: Tile, png: &[u8]) {
    if let Ok((w, h, rgba)) = tiles::decode_png_rgba(png) {
        let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
        let handle = ui.ctx().load_texture(
            format!("chrono-tile-{}-{}-{}", tile.z, tile.x, tile.y),
            image,
            egui::TextureOptions::LINEAR,
        );
        canvas.textures.insert(key.to_string(), handle);
    } else {
        canvas.failed.insert(key.to_string());
    }
}

fn read_cached_tile(tile: Tile, template: &str) -> Option<Vec<u8>> {
    let mut path = std::env::temp_dir();
    path.push("giscraft-tiles");
    path.push(tiles::template_key(template));
    path.push(format!("{}_{}_{}.png", tile.z, tile.x, tile.y));
    let bytes = std::fs::read(path).ok()?;
    if bytes.is_empty() {
        None
    } else {
        Some(bytes)
    }
}

fn tile_from_key(key: &str) -> Tile {
    let mut parts = key.rsplit(':');
    let y = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let x = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let z = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    Tile { z, x, y }
}

fn paint_one(
    painter: &egui::Painter,
    rect: Rect,
    cam: Camera,
    tile: Tile,
    handle: &egui::TextureHandle,
) {
    let (min_lng, min_lat, max_lng, max_lat) = tiles::tile_bounds(tile);
    let center = rect.center();
    let (x0, y0) = tiles::project(
        min_lng, max_lat, cam.lng, cam.lat, cam.zoom, center.x, center.y,
    );
    let (x1, y1) = tiles::project(
        max_lng, min_lat, cam.lng, cam.lat, cam.zoom, center.x, center.y,
    );
    painter.image(
        handle.id(),
        Rect::from_two_pos(egui::pos2(x0, y0), egui::pos2(x1, y1)),
        Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)),
        Color32::WHITE,
    );
}
