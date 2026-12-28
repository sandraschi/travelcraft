//! Native egui Virtual Travel ("Wander") tab.
//!
//! Supports curated global presets, arbitrary address teleportation, drag-to-pan
//! heading/pitch controls, street-step walking, starring, 1-5 ranking, notes,
//! and an on-demand local Web / Pico WebXR viewer.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use eframe::egui::{self, Color32, RichText, Sense, Vec2};
use travelcraft_core::i18n::AppLocale;
use travelcraft_core::i18n_pages::tr;
use travelcraft_core::wander::{
    step_coords, LiveWanderTransport, StreetViewFrameMeta, VirtualPlace, WanderFilter, WanderSort,
};
use travelcraft_core::wander_web::WanderWebServer;
use travelcraft_core::TravelCraftEngine;

use crate::skins::palette_from_ui;

type FrameRx = Receiver<Result<(Vec<u8>, StreetViewFrameMeta), String>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ViewerMode {
    #[default]
    DesktopNative,
    DesktopBrowser,
    PicoVrLan,
}

pub struct WanderPanel {
    pub query_input: String,
    pub filter: WanderFilter,
    pub sort: WanderSort,
    pub places: Vec<VirtualPlace>,
    pub selected_id: Option<String>,
    pub heading: f64,
    pub pitch: f64,
    pub fov: f64,
    pub cur_lat: f64,
    pub cur_lon: f64,
    pub notes_draft: String,
    notes_for_id: Option<String>,
    texture: Option<egui::TextureHandle>,
    frame_meta: Option<StreetViewFrameMeta>,
    pub status: String,
    loading_frame: bool,
    loading_jump: bool,
    pending_frame: Option<FrameRx>,
    pending_jump: Option<Receiver<Result<VirtualPlace, String>>>,
    drag_dirty: bool,
    pub viewer_mode: ViewerMode,
    web_server: Option<WanderWebServer>,
    initialized: bool,
}

impl Default for WanderPanel {
    fn default() -> Self {
        Self {
            query_input: String::new(),
            filter: WanderFilter::All,
            sort: WanderSort::Rating,
            places: Vec::new(),
            selected_id: None,
            heading: 0.0,
            pitch: 0.0,
            fov: 90.0,
            cur_lat: 48.8049,
            cur_lon: 2.1204,
            notes_draft: String::new(),
            notes_for_id: None,
            texture: None,
            frame_meta: None,
            status: "Pick a destination or enter any address (e.g. Hollabrunn Pfarrgasse 4)."
                .into(),
            loading_frame: false,
            loading_jump: false,
            pending_frame: None,
            pending_jump: None,
            drag_dirty: false,
            viewer_mode: ViewerMode::DesktopNative,
            web_server: None,
            initialized: false,
        }
    }
}

impl WanderPanel {
    pub fn refresh_list(&mut self, engine: &TravelCraftEngine) {
        if let Ok(list) = engine.wander_list(self.filter, self.sort) {
            self.places = list;
        }
    }

    /// Select a destination, sync camera + notes, and kick off an async Street View / photo fetch.
    pub fn select_place(&mut self, engine: &TravelCraftEngine, place: &VirtualPlace) {
        self.selected_id = Some(place.id.clone());
        self.cur_lat = place.lat;
        self.cur_lon = place.lon;
        self.heading = place.heading;
        self.pitch = place.pitch;
        self.fov = place.fov;
        self.notes_draft = place.notes.clone();
        self.notes_for_id = Some(place.id.clone());
        let _ = engine.wander_set_active_id(&place.id);
        self.status = format!("Loading view for {}...", place.name);
        self.start_fetch_frame(engine, place.clone());
    }

    /// Teleport directly from an itinerary waypoint or map click.
    pub fn jump_to_coords(&mut self, engine: &TravelCraftEngine, lat: f64, lon: f64, label: &str) {
        if let Ok(place) = engine.wander_jump_coords_with(lat, lon, Some(label), None) {
            self.refresh_list(engine);
            self.select_place(engine, &place);
        }
    }

    fn start_fetch_frame(&mut self, engine: &TravelCraftEngine, mut place: VirtualPlace) {
        place.lat = self.cur_lat;
        place.lon = self.cur_lon;
        let heading = self.heading;
        let pitch = self.pitch;
        let fov = self.fov;
        let db_path = engine.db_path().map(PathBuf::from);
        let (tx, rx) = mpsc::channel();
        self.pending_frame = Some(rx);
        self.loading_frame = true;
        std::thread::spawn(move || {
            let res = (|| -> Result<(Vec<u8>, StreetViewFrameMeta), String> {
                let eng = match db_path {
                    Some(p) => TravelCraftEngine::open(p).map_err(|e| e.to_string())?,
                    None => TravelCraftEngine::new_in_memory().map_err(|e| e.to_string())?,
                };
                let transport = LiveWanderTransport::new().map_err(|e| e.to_string())?;
                let frame = eng
                    .wander_fetch_view_with(&place, heading, pitch, fov, &transport)
                    .map_err(|e| e.to_string())?;
                Ok((frame.bytes, frame.meta))
            })();
            let _ = tx.send(res);
        });
    }

    fn start_jump_query(&mut self, engine: &TravelCraftEngine, query: String) {
        let db_path = engine.db_path().map(PathBuf::from);
        let (tx, rx) = mpsc::channel();
        self.pending_jump = Some(rx);
        self.loading_jump = true;
        self.status = format!("Geocoding '{query}'...");
        std::thread::spawn(move || {
            let res = (|| -> Result<VirtualPlace, String> {
                let eng = match db_path {
                    Some(p) => TravelCraftEngine::open(p).map_err(|e| e.to_string())?,
                    None => TravelCraftEngine::new_in_memory().map_err(|e| e.to_string())?,
                };
                let transport = LiveWanderTransport::new().map_err(|e| e.to_string())?;
                eng.wander_jump_query_with(&query, &transport)
                    .map_err(|e| e.to_string())
            })();
            let _ = tx.send(res);
        });
    }

    fn poll_async(&mut self, ctx: &egui::Context, engine: &TravelCraftEngine) {
        if let Some(rx) = self.pending_jump.take() {
            match rx.try_recv() {
                Ok(Ok(place)) => {
                    self.loading_jump = false;
                    self.refresh_list(engine);
                    self.select_place(engine, &place);
                }
                Ok(Err(e)) => {
                    self.loading_jump = false;
                    self.status = format!("Jump failed: {e}");
                }
                Err(TryRecvError::Empty) => {
                    self.pending_jump = Some(rx);
                    ctx.request_repaint_after(std::time::Duration::from_millis(80));
                }
                Err(TryRecvError::Disconnected) => {
                    self.loading_jump = false;
                    self.status = "Jump worker disconnected.".into();
                }
            }
        }

        if let Some(rx) = self.pending_frame.take() {
            match rx.try_recv() {
                Ok(Ok((bytes, meta))) => {
                    self.loading_frame = false;
                    match decode_image_to_color(&bytes) {
                        Ok(img) => {
                            let handle = ctx.load_texture(
                                format!(
                                    "wander-frame-{:.4}-{:.4}-{:.0}",
                                    meta.lat, meta.lon, meta.heading
                                ),
                                img,
                                egui::TextureOptions::LINEAR,
                            );
                            self.texture = Some(handle);
                            self.status = format!(
                                "{} | heading {:.0} deg, pitch {:.0} deg, fov {:.0}",
                                meta.attribution, meta.heading, meta.pitch, meta.fov
                            );
                            self.frame_meta = Some(meta);
                        }
                        Err(e) => {
                            self.status = format!("Image decode failed: {e}");
                        }
                    }
                }
                Ok(Err(e)) => {
                    self.loading_frame = false;
                    self.status = e;
                }
                Err(TryRecvError::Empty) => {
                    self.pending_frame = Some(rx);
                    ctx.request_repaint_after(std::time::Duration::from_millis(80));
                }
                Err(TryRecvError::Disconnected) => {
                    self.loading_frame = false;
                    self.status = "View fetch disconnected.".into();
                }
            }
        }
    }
}

/// Decode JPEG, PNG, or WebP bytes into an `egui::ColorImage`.
pub fn decode_image_to_color(bytes: &[u8]) -> Result<egui::ColorImage, String> {
    let dyn_img = image::load_from_memory(bytes).map_err(|e| e.to_string())?;
    let rgba = dyn_img.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        size,
        rgba.as_raw(),
    ))
}

/// Render the Virtual Travel ("Wander") tab.
pub fn ui_wander_tab(
    ui: &mut egui::Ui,
    engine: &TravelCraftEngine,
    panel: &mut WanderPanel,
    locale: AppLocale,
) -> Option<(f64, f64, String)> {
    if !panel.initialized {
        panel.initialized = true;
        panel.refresh_list(engine);
        if panel.selected_id.is_none() {
            if let Some(first) = panel.places.first().cloned() {
                panel.selected_id = Some(first.id.clone());
                panel.cur_lat = first.lat;
                panel.cur_lon = first.lon;
                panel.heading = first.heading;
                panel.pitch = first.pitch;
                panel.fov = first.fov;
                panel.notes_draft = first.notes.clone();
                panel.notes_for_id = Some(first.id.clone());
                if engine.is_persistent() {
                    panel.start_fetch_frame(engine, first);
                }
            }
        }
    }

    panel.poll_async(ui.ctx(), engine);
    let pal = palette_from_ui(ui);

    let mut open_on_map: Option<(f64, f64, String)> = None;

    // Top Jump & WebXR Bar
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(tr("Virtual Travel (Wander)", locale))
                .strong()
                .size(18.0)
                .color(pal.accent),
        );
        ui.separator();
        let edit = ui.add(
            egui::TextEdit::singleline(&mut panel.query_input)
                .desired_width(280.0)
                .hint_text("Hollabrunn Pfarrgasse 4, Machu Picchu..."),
        );
        let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        let jump_clicked = ui
            .add_enabled(!panel.loading_jump, egui::Button::new(tr("Jump", locale)))
            .clicked();
        if (enter || jump_clicked) && !panel.query_input.trim().is_empty() {
            let q = panel.query_input.trim().to_string();
            panel.start_jump_query(engine, q);
        }
        if ui.button(tr("Surprise Me", locale)).clicked() {
            if let Ok(place) = engine.wander_random(None) {
                panel.refresh_list(engine);
                panel.select_place(engine, &place);
            }
        }
        ui.separator();
        ui.label(RichText::new(tr("Viewer:", locale)).strong().color(pal.muted));
        let mut target_mode: Option<ViewerMode> = None;
        for (mode, lbl) in [
            (ViewerMode::DesktopNative, "Desktop (egui)"),
            (ViewerMode::DesktopBrowser, "Browser (60fps)"),
            (ViewerMode::PicoVrLan, "Pico VR (LAN)"),
        ] {
            if ui
                .selectable_label(panel.viewer_mode == mode, tr(lbl, locale))
                .clicked()
            {
                target_mode = Some(mode);
            }
        }
        if let Some(next_mode) = target_mode {
            if next_mode != panel.viewer_mode {
                if let Some(mut srv) = panel.web_server.take() {
                    srv.stop();
                }
                match next_mode {
                    ViewerMode::DesktopNative => {
                        panel.viewer_mode = ViewerMode::DesktopNative;
                        panel.status = "Desktop native mode active (local web viewer stopped).".into();
                    }
                    ViewerMode::DesktopBrowser => {
                        let db = engine.db_path().map(PathBuf::from);
                        match WanderWebServer::start(db, false) {
                            Ok(srv) => {
                                let url = format!("{}?mode=desktop", srv.local_url);
                                panel.status = format!("Desktop Browser mode active: {url}");
                                ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                                panel.web_server = Some(srv);
                                panel.viewer_mode = ViewerMode::DesktopBrowser;
                            }
                            Err(e) => {
                                panel.status = format!("Browser viewer start failed: {e}");
                            }
                        }
                    }
                    ViewerMode::PicoVrLan => {
                        let db = engine.db_path().map(PathBuf::from);
                        match WanderWebServer::start(db, true) {
                            Ok(srv) => {
                                panel.status = match &srv.lan_url {
                                    Some(lan) => format!(
                                        "Pico VR LAN active! Open {lan}?mode=vr in PICO Browser (auto-syncs with Desktop)."
                                    ),
                                    None => format!(
                                        "Pico VR server started on {}?mode=vr (LAN IP not detected).",
                                        srv.local_url
                                    ),
                                };
                                panel.web_server = Some(srv);
                                panel.viewer_mode = ViewerMode::PicoVrLan;
                            }
                            Err(e) => {
                                panel.status = format!("Pico VR server start failed: {e}");
                            }
                        }
                    }
                }
            }
        }
    });

    if let Some(ref srv) = panel.web_server {
        ui.horizontal_wrapped(|ui| match panel.viewer_mode {
            ViewerMode::PicoVrLan => {
                let vr_url = srv
                    .lan_url
                    .as_ref()
                    .map(|u| format!("{u}?mode=vr"))
                    .unwrap_or_else(|| format!("{}?mode=vr", srv.local_url));
                ui.label(
                    RichText::new("Pico Headset URL:")
                        .color(pal.accent)
                        .strong(),
                );
                ui.hyperlink(&vr_url);
                if ui.small_button("Copy Pico URL").clicked() {
                    ui.ctx().copy_text(vr_url.clone());
                    panel.status = format!("Copied Pico URL: {vr_url}");
                }
                ui.label(
                    RichText::new(
                        "(Click any place on Desktop to teleport your Pico automatically)",
                    )
                    .small()
                    .color(pal.ok),
                );
            }
            ViewerMode::DesktopBrowser => {
                let desk_url = format!("{}?mode=desktop", srv.local_url);
                ui.label(RichText::new("Desktop Browser URL:").color(pal.ok).strong());
                ui.hyperlink(&desk_url);
            }
            ViewerMode::DesktopNative => {}
        });
    }

    let has_google = engine.has_google_maps_api_key();
    ui.horizontal_wrapped(|ui| {
        if has_google {
            ui.label(RichText::new("Imagery: Google Street View active (live)").color(pal.ok));
        } else {
            ui.label(
                RichText::new(
                    "Imagery: Keyless mode (KartaView + Wikimedia). Add a Google Maps API key in Settings for full Street View & indoor photospheres.",
                )
                .color(pal.muted)
                .small(),
            );
        }
    });
    ui.separator();

    let current_place = panel
        .selected_id
        .as_deref()
        .and_then(|id| panel.places.iter().find(|p| p.id == id).cloned())
        .or_else(|| {
            panel
                .selected_id
                .as_deref()
                .and_then(|id| engine.wander_get(id).ok())
        });

    ui.columns(3, |cols| {
        // Left column: destination list, filters, ranking
        egui::Frame::NONE
            .fill(pal.card_bg)
            .stroke(egui::Stroke::new(1.0, pal.border))
            .inner_margin(8.0)
            .show(&mut cols[0], |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (lbl, f) in [
                        ("All", WanderFilter::All),
                        ("Presets", WanderFilter::Presets),
                        ("Starred", WanderFilter::Starred),
                        ("Top", WanderFilter::TopRated),
                        ("Visited", WanderFilter::Visited),
                    ] {
                        if ui
                            .selectable_label(panel.filter == f, tr(lbl, locale))
                            .clicked()
                        {
                            panel.filter = f;
                            panel.refresh_list(engine);
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr("Sort:", locale));
                    for (lbl, s) in [
                        ("Rank", WanderSort::Rating),
                        ("Visits", WanderSort::Visits),
                        ("A-Z", WanderSort::Name),
                        ("Recent", WanderSort::Recent),
                    ] {
                        if ui.selectable_label(panel.sort == s, lbl).clicked() {
                            panel.sort = s;
                            panel.refresh_list(engine);
                        }
                    }
                });
                ui.separator();

                let mut clicked_place: Option<VirtualPlace> = None;
                let mut toggle_star: Option<(String, bool)> = None;
                egui::ScrollArea::vertical()
                    .id_salt("wander_dest_list")
                    .max_height(460.0)
                    .show(ui, |ui| {
                        for p in &panel.places {
                            let is_sel = panel.selected_id.as_deref() == Some(p.id.as_str());
                            let frame_stroke = if is_sel {
                                egui::Stroke::new(2.0, pal.accent)
                            } else {
                                egui::Stroke::new(1.0, pal.border)
                            };
                            egui::Frame::NONE
                                .stroke(frame_stroke)
                                .inner_margin(6.0)
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let star_lbl = if p.starred { "[*]" } else { "[ ]" };
                                        if ui.small_button(star_lbl).clicked() {
                                            toggle_star = Some((p.id.clone(), !p.starred));
                                        }
                                        if ui
                                            .selectable_label(
                                                is_sel,
                                                RichText::new(&p.name).strong(),
                                            )
                                            .clicked()
                                        {
                                            clicked_place = Some(p.clone());
                                        }
                                    });
                                    let stars = if p.rating > 0 {
                                        format!(" | {}/5", p.rating)
                                    } else {
                                        String::new()
                                    };
                                    ui.label(
                                        RichText::new(format!(
                                            "{} - {}{} (visits: {})",
                                            p.country, p.category, stars, p.visit_count
                                        ))
                                        .small()
                                        .color(pal.muted),
                                    );
                                });
                            ui.add_space(4.0);
                        }
                    });
                if let Some((id, next)) = toggle_star {
                    let _ = engine.wander_star(&id, next);
                    panel.refresh_list(engine);
                }
                if let Some(p) = clicked_place {
                    let updated = engine.wander_record_visit(&p.id).unwrap_or(p);
                    panel.refresh_list(engine);
                    panel.select_place(engine, &updated);
                }
            });

        // Middle column: interactive Street View / Panorama viewport + camera controls
        egui::Frame::NONE
            .fill(pal.card_bg)
            .stroke(egui::Stroke::new(1.0, pal.border))
            .inner_margin(8.0)
            .show(&mut cols[1], |ui| {
                let avail = Vec2::new(ui.available_width().max(260.0), 320.0);
                let (rect, resp) = ui.allocate_exact_size(avail, Sense::click_and_drag());
                ui.painter().rect_filled(rect, 4.0, pal.input_bg);

                if let Some(ref tex) = panel.texture {
                    let tex_size = tex.size_vec2();
                    let scale = (rect.width() / tex_size.x).min(rect.height() / tex_size.y);
                    let draw_size = tex_size * scale;
                    let draw_rect = egui::Rect::from_center_size(rect.center(), draw_size);
                    ui.painter().image(
                        tex.id(),
                        draw_rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                } else {
                    ui.painter().text(
                        rect.center(),
                        egui::Align2::CENTER_CENTER,
                        if panel.loading_frame {
                            "Loading Street View..."
                        } else {
                            "Click 'Load View' or select a destination"
                        },
                        egui::FontId::proportional(15.0),
                        pal.muted,
                    );
                }

                // Drag to pan heading/pitch
                if resp.dragged() {
                    let d = resp.drag_delta();
                    panel.heading = (panel.heading - f64::from(d.x) * 0.45).rem_euclid(360.0);
                    panel.pitch = (panel.pitch + f64::from(d.y) * 0.30).clamp(-75.0, 75.0);
                    panel.drag_dirty = true;
                }
                if resp.drag_stopped() && panel.drag_dirty {
                    panel.drag_dirty = false;
                    if let Some(ref p) = current_place {
                        let _ = engine.wander_update_camera(
                            &p.id,
                            panel.cur_lat,
                            panel.cur_lon,
                            panel.heading,
                            panel.pitch,
                            panel.fov,
                            None,
                        );
                        panel.start_fetch_frame(engine, p.clone());
                    }
                }
                if resp.hovered() {
                    let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                    if scroll.abs() > 1.0 {
                        panel.fov = (panel.fov - f64::from(scroll) * 0.15).clamp(25.0, 115.0);
                    }
                }

                ui.add_space(6.0);
                let mut refetch = false;
                ui.horizontal_wrapped(|ui| {
                    if ui.button(tr("Load View", locale)).clicked() {
                        refetch = true;
                    }
                    if ui.button(tr("<- Left", locale)).clicked() {
                        panel.heading = (panel.heading - 45.0).rem_euclid(360.0);
                        refetch = true;
                    }
                    if ui.button(tr("Right ->", locale)).clicked() {
                        panel.heading = (panel.heading + 45.0).rem_euclid(360.0);
                        refetch = true;
                    }
                    if ui.button(tr("Step Forward", locale)).clicked() {
                        let (nlat, nlon) =
                            step_coords(panel.cur_lat, panel.cur_lon, panel.heading, 25.0);
                        panel.cur_lat = nlat;
                        panel.cur_lon = nlon;
                        refetch = true;
                    }
                    if ui.button(tr("Step Back", locale)).clicked() {
                        let (nlat, nlon) = step_coords(
                            panel.cur_lat,
                            panel.cur_lon,
                            (panel.heading + 180.0).rem_euclid(360.0),
                            25.0,
                        );
                        panel.cur_lat = nlat;
                        panel.cur_lon = nlon;
                        refetch = true;
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    for (lbl, h) in [("N", 0.0), ("E", 90.0), ("S", 180.0), ("W", 270.0)] {
                        if ui.small_button(lbl).clicked() {
                            panel.heading = h;
                            refetch = true;
                        }
                    }
                    ui.label(
                        RichText::new(format!(
                            "Hdg {:.0} deg | Pitch {:.0} deg | FOV {:.0}",
                            panel.heading, panel.pitch, panel.fov
                        ))
                        .small()
                        .color(pal.muted),
                    );
                });
                if refetch {
                    if let Some(ref p) = current_place {
                        let _ = engine.wander_update_camera(
                            &p.id,
                            panel.cur_lat,
                            panel.cur_lon,
                            panel.heading,
                            panel.pitch,
                            panel.fov,
                            None,
                        );
                        panel.start_fetch_frame(engine, p.clone());
                    }
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new(&panel.status)
                        .small()
                        .color(if panel.loading_frame {
                            pal.accent
                        } else {
                            pal.muted
                        }),
                );
            });

        // Right column: Place details, ranking, starring, notes
        egui::Frame::NONE
            .fill(pal.card_bg)
            .stroke(egui::Stroke::new(1.0, pal.border))
            .inner_margin(8.0)
            .show(&mut cols[2], |ui| {
                if let Some(p) = current_place {
                    if panel.notes_for_id.as_deref() != Some(p.id.as_str()) {
                        panel.notes_draft = p.notes.clone();
                        panel.notes_for_id = Some(p.id.clone());
                    }
                    ui.label(RichText::new(&p.name).strong().size(16.0).color(pal.accent));
                    ui.label(
                        RichText::new(format!(
                            "{} | {} | {:.5}, {:.5}",
                            p.country, p.category, panel.cur_lat, panel.cur_lon
                        ))
                        .small()
                        .color(pal.ok),
                    );
                    ui.add_space(6.0);

                    ui.horizontal_wrapped(|ui| {
                        let star_text = if p.starred {
                            tr("Unstar", locale)
                        } else {
                            tr("Star Destination", locale)
                        };
                        if ui.button(star_text).clicked() {
                            let _ = engine.wander_star(&p.id, !p.starred);
                            panel.refresh_list(engine);
                        }
                        if ui.button(tr("Show on Map", locale)).clicked() {
                            open_on_map = Some((panel.cur_lat, panel.cur_lon, p.name.clone()));
                        }
                    });

                    ui.horizontal(|ui| {
                        ui.label(tr("Rank:", locale));
                        for r in 1..=5u8 {
                            let lbl = if r <= p.rating {
                                format!("[{r}*]")
                            } else {
                                format!("{r}")
                            };
                            if ui.small_button(lbl).clicked() {
                                let _ = engine.wander_rate(&p.id, r);
                                panel.refresh_list(engine);
                            }
                        }
                        if p.rating > 0 && ui.small_button("Clear").clicked() {
                            let _ = engine.wander_rate(&p.id, 0);
                            panel.refresh_list(engine);
                        }
                    });

                    ui.separator();
                    egui::ScrollArea::vertical()
                        .id_salt("wander_desc_scroll")
                        .max_height(180.0)
                        .show(ui, |ui| {
                            ui.label(&p.description);
                        });
                    if let Some(ref wiki) = p.wiki_url {
                        ui.hyperlink_to(tr("Wikipedia article", locale), wiki);
                    }
                    ui.separator();
                    ui.label(RichText::new(tr("Personal Notes", locale)).strong());
                    ui.add(
                        egui::TextEdit::multiline(&mut panel.notes_draft)
                            .desired_rows(4)
                            .desired_width(f32::INFINITY),
                    );
                    if ui.button(tr("Save Notes", locale)).clicked()
                        && engine.wander_note(&p.id, &panel.notes_draft).is_ok()
                    {
                        panel.refresh_list(engine);
                        panel.status = format!("Saved notes for {}.", p.name);
                    }
                    if let Some(ref meta) = panel.frame_meta {
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(format!(
                                "Source: {} ({} bytes)",
                                meta.source, meta.byte_len
                            ))
                            .small()
                            .color(pal.muted),
                        );
                    }
                } else {
                    ui.label(RichText::new("No destination selected.").color(pal.danger));
                }
            });
    });

    open_on_map
}
