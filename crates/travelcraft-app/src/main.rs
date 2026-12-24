mod cartridge_view;
mod chat_dock;
mod city_map;
mod connections_view;
mod itinerary_view;
mod jobs;
mod kanban_view;
mod nearby_view;
mod settings_view;
mod transmigrate_view;
mod wander_view;
mod welcome;

use clap::Parser;
use serde_json::json;
use travelcraft_baedeker::{ChronoWaypoint, CountryEdition, RegionPack, StayItinerary};
use travelcraft_core::fleet::{transit_with, FleetBases, HttpFleet, TransitReport, TransitRequest};
use travelcraft_core::publish::{send_publication, HttpHub, PublishReceipt, INTEL_HUB_SETTING};
use travelcraft_core::{
    RouteOptimizationResult, SightLensResult, TravelCraftEngine, TravelJournalEntry,
};

#[derive(Parser, Debug)]
#[command(
    name = "travelcraft",
    about = "TravelCraft Sovereign Field Guide & Chrono-Cartography Studio"
)]
struct Args {
    #[arg(long)]
    smoke: bool,
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum HelpCenterTab {
    GetStarted,
    Usage,
    TipsAndTricks,
    PitfallsAndSafety,
    PlannedExtensions,
    Skills,
    ProjectDocs,
}

impl HelpCenterTab {
    fn label(self) -> &'static str {
        match self {
            Self::GetStarted => "Get Started",
            Self::Usage => "Usage (GUI, CLI & MCP)",
            Self::TipsAndTricks => "Tips & Tricks",
            Self::PitfallsAndSafety => "Pitfalls & Safety",
            Self::PlannedExtensions => "Planned Extensions",
            Self::Skills => "Bundled Skills",
            Self::ProjectDocs => "Project Files & Other Crafts",
        }
    }

    const ALL: [Self; 7] = [
        Self::GetStarted,
        Self::Usage,
        Self::TipsAndTricks,
        Self::PitfallsAndSafety,
        Self::PlannedExtensions,
        Self::Skills,
        Self::ProjectDocs,
    ];
}

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum ActiveDialog {
    CommandPalette,
    KeyboardShortcuts,
    HelpCenter(HelpCenterTab),
    LicensesNotices,
    About,
    Preferences,
    ImportRegionPack,
}

#[derive(Debug, PartialEq, Eq)]
enum ActiveViewTab {
    CityMap,
    Kanban,
    Cartridges,
    Notebook,
    ChronoMap,
    WaypointDetail,
    SensoryAtmosphere,
    RoutePlanner,
    Itineraries,
    SightLens,
    SightChat,
    Journal,
    Transit,
    Nearby,
    VirtualTravel,
    Transmigrate500,
    LlmSettings,
}

// Ultra-contrast ink/paper palette (pure black ink + paper white).
// All body text is pure white on near-black; secondary text >= 200 luminance;
// interactive strokes 2-3px; selection is gold-on-black.
const INK_BG: egui::Color32 = egui::Color32::from_rgb(5, 8, 16);
const CARD_BG: egui::Color32 = egui::Color32::from_rgb(14, 20, 34);
const INPUT_BG: egui::Color32 = egui::Color32::from_rgb(0, 0, 0);
const GOLD: egui::Color32 = egui::Color32::from_rgb(255, 205, 105);
const PAPER: egui::Color32 = egui::Color32::from_rgb(255, 255, 255);
const MIST: egui::Color32 = egui::Color32::from_rgb(208, 228, 252);
const TEAL: egui::Color32 = egui::Color32::from_rgb(130, 245, 210);
const ROSE: egui::Color32 = egui::Color32::from_rgb(255, 135, 135);
const LINE_BRIGHT: egui::Color32 = egui::Color32::from_rgb(90, 130, 185);

pub struct TravelCraftApp {
    engine: TravelCraftEngine,
    selected_country_code: String,
    selected_waypoint_id: Option<String>,
    selected_info_item_id: Option<String>,
    tree_search_query: String,
    active_tab: ActiveViewTab,
    status_msg: String,
    optimized_route: Option<RouteOptimizationResult>,

    // Vector projection map: WGS84 center, zoom factor, pan offset
    map_clng: f64,
    map_clat: f64,
    map_zoom: f32,
    map_pan: egui::Vec2,
    locale: travelcraft_core::i18n::AppLocale,

    // Itineraries by stay length.
    stay_days: u32,
    itinerary: Option<StayItinerary>,

    // SightLens capture flow.
    sight_photo_uri: String,
    sight_lat: String,
    sight_lon: String,
    sight_hint: String,
    sight_gps_source: String,
    sight_result: Option<SightLensResult>,
    sight_error: String,

    // Sight chat (text + voice) grounded in the info blob.
    chat_input: String,
    chat_model: String,
    chat_online: bool,
    chat_live_web: bool,
    chat_asr_path: String,
    chat_log: Vec<(String, String)>,
    chat_status: String,

    // Interactive Journal Input
    new_reflection: String,
    new_sensory_notes: String,
    journal_log: Vec<TravelJournalEntry>,

    transit_query: String,
    transit_stop_id: String,
    transit_report: String,

    // Standard Desktop UI Controls & Modals
    is_dark_theme: bool,
    active_dialog: Option<ActiveDialog>,
    command_palette_query: String,
    region_pack_json_input: String,
    chat_dock: chat_dock::ChatDockState,
    settings: settings_view::SettingsState,
    city_canvas: city_map::CityCanvas,
    kanban_draft: kanban_view::KanbanDraft,
    cartridge_studio: cartridge_view::CartridgeStudioState,
    nearby: nearby_view::NearbyPanel,
    wander: wander_view::WanderPanel,
    transmigrate: transmigrate_view::TransmigratePanel,
    itinerary_photos: itinerary_view::ItineraryPhotoState,
    welcome: welcome::WelcomeState,
    connections: connections_view::ConnectionsState,
    publish_job: jobs::Job<Result<PublishReceipt, String>>,
    transit_job: jobs::Job<Result<TransitReport, String>>,
    fleet: FleetBases,
}

impl TravelCraftApp {
    pub fn new() -> Result<Self, Box<dyn std::error::Error>> {
        let (engine, persist_note) = match TravelCraftEngine::open_default() {
            Ok(e) => (e, None),
            Err(err) => (
                TravelCraftEngine::new_in_memory()?,
                Some(format!(
                    "Journal NOT persisted, database unavailable: {err}"
                )),
            ),
        };
        Ok(Self::with_engine(engine, persist_note))
    }

    fn with_engine(engine: TravelCraftEngine, persist_note: Option<String>) -> Self {
        let initial_plan = engine.plan_optimized_route("JP").ok();
        let saved_model = engine.setting_get("chat_model").ok().flatten();
        let dark = engine
            .setting_get("theme")
            .ok()
            .flatten()
            .is_none_or(|v| v != "light");
        let chat_log = Self::load_chat(&engine);
        let journal_log = engine.list_journal(500).unwrap_or_default();
        let itinerary = engine.plan_itinerary("JP", 3).ok();
        let mut status_msg = persist_note.unwrap_or_else(|| {
            "Street maps of Vienna and Tokyo are ready. The trip board is under Kanban.".to_string()
        });
        if let Err(err) = engine.kanban_seed_cities() {
            status_msg = format!("{status_msg} Kanban seed failed: {err}");
        }

        let connections = connections_view::ConnectionsState::load(&engine);
        let fleet = FleetBases::load(&engine);
        let welcome = welcome::WelcomeState::load(engine.is_persistent());

        Self {
            engine,
            selected_country_code: "JP".to_string(),
            selected_waypoint_id: Some("jp_nihonbashi".to_string()),
            selected_info_item_id: None,
            tree_search_query: String::new(),
            active_tab: ActiveViewTab::CityMap,
            status_msg,
            optimized_route: initial_plan,
            map_clng: 139.7745,
            map_clat: 35.6840,
            map_zoom: 1.0,
            map_pan: egui::Vec2::ZERO,
            locale: travelcraft_core::i18n::AppLocale::default(),
            stay_days: 3,
            itinerary,
            sight_photo_uri: String::new(),
            sight_lat: String::new(),
            sight_lon: String::new(),
            sight_hint: String::new(),
            sight_gps_source: "manual".to_string(),
            sight_result: None,
            sight_error: String::new(),
            chat_input: String::new(),
            chat_model: saved_model.unwrap_or_else(|| "qwen2.5:7b".to_string()),
            chat_online: true,
            chat_live_web: false,
            chat_asr_path: String::new(),
            chat_log,
            chat_status: String::new(),
            new_reflection: String::new(),
            new_sensory_notes: String::new(),
            journal_log,
            transit_query: "Stephansplatz".to_string(),
            transit_stop_id: String::new(),
            transit_report: String::new(),

            is_dark_theme: dark,
            active_dialog: None,
            command_palette_query: String::new(),
            region_pack_json_input: String::new(),
            chat_dock: chat_dock::ChatDockState::default(),
            settings: settings_view::SettingsState::default(),
            city_canvas: city_map::CityCanvas::for_country("JP"),
            kanban_draft: kanban_view::KanbanDraft::default(),
            cartridge_studio: cartridge_view::CartridgeStudioState::default(),
            nearby: nearby_view::NearbyPanel::default(),
            wander: wander_view::WanderPanel::default(),
            transmigrate: transmigrate_view::TransmigratePanel::default(),
            itinerary_photos: itinerary_view::ItineraryPhotoState::default(),
            welcome,
            connections,
            publish_job: jobs::Job::default(),
            transit_job: jobs::Job::default(),
            fleet,
        }
    }

    fn load_chat(engine: &TravelCraftEngine) -> Vec<(String, String)> {
        let log = engine.chat_recent(200).unwrap_or_default();
        if log.is_empty() {
            vec![(
                "guide".to_string(),
                "Sight Chat ready. Identify a sight (e.g. caravaggio in the KHM), then ask anything - I answer from the info blob, map + transit context, or the local LLM when online.".to_string(),
            )]
        } else {
            log
        }
    }

    fn reload_journal(&mut self) {
        match self.engine.list_journal(500) {
            Ok(list) => self.journal_log = list,
            Err(e) => self.status_msg = format!("Journal reload failed: {e}"),
        }
    }

    fn save_setting(&mut self, key: &str, value: &str) {
        if let Err(e) = self.engine.setting_set(key, value) {
            self.status_msg = format!("Could not save setting {key}: {e}");
        }
    }

    fn toggle_theme(&mut self) {
        self.is_dark_theme = !self.is_dark_theme;
        let v = if self.is_dark_theme { "dark" } else { "light" };
        self.save_setting("theme", v);
    }
    fn current_country(&self) -> Option<CountryEdition> {
        self.engine.get_country(&self.selected_country_code).ok()
    }

    fn current_waypoint(&self) -> Option<ChronoWaypoint> {
        let country = self.current_country()?;
        let wp_id = self.selected_waypoint_id.as_deref()?;
        for route in &country.curated_routes {
            if let Some(w) = route.waypoints.iter().find(|w| w.id == wp_id) {
                return Some(w.clone());
            }
        }
        // Fallback: first waypoint of first route.
        country.curated_routes.first()?.waypoints.first().cloned()
    }

    fn all_waypoints_flat(&self) -> Vec<ChronoWaypoint> {
        self.current_country()
            .map(|c| {
                c.curated_routes
                    .into_iter()
                    .flat_map(|r| r.waypoints)
                    .collect()
            })
            .unwrap_or_default()
    }

    fn refresh_itinerary(&mut self) {
        self.itinerary = self
            .engine
            .plan_itinerary(&self.selected_country_code, self.stay_days)
            .ok();
    }

    /// Center the chrono-cartographic map on specific WGS84 coordinates.
    fn center_map_on(&mut self, lat: f64, lon: f64, zoom: f32) {
        self.map_zoom = zoom;
        let bbox = if self.selected_country_code == "AT" {
            (46.6, 49.2, 9.5, 17.5)
        } else {
            (33.0, 38.5, 131.0, 141.5)
        };
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 440.0));
        let base = project_coords(lat, lon, bbox, rect, egui::Vec2::ZERO, 1.0);
        let center = rect.center();
        self.map_pan = -(base - center) * zoom;
        self.map_clat = lat;
        self.map_clng = lon;
    }

    /// Open Vienna or Tokyo on the street map. Anywhere else falls back to
    /// the country sketch, which stays off the main tab row.
    fn open_on_map(&mut self, lat: f64, lon: f64, label: &str) {
        if self.city_canvas.show_place(lat, lon) {
            self.active_tab = ActiveViewTab::CityMap;
            self.status_msg = format!("Map: {label} ({lat:.4}, {lon:.4})");
        } else {
            self.center_map_on(lat, lon, 3.5);
            self.active_tab = ActiveViewTab::ChronoMap;
            self.status_msg =
                format!("{label} is outside Vienna and Tokyo. Country sketch is open.");
        }
    }

    fn reset_active_map(&mut self) {
        if self.active_tab == ActiveViewTab::ChronoMap {
            self.map_zoom = 1.0;
            self.map_pan = egui::Vec2::ZERO;
        } else {
            self.city_canvas.go_home();
        }
        self.status_msg = "Reset map view".to_string();
    }

    /// Fly the map to the selected waypoint.
    pub fn focus_selected(&mut self) {
        if let Some(w) = self.current_waypoint() {
            let name = w.name.clone();
            self.open_on_map(w.lat, w.lon, &name);
        }
    }

    pub fn save_journal_entry(&mut self) {
        if self.new_reflection.trim().is_empty() {
            self.status_msg = "Please enter a reflection before saving".to_string();
            return;
        }
        let entry = TravelJournalEntry {
            entry_id: self.engine.new_entry_id("JOURNAL"),
            waypoint_id: self
                .selected_waypoint_id
                .clone()
                .unwrap_or_else(|| "general".to_string()),
            timestamp_epoch: chrono::Utc::now().timestamp(),
            user_reflection: self.new_reflection.clone(),
            sensory_notes: self.new_sensory_notes.clone(),
            photo_uris: vec![],
            photo_lat: None,
            photo_lon: None,
            photo_gps_source: None,
        };
        match self.engine.add_journal_entry(entry) {
            Ok(()) => {
                self.status_msg = if self.engine.is_persistent() {
                    "Journal entry saved".to_string()
                } else {
                    "Journal entry kept in memory only (no database)".to_string()
                };
                self.reload_journal();
                self.new_reflection.clear();
                self.new_sensory_notes.clear();
            }
            Err(e) => {
                self.status_msg = format!("Failed to save journal: {e}");
            }
        }
    }

    pub fn export_dossier_html(&mut self) {
        let cc = &self.selected_country_code;
        let edition = self.engine.get_country(cc);
        match edition {
            Ok(ed) => {
                let out_dir = travelcraft_core::data_dir();
                let _ = std::fs::create_dir_all(&out_dir);
                let path = out_dir.join(format!("dossier_{}.html", cc.to_lowercase()));
                let mut html = String::from("<!DOCTYPE html><html><head><meta charset='utf-8'><title>TravelCraft Dossier</title><style>body{font-family:sans-serif;max-width:800px;margin:2rem auto;padding:1rem;background:#050810;color:#fff;}h1{color:#ffcd69;}h2{color:#82f5d2;}li{margin-bottom:0.5rem;}</style></head><body>");
                html.push_str(&format!("<h1>{} - {}</h1>", ed.title, ed.subtitle));
                html.push_str("<h2>Chrono Waypoints</h2><ul>");
                for r in &ed.curated_routes {
                    for wp in &r.waypoints {
                        html.push_str(&format!(
                            "<li><b>{} ({} AD)</b>: {}</li>",
                            wp.name, wp.year_ad, wp.historic_narrative
                        ));
                    }
                }
                html.push_str("</ul></body></html>");
                if let Err(e) = std::fs::write(&path, html) {
                    self.status_msg = format!("Failed to write dossier: {e}");
                } else {
                    self.status_msg = format!("Exported HTML field dossier to {}", path.display());
                }
            }
            Err(e) => {
                self.status_msg = format!("Dossier export failed: {e}");
            }
        }
    }

    /// Shortens the route of the current country and says what came out.
    fn shorten_route(&mut self) {
        match self
            .engine
            .plan_optimized_route(&self.selected_country_code)
        {
            Ok(route) => {
                self.status_msg = format!(
                    "Route: {:.1} km, guide order was {:.1} km",
                    route.total_distance_km, route.curated_distance_km
                );
                self.optimized_route = Some(route);
                self.active_tab = ActiveViewTab::RoutePlanner;
            }
            Err(e) => self.status_msg = format!("No route: {e}"),
        }
    }

    fn run_sightlens(&mut self) {
        let parse = |text: &str| match text.trim() {
            "" => Ok(None),
            t => t.replace(',', ".").parse::<f64>().map(Some),
        };
        let (Ok(lat), Ok(lon)) = (parse(&self.sight_lat), parse(&self.sight_lon)) else {
            self.sight_error = "Lat and Lon must be numbers such as 48.2085, or empty.".to_string();
            self.sight_result = None;
            return;
        };
        match self.engine.sightlens_capture(
            self.sight_photo_uri.trim(),
            lat,
            lon,
            &self.sight_gps_source.clone(),
            &self.sight_hint.clone(),
        ) {
            Ok(res) => {
                self.sight_error.clear();
                self.status_msg = format!("SightLens: {}", res.sight.name);
                self.reload_journal();
                self.sight_result = Some(res);
            }
            Err(e) => {
                self.sight_error =
                    format!("No match: {e}. Try hint caravaggio / stephansdom / klimt.");
                self.sight_result = None;
            }
        }
    }

    /// Resolve the sight the chat is grounded in: SightLens hit first,
    /// else currently selected waypoint, else Stephansdom default.
    fn chat_sight(&self) -> travelcraft_baedeker::SightHit {
        if let Some(res) = &self.sight_result {
            return res.sight.clone();
        }
        if let Some(w) = self.current_waypoint() {
            return travelcraft_baedeker::SightHit {
                id: w.id.clone(),
                name: w.name.clone(),
                kind: travelcraft_baedeker::SightKind::Landmark,
                country_code: self.selected_country_code.clone(),
                lat: w.lat,
                lon: w.lon,
                distance_m: 0.0,
                confidence: 0.8,
                headline: w.name.clone(),
                body: w.historic_narrative.clone(),
                practical: w.visitor_info.clone(),
            };
        }
        // Stephansdom fallback so chat works with zero clicks.
        self.engine
            .identify_sight(48.2085, 16.3738, "stephansdom")
            .unwrap_or(travelcraft_baedeker::SightHit {
                id: "at_stephansdom".to_string(),
                name: "Stephansdom & Stephansplatz".to_string(),
                kind: travelcraft_baedeker::SightKind::Landmark,
                country_code: "AT".to_string(),
                lat: 48.2085,
                lon: 16.3738,
                distance_m: 0.0,
                confidence: 0.9,
                headline: "Stephansdom - Gothic heart of Vienna".to_string(),
                body: "Heart of Vienna since 1147.".to_string(),
                practical: "Nave free, tower EUR 6.50.".to_string(),
            })
    }

    fn answer_sight_question(&mut self, question: &str) -> String {
        let sight = self.chat_sight();
        let ctx = self.engine.sight_chat_context(&sight);
        // History (last 6) keeps follow-ups coherent without blowing the prompt.
        let history: Vec<(String, String)> = self.chat_log.iter().rev().take(6).cloned().collect();
        if self.chat_live_web {
            let mut system = ctx.system_prompt();
            system.push_str(
                "\n\nWhen a fact is not in the notes above, search the web and cite the page URL.",
            );
            match craft_ai_core::deepseek::research(&system, question) {
                Ok(reply) => {
                    self.chat_status = format!(
                        "DeepSeek live check ({} search, {} page read, about ${:.4} off-peak).",
                        reply.search_requests,
                        reply.fetch_requests,
                        reply.estimate_usd()
                    );
                    return reply.text;
                }
                Err(e) => {
                    self.chat_status =
                        format!("DeepSeek live check failed ({e}). Using the local guide.");
                }
            }
        }
        if self.chat_online {
            match ollama_chat_blocking(&self.chat_model, &ctx.system_prompt(), &history, question) {
                Ok(text) => {
                    self.chat_status = format!(
                        "Online LLM ({}) + info blob + map + transit.",
                        self.chat_model
                    );
                    return text;
                }
                Err(e) => {
                    self.chat_status = format!("LLM unreachable ({e}) - OFFLINE BLOB answer.");
                }
            }
        } else {
            self.chat_status = "Offline mode - BLOB answer.".to_string();
        }
        self.engine.sight_chat_offline(&sight, question)
    }

    /// Sends the page of the current sight to the configured hub, off the UI thread.
    fn start_publish(&mut self, hub_url: String) {
        let page = self.engine.sight_publication(&self.chat_sight());
        let title = page.title.clone();
        let started = self.publish_job.start(move || {
            let hub = HttpHub::new().map_err(|e| e.to_string())?;
            send_publication(&hub, &hub_url, &page).map_err(|e| e.to_string())
        });
        self.status_msg = if started {
            format!("Publishing {title}...")
        } else {
            "Still publishing the previous page.".to_string()
        };
    }

    fn poll_jobs(&mut self) {
        self.nearby.poll();
        match self.transit_job.poll() {
            jobs::Polled::Nothing => {}
            jobs::Polled::Done(Ok(report)) => {
                let mode = if report.online { "online" } else { "offline" };
                self.status_msg =
                    format!("Transit {}: {mode} ({})", report.operation, report.source);
                self.transit_report = report.summary();
            }
            jobs::Polled::Done(Err(e)) => {
                self.status_msg = format!("Transit {e}");
                self.transit_report = e;
            }
            jobs::Polled::Lost => {
                self.status_msg = "Transit: no answer from the worker".to_string()
            }
        }
        match self.publish_job.poll() {
            jobs::Polled::Nothing => {}
            jobs::Polled::Done(Ok(receipt)) => {
                self.status_msg = format!(
                    "Published {} at {}{}",
                    receipt.title,
                    receipt.hub_url,
                    receipt.url_path.unwrap_or_default()
                );
            }
            jobs::Polled::Done(Err(e)) => self.status_msg = format!("Publish failed: {e}"),
            jobs::Polled::Lost => {
                self.status_msg = "Publish failed: no answer from the worker".to_string();
            }
        }
    }

    /// Asks the connected companions on a worker thread. Only runs when a button is pressed.
    fn run_transit(&mut self, operation: &str) {
        let query = {
            let trimmed = self.transit_query.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        };
        let stop_id = {
            let trimmed = self.transit_stop_id.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_string())
            }
        };
        let req = TransitRequest {
            operation: operation.to_string(),
            query,
            stop_id,
            rbl: None,
            feed_id: None,
            limit: Some(8),
            sight_id: self.selected_waypoint_id.clone(),
        };
        let bases = self.fleet.clone();
        let op = operation.to_string();
        let started = self.transit_job.start(move || {
            HttpFleet::new()
                .and_then(|http| transit_with(&req, &http, &bases))
                .map_err(|e| format!("{op} failed: {e}"))
        });
        self.status_msg = if started {
            format!("Transit {operation}: asking...")
        } else {
            "Transit: still waiting for the previous answer.".to_string()
        };
    }
}

/// Blocking Ollama chat (localhost :11434). Short timeout so the UI never hangs.
fn ollama_chat_blocking(
    model: &str,
    system: &str,
    history: &[(String, String)],
    question: &str,
) -> Result<String, String> {
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(25))
        .build()
        .map_err(|e| e.to_string())?;
    let mut messages = vec![serde_json::json!({"role": "system", "content": system})];
    for (role, text) in history.iter().rev() {
        let r = if role == "you" { "user" } else { "assistant" };
        messages.push(serde_json::json!({"role": r, "content": text}));
    }
    messages.push(serde_json::json!({"role": "user", "content": question}));
    let resp = client
        .post("http://127.0.0.1:11434/api/chat")
        .json(&serde_json::json!({"model": model, "messages": messages, "stream": false}))
        .send()
        .map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("ollama HTTP {}", resp.status()));
    }
    let v: serde_json::Value = resp.json().map_err(|e| e.to_string())?;
    v.get("message")
        .and_then(|m| m.get("content"))
        .and_then(|c| c.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "ollama: no message.content".to_string())
}

/// Windows SAPI speech (offline, zero-dep). Truncates to 1200 chars.
fn speak_text_windows(text: &str) -> String {
    let short: String = text.chars().take(1200).collect();
    let escaped = short.replace('\'', "''");
    let ps = format!(
        "Add-Type -AssemblyName System.Speech; $s=New-Object System.Speech.Synthesis.SpeechSynthesizer; $s.Rate=0; $s.Speak('{escaped}') | Out-Null"
    );
    match std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", &ps])
        .status()
    {
        Ok(st) if st.success() => "Spoke via Windows SAPI.".to_string(),
        Ok(st) => format!("SAPI exit {st}."),
        Err(e) => format!("SAPI failed: {e}."),
    }
}

/// speech-mcp TTS wav export. Saves to temp, returns path.
fn speech_mcp_tts_save(base: &str, text: &str) -> String {
    let short: String = text.chars().take(1000).collect();
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build();
    let client = match client {
        Ok(c) => c,
        Err(e) => return format!("TTS client failed: {e}"),
    };
    let resp = client
        .post(format!("{base}/api/v1/tts"))
        .json(&serde_json::json!({"text": short}))
        .send();
    let resp = match resp {
        Ok(r) => r,
        Err(e) => return format!("speech-mcp not reachable at {base} ({e}). Is it running?"),
    };
    if !resp.status().is_success() {
        return format!("speech-mcp TTS HTTP {}.", resp.status());
    }
    let bytes = match resp.bytes() {
        Ok(b) => b,
        Err(e) => return format!("TTS read failed: {e}"),
    };
    let path = std::env::temp_dir().join(format!(
        "travelcraft-chat-{}.wav",
        chrono::Utc::now().timestamp()
    ));
    match std::fs::write(&path, &bytes) {
        Ok(()) => format!("TTS wav saved: {}", path.display()),
        Err(e) => format!("TTS save failed: {e}"),
    }
}

impl TravelCraftApp {
    fn render_dialogs(&mut self, ctx: &egui::Context) {
        if let Some(dialog) = self.active_dialog {
            match dialog {
                ActiveDialog::CommandPalette => {
                    let mut open = true;
                    egui::Window::new("Command Palette (Ctrl+K / Ctrl+Shift+P)")
                        .open(&mut open)
                        .collapsible(false)
                        .resizable(false)
                        .default_width(520.0)
                        .show(ctx, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(egui::RichText::new("🔍 Search:").strong().color(GOLD));
                                ui.text_edit_singleline(&mut self.command_palette_query);
                            });
                            ui.separator();

                            type PaletteAction = Box<dyn Fn(&mut TravelCraftApp)>;
                            type PaletteEntry = (&'static str, &'static str, PaletteAction);

                            let q = self.command_palette_query.to_lowercase();
                            let commands: Vec<PaletteEntry> = vec![
                                (
                                    "File: New Itinerary (Ctrl+N)",
                                    "Create fresh 3-day itinerary and optimize route",
                                    Box::new(|app| {
                                        app.stay_days = 3;
                                        app.refresh_itinerary();
                                        app.status_msg = "Created new 3-day itinerary".into();
                                    }),
                                ),
                                (
                                    "File: Open Travel Journal (Ctrl+O)",
                                    "Navigate to personal travel reflection log",
                                    Box::new(|app| {
                                        app.active_tab = ActiveViewTab::Journal;
                                        app.status_msg = "Opened Travel Journal".into();
                                    }),
                                ),
                                (
                                    "File: Save Journal Entry (Ctrl+S)",
                                    "Commit active journal notes to SQLite WAL",
                                    Box::new(|app| {
                                        app.save_journal_entry();
                                    }),
                                ),
                                (
                                    "File: Export Dossier to HTML (Ctrl+E)",
                                    "Generate offline HTML travel dossier",
                                    Box::new(|app| {
                                        app.export_dossier_html();
                                    }),
                                ),
                                (
                                    "Edition: JapanCraft (Edo to Neo-Tokyo)",
                                    "Switch active guide edition to Japan (Tokaido route)",
                                    Box::new(|app| {
                                        app.selected_country_code = "JP".into();
                                        app.selected_waypoint_id = Some("jp_nihonbashi".into());
                                        app.city_canvas.set_city(travelcraft_core::cities::TravelCity::Tokyo);
                                        app.optimized_route =
                                            app.engine.plan_optimized_route("JP").ok();
                                        app.refresh_itinerary();
                                        app.status_msg = "Loaded JapanCraft Edition".into();
                                    }),
                                ),
                                (
                                    "Edition: AustriaCraft (Habsburg to Alpine)",
                                    "Switch active guide edition to Austria (Danube to Alps)",
                                    Box::new(|app| {
                                        app.selected_country_code = "AT".into();
                                        app.selected_waypoint_id = Some("at_stephansdom".into());
                                        app.city_canvas.set_city(travelcraft_core::cities::TravelCity::Vienna);
                                        app.optimized_route =
                                            app.engine.plan_optimized_route("AT").ok();
                                        app.refresh_itinerary();
                                        app.status_msg = "Loaded AustriaCraft Edition".into();
                                    }),
                                ),
                                (
                                    "View: Vienna and Tokyo maps",
                                    "OpenStreetMap street maps of the two cities",
                                    Box::new(|app| {
                                        app.active_tab = ActiveViewTab::CityMap;
                                    }),
                                ),
                                (
                                    "View: Trip kanban",
                                    "Backlog, this trip, booked, done",
                                    Box::new(|app| {
                                        app.active_tab = ActiveViewTab::Kanban;
                                    }),
                                ),
                                (
                                    "View: Country sketch (chrono map)",
                                    "Old country-scale chrono sketch, kept out of the main row",
                                    Box::new(|app| {
                                        app.active_tab = ActiveViewTab::ChronoMap;
                                    }),
                                ),
                                (
                                    "View: Chrono-Waypoint Timeline",
                                    "Inspect historical eras, narratives & practicals",
                                    Box::new(|app| {
                                        app.active_tab = ActiveViewTab::WaypointDetail;
                                    }),
                                ),
                                (
                                    "View: Sensory Atmosphere",
                                    "Acoustic, architectural, olfactory and light profiles",
                                    Box::new(|app| {
                                        app.active_tab = ActiveViewTab::SensoryAtmosphere;
                                    }),
                                ),
                                (
                                    "View: Route Planner & Optimizer",
                                    "Haversine route sequence, distance, carbon footprint",
                                    Box::new(|app| {
                                        app.active_tab = ActiveViewTab::RoutePlanner;
                                    }),
                                ),
                                (
                                    "View: Multi-Day Stay Itineraries",
                                    "Digested day-by-day itineraries (1 to 14 days)",
                                    Box::new(|app| {
                                        app.active_tab = ActiveViewTab::Itineraries;
                                    }),
                                ),
                                (
                                    "View: SightLens Identification",
                                    "Identify sights from GPS coordinate and hint query",
                                    Box::new(|app| {
                                        app.active_tab = ActiveViewTab::SightLens;
                                    }),
                                ),
                                (
                                    "View: Offline Sight Chat",
                                    "Grounded conversational guidance and trivia",
                                    Box::new(|app| {
                                        app.active_tab = ActiveViewTab::SightChat;
                                    }),
                                ),
                                (
                                    "View: Nearby places",
                                    "Cafes, toilets, pharmacies and more around the selected place (online)",
                                    Box::new(|app| {
                                        app.active_tab = ActiveViewTab::Nearby;
                                    }),
                                ),
                                (
                                    "View: Focus Selected Waypoint (Ctrl+F)",
                                    "Fly map viewport directly to selected waypoint",
                                    Box::new(|app| {
                                        app.focus_selected();
                                    }),
                                ),
                                (
                                    "View: Center & Reset Map Viewport",
                                    "Reset map zoom and pan back to origin",
                                    Box::new(|app| {
                                        app.reset_active_map();
                                    }),
                                ),
                                (
                                    "View: Toggle Dark / Light Theme",
                                    "Switch between ultra-high contrast dark and light visuals",
                                    Box::new(|app| {
                                        app.toggle_theme();
                                    }),
                                ),
                                (
                                    "Insert: Import Region Pack...",
                                    "Load or seed dynamic JSON offline guide pack",
                                    Box::new(|app| {
                                        app.active_dialog = Some(ActiveDialog::ImportRegionPack);
                                    }),
                                ),
                                (
                                    "Commands: Shorten route",
                                    "Find a shorter order for the stops, starting at the first",
                                    Box::new(|app| {
                                        app.shorten_route();
                                    }),
                                ),
                                (
                                    "Modify: Stay Duration 1 Day",
                                    "Set stay length to 1-day express tour",
                                    Box::new(|app| {
                                        app.stay_days = 1;
                                        app.refresh_itinerary();
                                    }),
                                ),
                                (
                                    "Modify: Stay Duration 3 Days",
                                    "Set stay length to 3-day balanced primer",
                                    Box::new(|app| {
                                        app.stay_days = 3;
                                        app.refresh_itinerary();
                                    }),
                                ),
                                (
                                    "Modify: Stay Duration 7 Days",
                                    "Set stay length to 7-day comprehensive journey",
                                    Box::new(|app| {
                                        app.stay_days = 7;
                                        app.refresh_itinerary();
                                    }),
                                ),
                                (
                                    "View: Toggle AI Chat Dock (Ctrl+J)",
                                    "Open or close the TravelCraft AI Chat Dock",
                                    Box::new(|app| {
                                        app.chat_dock.open = !app.chat_dock.open;
                                    }),
                                ),
                                (
                                    "Help: Keyboard Shortcuts (F1 / Ctrl+/)",
                                    "Open complete cheat sheet of studio keystrokes",
                                    Box::new(|app| {
                                        app.active_dialog = Some(ActiveDialog::KeyboardShortcuts);
                                    }),
                                ),
                                (
                                    "Help: Getting Started",
                                    "5-step first-run tour for TravelCraft",
                                    Box::new(|app| {
                                        app.active_dialog = Some(ActiveDialog::HelpCenter(
                                            HelpCenterTab::GetStarted,
                                        ));
                                    }),
                                ),
                                (
                                    "Help: Usage (GUI, CLI & MCP)",
                                    "Desktop, travelcraft-cli, and travelcraft-mcp workflows",
                                    Box::new(|app| {
                                        app.active_dialog =
                                            Some(ActiveDialog::HelpCenter(HelpCenterTab::Usage));
                                    }),
                                ),
                                (
                                    "Help: Tips & Tricks",
                                    "Keyboard flows, Overpass radius tuning, and TRAVELCRAFT_DATA",
                                    Box::new(|app| {
                                        app.active_dialog = Some(ActiveDialog::HelpCenter(
                                            HelpCenterTab::TipsAndTricks,
                                        ));
                                    }),
                                ),
                                (
                                    "Help: Common Pitfalls & Safety",
                                    "Timezone/DST, stale transit, coordinates, and SQLite WAL safety",
                                    Box::new(|app| {
                                        app.active_dialog = Some(ActiveDialog::HelpCenter(
                                            HelpCenterTab::PitfallsAndSafety,
                                        ));
                                    }),
                                ),
                                (
                                    "Help: Planned Extensions",
                                    "Honest roadmap of upcoming TravelCraft capabilities",
                                    Box::new(|app| {
                                        app.active_dialog = Some(ActiveDialog::HelpCenter(
                                            HelpCenterTab::PlannedExtensions,
                                        ));
                                    }),
                                ),
                                (
                                    "Help: Bundled Skills",
                                    "Inspect embedded SKILL.md resources exposed via MCP",
                                    Box::new(|app| {
                                        app.active_dialog =
                                            Some(ActiveDialog::HelpCenter(HelpCenterTab::Skills));
                                    }),
                                ),
                                (
                                    "Help: Project Files & Docs",
                                    "Browse HELP.md, PRD, Tiered Plan, Tools, and Other Crafts",
                                    Box::new(|app| {
                                        app.active_dialog = Some(ActiveDialog::HelpCenter(
                                            HelpCenterTab::ProjectDocs,
                                        ));
                                    }),
                                ),
                                (
                                    "Help: Licenses & Notices",
                                    "Open source licenses, safe Rust, and attribution",
                                    Box::new(|app| {
                                        app.active_dialog = Some(ActiveDialog::LicensesNotices);
                                    }),
                                ),
                                (
                                    "Help: About TravelCraft",
                                    "Version, Chrono-Cartography design, and local-first thesis",
                                    Box::new(|app| {
                                        app.active_dialog = Some(ActiveDialog::About);
                                    }),
                                ),
                                (
                                    "Preferences: Workstation Settings (Ctrl+,)",
                                    "Configure theme, locale, stay presets, and database",
                                    Box::new(|app| {
                                        app.active_dialog = Some(ActiveDialog::Preferences);
                                    }),
                                ),
                                (
                                    "Commands: Check connected servers",
                                    "Open Transit and see which of your connected servers answer",
                                    Box::new(|app| {
                                        app.active_tab = ActiveViewTab::Transit;
                                        app.run_transit("status");
                                    }),
                                ),
                            ];

                            let mut clicked_action: Option<usize> = None;
                            egui::ScrollArea::vertical()
                                .max_height(340.0)
                                .show(ui, |ui| {
                                    for (idx, (name, desc, _)) in commands.iter().enumerate() {
                                        if q.is_empty()
                                            || name.to_lowercase().contains(&q)
                                            || desc.to_lowercase().contains(&q)
                                        {
                                            if ui
                                                .button(
                                                    egui::RichText::new(*name)
                                                        .strong(),
                                                )
                                                .clicked()
                                            {
                                                clicked_action = Some(idx);
                                            }
                                            ui.label(
                                                egui::RichText::new(*desc).small().color(MIST),
                                            );
                                            ui.separator();
                                        }
                                    }
                                });

                            if let Some(idx) = clicked_action {
                                if let Some((_, _, action)) = commands.get(idx) {
                                    action(self);
                                }
                                self.active_dialog = None;
                            }
                        });
                    if !open {
                        self.active_dialog = None;
                    }
                }
                ActiveDialog::KeyboardShortcuts => {
                    let mut open = true;
                    egui::Window::new("Keyboard Shortcuts Cheat Sheet (F1 / Ctrl+/)")
                        .open(&mut open)
                        .collapsible(false)
                        .resizable(false)
                        .default_width(540.0)
                        .show(ctx, |ui| {
                            egui::Grid::new("shortcuts_grid")
                                .striped(true)
                                .min_col_width(120.0)
                                .show(ui, |ui| {
                                    ui.label(egui::RichText::new("Shortcut").strong().color(GOLD));
                                    ui.label(egui::RichText::new("Command").strong().color(GOLD));
                                    ui.label(egui::RichText::new("Category").strong().color(GOLD));
                                    ui.end_row();

                                    let shortcuts = [
                                        ("Ctrl/Cmd + K", "Open Command Palette", "Global"),
                                        ("Ctrl/Cmd + Shift + P", "Open Command Palette", "Global"),
                                        ("Ctrl/Cmd + J", "Toggle AI Chat Dock", "Global"),
                                        ("F1 / Ctrl + /", "Open Keyboard Shortcuts", "Global"),
                                        ("Ctrl/Cmd + ,", "Preferences & Settings", "Global"),
                                        ("Ctrl/Cmd + N", "New Itinerary", "File"),
                                        ("Ctrl/Cmd + O", "Open Travel Journal", "File"),
                                        ("Ctrl/Cmd + S", "Save Reflection to SQLite", "File"),
                                        ("Ctrl/Cmd + E", "Export HTML Field Dossier", "File"),
                                        ("Ctrl/Cmd + F", "Focus Waypoint on Map", "View"),
                                        ("Ctrl/Cmd + W", "Close Modal / Return to Map", "File"),
                                        ("Ctrl/Cmd + Q", "Quit Application", "File"),
                                        ("Ctrl/Cmd + Z", "Undo inside a text field", "Edit"),
                                        ("Ctrl/Cmd + Y", "Redo inside a text field", "Edit"),
                                        ("Scroll Wheel", "Map Zoom In / Out", "Map Canvas"),
                                        ("Click + Drag", "Pan Map Viewport", "Map Canvas"),
                                    ];

                                    for (sc, cmd, cat) in &shortcuts {
                                        ui.label(egui::RichText::new(*sc).color(TEAL).strong());
                                        ui.label(egui::RichText::new(*cmd));
                                        ui.label(egui::RichText::new(*cat).color(MIST).weak());
                                        ui.end_row();
                                    }
                                });
                        });
                    if !open {
                        self.active_dialog = None;
                    }
                }
                ActiveDialog::HelpCenter(mut tab) => {
                    let mut open = true;
                    egui::Window::new("TravelCraft Help Center (HELP.md)")
                        .open(&mut open)
                        .collapsible(false)
                        .resizable(true)
                        .default_width(680.0)
                        .default_height(520.0)
                        .show(ctx, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                for candidate in HelpCenterTab::ALL {
                                    if ui
                                        .selectable_label(tab == candidate, candidate.label())
                                        .clicked()
                                    {
                                        tab = candidate;
                                    }
                                }
                            });
                            self.active_dialog = Some(ActiveDialog::HelpCenter(tab));
                            ui.separator();

                            egui::ScrollArea::vertical().show(ui, |ui| match tab {
                                HelpCenterTab::GetStarted => {
                                    ui.label(
                                        egui::RichText::new("What TravelCraft Is & Does")
                                            .strong()
                                            .color(GOLD),
                                    );
                                    ui.label("TravelCraft is a pure-Rust chrono-cartography studio and local-first travel guide platform with 3 front ends: Desktop GUI, travelcraft-cli, and travelcraft-mcp (15 tools + 2 bundled skills).");
                                    ui.add_space(6.0);
                                    ui.label(
                                        egui::RichText::new("5-Step First-Run Tour")
                                            .strong()
                                            .color(TEAL),
                                    );
                                    let steps = [
                                        ("1. Launch with Demo State", "Opens on the high-contrast City Map / Chrono-Map with Austria (AT, 8 waypoints) and Japan (JP, 9 waypoints) preloaded."),
                                        ("2. Explore Chrono-Waypoints", "Pick AT or JP in the left inspector and click a waypoint (e.g. Stephansdom or Nihonbashi) to view era & sensory atmosphere profiles."),
                                        ("3. Plan Route or Stay Itinerary", "Use Commands -> Shorten route or the Itineraries tab (1/2/3/5/7/14 days) and Trip Kanban board."),
                                        ("4. SightLens & AI Chat (Ctrl+J)", "Identify sights by GPS + hint (e.g. 48.2085, 16.3738 + stephansdom), ask grounded questions in Ctrl+J AI Chat Dock, and save reflections with Ctrl+S."),
                                        ("5. Export or Serve", "Export an HTML field dossier (Ctrl+E) or run `travelcraft-cli serve 14130` for mobile/iPad browsing."),
                                    ];
                                    for (title, body) in steps {
                                        ui.group(|ui| {
                                            ui.label(egui::RichText::new(title).strong().color(GOLD));
                                            ui.label(body);
                                        });
                                    }
                                    ui.add_space(6.0);
                                    ui.label(
                                        egui::RichText::new("Core Functions")
                                            .strong()
                                            .color(TEAL),
                                    );
                                    ui.label("• Chrono-GIS & City Maps: WGS84 projection, giscraft-core Haversine distances, OpenStreetMap tiles.");
                                    ui.label("• Itineraries & Trip Kanban: 1/2/3/5/7/14-day plans + SQLite-backed Vienna/Tokyo Kanban board.");
                                    ui.label("• SightLens & Sight Chat: Offline catalogue (Stephansdom, KHM Caravaggio, Klimt Kiss) + Ollama/LM Studio/Gemini/OpenAI/Anthropic or OFFLINE BLOB.");
                                    ui.label("• Nearby & Fleet Transit: Overpass POI queries (24h SQLite cache) + optional transit servers, with offline notes when none is connected.");
                                }
                                HelpCenterTab::Usage => {
                                    ui.label(
                                        egui::RichText::new("Usage across GUI, CLI & MCP")
                                            .strong()
                                            .color(GOLD),
                                    );
                                    ui.group(|ui| {
                                        ui.label(egui::RichText::new("Desktop GUI (travelcraft)").strong().color(TEAL));
                                        ui.label("• 8-Menu Bookend Bar: File, Edit, View, Insert, Modify, Commands, Window, Help.");
                                        ui.label("• Ctrl+J toggles the AI Chat Dock (read-only tools run automatically; mutating journal/capture tools ask confirmation).");
                                        ui.label("• Ctrl+K / Ctrl+Shift+P opens the Command Palette; F1 / Ctrl+/ opens Keyboard Shortcuts.");
                                    });
                                    ui.group(|ui| {
                                        ui.label(egui::RichText::new("CLI (travelcraft-cli)").strong().color(TEAL));
                                        ui.monospace("travelcraft-cli countries");
                                        ui.monospace("travelcraft-cli plan JP");
                                        ui.monospace("travelcraft-cli itinerary AT 3");
                                        ui.monospace("travelcraft-cli identify 48.2085 16.3738 stephansdom");
                                        ui.monospace("travelcraft-cli nearby bicycle_repair --place Wien --radius 1500");
                                        ui.monospace("travelcraft-cli transit status");
                                        ui.monospace("travelcraft-cli serve 14130");
                                    });
                                    ui.group(|ui| {
                                        ui.label(egui::RichText::new("MCP Server (travelcraft-mcp, stdio JSON-RPC 2026-07-28)").strong().color(TEAL));
                                        ui.label("• 20 tools: travel_status, travel_countries, travel_inspect, travel_knowledge_tree, travel_plan_route, travel_itinerary, travel_identify_sight, travel_sight_chat, travel_sightlens_capture, travel_journal_add, travel_journal_list, travel_geocode, travel_nearby, travel_transit, travelcraft_skill_read, travel_cartridge, travel_lens, travel_translate, travel_trip, travel_notebook.");
                                        ui.label("• Resources: resources/list & resources/read serve skill://travelcraft-advisor/SKILL.md and skill://travelcraft-workflow/SKILL.md.");
                                    });
                                }
                                HelpCenterTab::TipsAndTricks => {
                                    ui.label(
                                        egui::RichText::new("Tips & Tricks")
                                            .strong()
                                            .color(GOLD),
                                    );
                                    let tips = [
                                        ("Fast Keyboard Flow", "Use Ctrl+K to jump to any tab or command, Ctrl+J for the AI Chat Dock, Ctrl+F to focus the active waypoint, and Ctrl+E to export HTML."),
                                        ("Non-Destructive Exploration", "Run `travel_transit` with `operation: \"status\"` before `live`, and test `travel_sight_chat` before logging permanent entries with `travel_sightlens_capture`."),
                                        ("Avoid Overpass Truncation", "`travel_nearby` caps raw Overpass fetches at 300 elements (`truncated: true`). Use smaller `radius_m` (500–1000 m) in dense centers like Vienna or Tokyo."),
                                        ("Isolate Expedition Databases", "Set `TRAVELCRAFT_DATA` to a trip-specific directory to keep separate SQLite journal, Kanban, and Overpass cache files per journey."),
                                        ("Pin an Overpass Mirror", "Set `TRAVELCRAFT_OVERPASS_URL` if a public Overpass instance is slow or rate-limiting."),
                                    ];
                                    for (t, b) in tips {
                                        ui.group(|ui| {
                                            ui.label(egui::RichText::new(t).strong().color(TEAL));
                                            ui.label(b);
                                        });
                                    }
                                }
                                HelpCenterTab::PitfallsAndSafety => {
                                    ui.label(
                                        egui::RichText::new("Common Pitfalls & Safety Gates")
                                            .strong()
                                            .color(GOLD),
                                    );
                                    let pitfalls = [
                                        ("Timezone & DST Shifts", "Austria (Europe/Vienna, CET/CEST) observes DST while Japan (Asia/Tokyo, JST) does not. Journal timestamps use RFC 3339, while offline transit blobs and raw OSM `opening_hours` reflect local wall-clock time and are never evaluated."),
                                        ("Stale Transit Schedules", "When gtfs-mcp or publictransport-mcp is down or not connected, `travel_transit` succeeds with `source: \"offline\"`. Treat offline blobs as orientation baselines, not live departure guarantees."),
                                        ("Coordinate & Bounding-Box Swaps", "TravelCraft uses (lat, lon) WGS84 decimal degrees (e.g. Vienna 48.2085, 16.3738). Swapping to GeoJSON (lon, lat) places points in the wrong hemisphere. Note: iPhone hotspots share internet only, NOT GPS - use Immich original EXIF or manual coords."),
                                        ("Offline Map & Overpass Cache", "`travel_nearby` caches for 24 h and returns `stale: true` with a warning when live mirrors fail. OSM text is untrusted (control chars stripped, capped at 200 chars). `travel_geocode` is a small offline demo geocoder."),
                                        ("SQLite Durability Gate", "SQLite uses WAL + synchronous=FULL at %LOCALAPPDATA%\\travelcraft\\travelcraft.db. If the DB cannot be opened, travelcraft-mcp exits loudly rather than falling back to in-memory storage."),
                                    ];
                                    for (t, b) in pitfalls {
                                        ui.group(|ui| {
                                            ui.label(egui::RichText::new(t).strong().color(ROSE));
                                            ui.label(b);
                                        });
                                    }
                                }
                                HelpCenterTab::PlannedExtensions => {
                                    ui.label(
                                        egui::RichText::new("Planned Extensions (Honest Roadmap)")
                                            .strong()
                                            .color(GOLD),
                                    );
                                    let roadmap = [
                                        ("Every cartridge everywhere", "Italy, France, the United Kingdom and your own cartridges are stored and searchable, but route, itinerary, map and trip board still know only Austria and Japan."),
                                        ("Local `opening_hours` Evaluator", "Parse and evaluate raw OSM `opening_hours` tags locally so 'is it open now?' works offline."),
                                        ("Expanded Offline SightLens Catalogue", "Grow deterministic GPS + hint coverage for regional museums and landmarks (visual image-model classification remains out of scope)."),
                                        ("Deeper GISCraft Integration", "Richer offline vector tile styling and elevation profiles paired with `giscraft`."),
                                    ];
                                    for (t, b) in roadmap {
                                        ui.group(|ui| {
                                            ui.label(egui::RichText::new(t).strong().color(TEAL));
                                            ui.label(b);
                                        });
                                    }
                                }
                                HelpCenterTab::Skills => {
                                    ui.label(
                                        egui::RichText::new("Bundled TravelCraft Skills (MCP resources/list & travelcraft_skill_read)")
                                            .strong()
                                            .color(GOLD),
                                    );
                                    for s in travelcraft_core::skills::SKILLS {
                                        ui.group(|ui| {
                                            ui.label(egui::RichText::new(format!("{}  ({})", s.name, s.uri)).strong().color(TEAL));
                                            ui.label(egui::RichText::new(s.description).small().color(MIST));
                                            ui.separator();
                                            ui.monospace(s.content);
                                        });
                                    }
                                }
                                HelpCenterTab::ProjectDocs => {
                                    ui.label(
                                        egui::RichText::new("Project Files & Documentation")
                                            .strong()
                                            .color(GOLD),
                                    );
                                    let docs = [
                                        ("HELP.md", "Comprehensive field manual: Get Started, Functions, Usage, Tips, Pitfalls & Safety, Planned Extensions, Other Crafts"),
                                        ("docs/PRD.md", "Product Requirements Document: Chrono-Cartography spirit, 3 front ends, offline sovereignty, Honest Gaps"),
                                        ("docs/TIERED_PLAN.md", "4-Tier ArtCraft delivery and verification plan"),
                                        ("docs/TOOLS.md", "Every MCP tool with its arguments, durable SQLite state, parameter validation, and Overpass caching"),
                                        ("AGENTS.md", "Agent engineering rules: pure Rust, LF endings, zero unsafe, SQLite WAL persistence"),
                                    ];
                                    for (doc_name, doc_desc) in &docs {
                                        ui.group(|ui| {
                                            ui.label(egui::RichText::new(*doc_name).strong().color(TEAL));
                                            ui.label(egui::RichText::new(*doc_desc).small());
                                        });
                                    }
                                    ui.add_space(6.0);
                                    ui.label(
                                        egui::RichText::new("Other Crafts & Fleet Companions")
                                            .strong()
                                            .color(GOLD),
                                    );
                                    let crafts = [
                                        ("GISCraft (giscraft-core)", "WGS84 tile math, geodesic Haversine distances, and slippy tiles. Full GIS analysis & OSM editing belong in GISCraft."),
                                        ("GTFS MCP (optional)", "Static transit stops and timetables for `travel_transit` (`stops`, `departures`)."),
                                        ("PublicTransport MCP (optional)", "Live Vienna OGD departures and service disruptions for `travel_transit` (`live`, `disruptions`)."),
                                        ("Japanophile MCP & Vienna Life (optional)", "Companion status probes and vendored offline travel knowledge."),
                                        ("Speech MCP (optional)", "Optional TTS .wav synthesis and voice transcription for Sight Chat."),
                                    ];
                                    for (c_name, c_desc) in &crafts {
                                        ui.group(|ui| {
                                            ui.label(egui::RichText::new(*c_name).strong().color(TEAL));
                                            ui.label(egui::RichText::new(*c_desc).small());
                                        });
                                    }
                                }
                            });
                        });
                    if !open {
                        self.active_dialog = None;
                    }
                }
                ActiveDialog::LicensesNotices => {
                    let mut open = true;
                    egui::Window::new("Licenses & Notices")
                        .open(&mut open)
                        .collapsible(false)
                        .resizable(false)
                        .default_width(540.0)
                        .show(ctx, |ui| {
                            ui.label(egui::RichText::new("TravelCraft Open Source Notices").strong().color(GOLD));
                            ui.separator();
                            ui.label("License: Dual MIT OR Apache-2.0");
                            ui.label("Purity Guarantee: #![forbid(unsafe_code)] enforced across all workspace crates.");
                            ui.label("Offline Thesis: 100% local sovereignty. Zero analytics, zero cloud tracking.");
                            ui.separator();
                            ui.label("Third-Party Safe Rust Crates & Data Sources:");
                            ui.label("• eframe / egui 0.37 (Emilk / egui contributors)");
                            ui.label("• rusqlite 0.41 (Bundled SQLite with WAL mode & FULL synchronicity)");
                            ui.label("• giscraft-core (Geodesic haversine distance & WGS84 tile mathematics)");
                            ui.label("• clap 4.5 & chrono 0.4 (Command line parsing & RFC 3339 timestamps)");
                            ui.label("• japanophile-mcp & vienna-life-assistant (Optional local offline knowledge companions)");
                        });
                    if !open {
                        self.active_dialog = None;
                    }
                }
                ActiveDialog::About => {
                    let mut open = true;
                    egui::Window::new("About TravelCraft")
                        .open(&mut open)
                        .collapsible(false)
                        .resizable(false)
                        .default_width(460.0)
                        .show(ctx, |ui| {
                            ui.label(egui::RichText::new("TravelCraft v0.2.0 (Alpha)").size(20.0).strong().color(GOLD));
                            ui.label(egui::RichText::new("Sovereign Chrono-Cartography & Field Guide Studio").color(TEAL));
                            ui.separator();
                            ui.label("Architecture: Pure-Rust ArtCraft pattern (1 Engine, 3 Front Ends: CLI, FastMCP, egui)");
                            ui.label("Safety: 0 unsafe blocks (#![forbid(unsafe_code)]) • 0 panics • 0 tofus");
                            ui.label("Durable State: SQLite WAL (%LOCALAPPDATA%\\travelcraft\\travelcraft.db)");
                            ui.separator();
                            ui.label(egui::RichText::new("Crafted with pair programming on the fleet workspace.").weak());
                        });
                    if !open {
                        self.active_dialog = None;
                    }
                }
                ActiveDialog::Preferences => {
                    let mut open = true;
                    egui::Window::new("Workstation Preferences (Ctrl+,)")
                        .open(&mut open)
                        .collapsible(false)
                        .resizable(false)
                        .default_width(460.0)
                        .show(ctx, |ui| {
                            ui.label(
                                egui::RichText::new("Studio Settings & Customization")
                                    .strong()
                                    .color(GOLD),
                            );
                            ui.separator();

                            ui.horizontal(|ui| {
                                ui.label("Interface Theme:");
                                let theme_label = if self.is_dark_theme {
                                    "Dark (High Contrast)"
                                } else {
                                    "Light (High Contrast)"
                                };
                                if ui.button(theme_label).clicked() {
                                    self.toggle_theme();
                                }
                            });

                            ui.horizontal(|ui| {
                                ui.label("Interface Language:");
                                let cur_loc = self.locale;
                                let loc_label =
                                    format!("{} {}", cur_loc.flag(), cur_loc.display_name());
                                egui::ComboBox::from_id_salt("pref_locale_selector")
                                    .selected_text(loc_label)
                                    .show_ui(ui, |ui| {
                                        for loc_item in travelcraft_core::i18n::AppLocale::all() {
                                            let text = format!(
                                                "{} {}",
                                                loc_item.flag(),
                                                loc_item.display_name()
                                            );
                                            let _ = ui.selectable_value(
                                                &mut self.locale,
                                                *loc_item,
                                                text,
                                            );
                                        }
                                    });
                            });

                            ui.horizontal(|ui| {
                                ui.label("Default Stay Length:");
                                if ui
                                    .add(
                                        egui::Slider::new(&mut self.stay_days, 1..=14).text("days"),
                                    )
                                    .changed()
                                {
                                    self.refresh_itinerary();
                                }
                            });

                            ui.separator();
                            ui.label(egui::RichText::new("Storage & Engine:").strong());
                            let db_p = self
                                .engine
                                .db_path()
                                .map(|p| p.display().to_string())
                                .unwrap_or_else(|| "in-memory (test)".into());
                            ui.label(format!("Database Path: {db_p}"));
                            let pack_count = self
                                .engine
                                .list_region_packs()
                                .map(|p| p.len())
                                .unwrap_or(0);
                            ui.label(format!("Imported Region Packs: {pack_count}"));
                        });
                    if !open {
                        self.active_dialog = None;
                    }
                }
                ActiveDialog::ImportRegionPack => {
                    let mut open = true;
                    egui::Window::new("Import Region Pack (Dynamic Guide Expansion)")
                        .open(&mut open)
                        .collapsible(false)
                        .resizable(false)
                        .default_width(520.0)
                        .show(ctx, |ui| {
                            ui.label(egui::RichText::new("Dynamic Offline Region Pack Loader").strong().color(GOLD));
                            ui.label("Paste region pack JSON or load a pre-bundled pack:");
                            ui.separator();

                            ui.horizontal(|ui| {
                                if ui.button("Seed Sample: Kyoto Zen Pack").clicked() {
                                    let sample = travelcraft_baedeker::RegionPack {
                                        pack_id: "kyoto_zen_pack".into(),
                                        title: "Kyoto Zen Temple & Garden Trail".into(),
                                        country_code: "JP".into(),
                                        description: "Ryoanji, Daitokuji, Tenryuji Zen rock gardens and tea culture".into(),
                                        version: "1.0.0".into(),
                                        waypoints: vec![],
                                        sights: vec![],
                                        artworks: vec![],
                                        routes: vec![],
                                    };
                                    if let Ok(js) = sample.to_json_string() {
                                        self.region_pack_json_input = js;
                                    }
                                }
                                if ui.button("Seed Sample: Salzkammergut Alpine Pack").clicked() {
                                    let sample = travelcraft_baedeker::RegionPack {
                                        pack_id: "salzkammergut_alpine_pack".into(),
                                        title: "Salzkammergut Lake & Salt Mine Tour".into(),
                                        country_code: "AT".into(),
                                        description: "Hallstatt, Bad Ischl Kaiservilla, Dachstein Ice Caves".into(),
                                        version: "1.0.0".into(),
                                        waypoints: vec![],
                                        sights: vec![],
                                        artworks: vec![],
                                        routes: vec![],
                                    };
                                    if let Ok(js) = sample.to_json_string() {
                                        self.region_pack_json_input = js;
                                    }
                                }
                            });

                            ui.add_space(4.0);
                            ui.add(
                                egui::TextEdit::multiline(&mut self.region_pack_json_input)
                                    .font(egui::TextStyle::Monospace)
                                    .desired_rows(8)
                                    .desired_width(f32::INFINITY),
                            );

                            ui.separator();
                            ui.horizontal(|ui| {
                                if ui.button("Import Pack into SQLite").clicked() {
                                    match travelcraft_baedeker::RegionPack::from_json_str(&self.region_pack_json_input) {
                                        Ok(pack) => {
                                            match self.engine.import_region_pack(&pack) {
                                                Ok(_) => {
                                                    self.status_msg = format!("Successfully imported region pack: {}", pack.title);
                                                    self.active_dialog = None;
                                                }
                                                Err(e) => {
                                                    self.status_msg = format!("Database error importing pack: {e}");
                                                }
                                            }
                                        }
                                        Err(e) => {
                                            self.status_msg = format!("Invalid Region Pack JSON: {e}");
                                        }
                                    }
                                }
                                if ui.button("Cancel").clicked() {
                                    self.active_dialog = None;
                                }
                            });
                        });
                    if !open {
                        self.active_dialog = None;
                    }
                }
            }
        }
    }
}

fn big_heading(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(27.0).strong());
}

fn section_heading(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(19.0).strong().color(GOLD));
}

fn body_text(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).size(17.5));
}

/// Chrono layer color by waypoint epoch: ancient / medieval / early modern / modern.
fn epoch_color(year_ad: i32) -> egui::Color32 {
    if year_ad < 0 {
        TEAL
    } else if year_ad < 1500 {
        GOLD
    } else if year_ad < 1900 {
        ROSE
    } else {
        egui::Color32::WHITE
    }
}

impl eframe::App for TravelCraftApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let (wheel_y, zoom_reset) = ctx.input(|i| {
            let ctrl = i.modifiers.ctrl || i.modifiers.command;
            (
                if ctrl { i.smooth_scroll_delta.y } else { 0.0 },
                ctrl && i.key_pressed(egui::Key::Num0),
            )
        });
        if wheel_y.abs() > 0.1 {
            let step = if wheel_y > 0.0 {
                1.1_f32
            } else {
                1.0 / 1.1_f32
            };
            ctx.set_zoom_factor((ctx.zoom_factor() * step).clamp(0.75, 2.0));
        } else if zoom_reset {
            ctx.set_zoom_factor(1.0);
        }
        if ui.input(|i| (i.modifiers.command || i.modifiers.ctrl) && i.key_pressed(egui::Key::J)) {
            self.chat_dock.open = !self.chat_dock.open;
        }
        if self.chat_dock.busy || self.settings.scanning || self.settings.testing {
            ui.ctx().request_repaint();
        }
        self.poll_jobs();
        if self.nearby.busy() || self.publish_job.busy() || self.transit_job.busy() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(100));
        }
        let active_tab_name = format!("{:?}", self.active_tab);
        self.chat_dock
            .poll(&self.engine, &self.selected_country_code, &active_tab_name);
        self.settings.poll(&mut self.chat_dock);
        if self.chat_dock.open_settings_requested {
            self.chat_dock.open_settings_requested = false;
            self.chat_dock.maximized = false;
            self.active_tab = ActiveViewTab::LlmSettings;
        }
        if self.is_dark_theme {
            let mut v = egui::Visuals::dark();
            v.override_text_color = Some(egui::Color32::WHITE);
            v.panel_fill = INK_BG;
            v.window_fill = CARD_BG;
            v.extreme_bg_color = INPUT_BG;
            v.code_bg_color = INPUT_BG;
            // Selection: gold-on-black, always readable.
            v.selection.bg_fill = GOLD;
            v.selection.stroke = egui::Stroke::new(2.0, egui::Color32::BLACK);
            v.hyperlink_color = GOLD;
            v.window_stroke = egui::Stroke::new(2.0, LINE_BRIGHT);
            v.widgets.noninteractive.fg_stroke = egui::Stroke::new(2.0, PAPER);
            v.widgets.inactive.fg_stroke = egui::Stroke::new(2.0, PAPER);
            v.widgets.inactive.bg_stroke = egui::Stroke::new(2.0, LINE_BRIGHT);
            v.widgets.hovered.fg_stroke = egui::Stroke::new(2.0, egui::Color32::BLACK);
            v.widgets.hovered.bg_fill = GOLD;
            v.widgets.active.fg_stroke = egui::Stroke::new(2.0, egui::Color32::BLACK);
            v.widgets.active.bg_fill = TEAL;
            // Focus outline for keyboard users.
            v.widgets.open.fg_stroke = egui::Stroke::new(3.0, GOLD);
            ui.ctx().set_visuals(v);
        } else {
            let mut v = egui::Visuals::light();
            v.override_text_color = Some(egui::Color32::BLACK);
            v.weak_text_color = Some(egui::Color32::BLACK);
            v.panel_fill = egui::Color32::WHITE;
            v.window_fill = egui::Color32::WHITE;
            v.extreme_bg_color = egui::Color32::WHITE;
            v.faint_bg_color = egui::Color32::WHITE;
            v.selection.bg_fill = egui::Color32::from_rgb(10, 25, 60);
            v.selection.stroke = egui::Stroke::new(2.0, egui::Color32::WHITE);
            v.hyperlink_color = egui::Color32::from_rgb(140, 80, 0);
            v.window_stroke = egui::Stroke::new(2.0, egui::Color32::from_rgb(10, 25, 60));
            v.widgets.noninteractive.fg_stroke = egui::Stroke::new(2.0, egui::Color32::BLACK);
            v.widgets.inactive.fg_stroke = egui::Stroke::new(2.0, egui::Color32::BLACK);
            v.widgets.inactive.bg_stroke =
                egui::Stroke::new(2.0, egui::Color32::from_rgb(10, 25, 60));
            v.widgets.hovered.bg_fill = GOLD;
            v.widgets.hovered.fg_stroke = egui::Stroke::new(2.0, egui::Color32::BLACK);
            v.widgets.active.bg_fill = TEAL;
            v.widgets.active.fg_stroke = egui::Stroke::new(2.0, egui::Color32::BLACK);
            v.widgets.open.fg_stroke = egui::Stroke::new(3.0, egui::Color32::from_rgb(10, 25, 60));
            ui.ctx().set_visuals(v);
        }

        // Global Keyboard Shortcuts
        ui.input(|i| {
            if (i.modifiers.command && i.key_pressed(egui::Key::P) && i.modifiers.shift)
                || (i.modifiers.command && i.key_pressed(egui::Key::K))
            {
                self.active_dialog = Some(ActiveDialog::CommandPalette);
            }
            if (i.modifiers.command && i.key_pressed(egui::Key::Slash))
                || i.key_pressed(egui::Key::F1)
            {
                self.active_dialog = Some(ActiveDialog::KeyboardShortcuts);
            }
            if i.modifiers.command && i.key_pressed(egui::Key::N) {
                self.stay_days = 3;
                self.refresh_itinerary();
                self.status_msg = "Created new 3-day itinerary".to_string();
            }
            if i.modifiers.command && i.key_pressed(egui::Key::O) {
                self.active_tab = ActiveViewTab::Journal;
                self.status_msg = "Opened Travel Journal".to_string();
            }
            if i.modifiers.command && i.key_pressed(egui::Key::S) {
                self.save_journal_entry();
            }
            if i.modifiers.command && i.key_pressed(egui::Key::E) {
                self.export_dossier_html();
            }
            if i.modifiers.command && i.key_pressed(egui::Key::Comma) {
                self.active_dialog = Some(ActiveDialog::Preferences);
            }
            if i.modifiers.command && i.key_pressed(egui::Key::F) {
                self.focus_selected();
            }
            if i.modifiers.command && i.key_pressed(egui::Key::W) {
                self.active_dialog = None;
            }
            if i.modifiers.command && i.key_pressed(egui::Key::Q) {
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            }
        });

        // 1. STANDARD STORYTOLD CRAFT 8-MENU BAR
        egui::Panel::top("desktop_menu_bar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                // Menu 1: File
                ui.menu_button("File", |ui| {
                    if ui.button("New Itinerary (Ctrl+N)").clicked() {
                        self.stay_days = 3;
                        self.refresh_itinerary();
                        self.status_msg = "Created new 3-day itinerary".to_string();
                        ui.close();
                    }
                    if ui.button("Open Journal (Ctrl+O)").clicked() {
                        self.active_tab = ActiveViewTab::Journal;
                        self.status_msg = "Opened Travel Journal".to_string();
                        ui.close();
                    }
                    ui.menu_button("Go to ▸", |ui| {
                        if ui.button("Vienna Stephansdom").clicked() {
                            self.selected_country_code = "AT".into();
                            self.selected_waypoint_id = Some("at_stephansdom".into());
                            self.focus_selected();
                            ui.close();
                        }
                        if ui.button("Tokyo Nihonbashi").clicked() {
                            self.selected_country_code = "JP".into();
                            self.selected_waypoint_id = Some("jp_nihonbashi".into());
                            self.focus_selected();
                            ui.close();
                        }
                        if ui.button("Kyoto Fushimi Inari").clicked() {
                            self.selected_country_code = "JP".into();
                            self.selected_waypoint_id = Some("jp_fushimi".into());
                            self.focus_selected();
                            ui.close();
                        }
                    });
                    if ui.button("Save Journal (Ctrl+S)").clicked() {
                        self.save_journal_entry();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Export Dossier / HTML (Ctrl+E)").clicked() {
                        self.export_dossier_html();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Close (Ctrl+W)").clicked() {
                        self.active_dialog = None;
                        ui.close();
                    }
                    if ui.button("Quit (Ctrl+Q)").clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });

                // Menu 2: Edit
                ui.menu_button("Edit", |ui| {
                    if ui.button("Preferences... (Ctrl+,)").clicked() {
                        self.active_dialog = Some(ActiveDialog::Preferences);
                        ui.close();
                    }
                });

                // Menu 3: View
                ui.menu_button("View", |ui| {
                    if ui.button("Vienna / Tokyo maps").clicked() {
                        self.active_tab = ActiveViewTab::CityMap;
                        ui.close();
                    }
                    if ui.button("Trip kanban").clicked() {
                        self.active_tab = ActiveViewTab::Kanban;
                        ui.close();
                    }
                    if ui.button("Chrono-Waypoint Timeline").clicked() {
                        self.active_tab = ActiveViewTab::WaypointDetail;
                        ui.close();
                    }
                    if ui.button("SightLens Inspector").clicked() {
                        self.active_tab = ActiveViewTab::SightLens;
                        ui.close();
                    }
                    if ui.button("Travel Journal").clicked() {
                        self.active_tab = ActiveViewTab::Journal;
                        ui.close();
                    }
                    if ui.button("Sight Chat").clicked() {
                        self.active_tab = ActiveViewTab::SightChat;
                        ui.close();
                    }
                    if ui.button("Sensory Atmosphere").clicked() {
                        self.active_tab = ActiveViewTab::SensoryAtmosphere;
                        ui.close();
                    }
                    if ui.button("Route Planner").clicked() {
                        self.active_tab = ActiveViewTab::RoutePlanner;
                        ui.close();
                    }
                    if ui.button("Stay Itineraries").clicked() {
                        self.active_tab = ActiveViewTab::Itineraries;
                        ui.close();
                    }
                    if ui.button("Fleet Transit").clicked() {
                        self.active_tab = ActiveViewTab::Transit;
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Focus Selected Waypoint (Ctrl+F)").clicked() {
                        self.focus_selected();
                        ui.close();
                    }
                    if ui.button("Center & Reset Map Viewport").clicked() {
                        self.reset_active_map();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Country sketch (chrono map)").clicked() {
                        self.active_tab = ActiveViewTab::ChronoMap;
                        ui.close();
                    }
                    ui.separator();
                    ui.menu_button("Theme ▸", |ui| {
                        if ui.button("Dark High Contrast").clicked() {
                            if !self.is_dark_theme {
                                self.toggle_theme();
                            }
                            ui.close();
                        }
                        if ui.button("Light High Contrast").clicked() {
                            if self.is_dark_theme {
                                self.toggle_theme();
                            }
                            ui.close();
                        }
                    });
                });

                // Menu 4: Insert
                ui.menu_button("Insert", |ui| {
                    if ui.button("Insert Photo Entry...").clicked() {
                        self.active_tab = ActiveViewTab::SightLens;
                        self.status_msg =
                            "Enter photo URI or paste coordinate for SightLens entry".to_string();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Import Region Pack...").clicked() {
                        self.active_dialog = Some(ActiveDialog::ImportRegionPack);
                        ui.close();
                    }
                });

                // Menu 5: Modify
                ui.menu_button("Modify", |ui| {
                    ui.menu_button("Adjust Stay Duration ▸", |ui| {
                        for d in [1u32, 2, 3, 5, 7, 14] {
                            if ui.button(format!("{d} Days")).clicked() {
                                self.stay_days = d;
                                self.refresh_itinerary();
                                ui.close();
                            }
                        }
                    });
                });

                // Menu 6: Commands
                ui.menu_button("Commands", |ui| {
                    if ui.button("Shorten route").clicked() {
                        self.shorten_route();
                        ui.close();
                    }
                    if !self.fleet.is_empty() && ui.button("Check connected servers").clicked() {
                        self.active_tab = ActiveViewTab::Transit;
                        self.run_transit("status");
                        ui.close();
                    }
                    if ui.button("Find nearby...").clicked() {
                        self.active_tab = ActiveViewTab::Nearby;
                        ui.close();
                    }
                    if let Some(hub) =
                        connections_view::ConnectionsState::url(&self.engine, INTEL_HUB_SETTING)
                    {
                        if ui.button("Publish current sight to Intel Hub").clicked() {
                            self.start_publish(hub);
                            ui.close();
                        }
                    }
                    if ui.button("Query Offline Sight Chat").clicked() {
                        self.active_tab = ActiveViewTab::SightChat;
                        ui.close();
                    }
                });

                // Menu 7: Window
                ui.menu_button("Window", |ui| {
                    if ui.button("Reset Layout").clicked() {
                        self.active_tab = ActiveViewTab::CityMap;
                        self.city_canvas.go_home();
                        self.status_msg = "Reset workstation layout to the city map".to_string();
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Map Viewport").clicked() {
                        self.active_tab = ActiveViewTab::CityMap;
                        ui.close();
                    }
                    if ui.button("Trip kanban").clicked() {
                        self.active_tab = ActiveViewTab::Kanban;
                        ui.close();
                    }
                    if ui.button("Sights Inspector").clicked() {
                        self.active_tab = ActiveViewTab::WaypointDetail;
                        ui.close();
                    }
                    if ui.button("Dossier Drawer").clicked() {
                        self.active_tab = ActiveViewTab::Itineraries;
                        ui.close();
                    }
                });

                // Menu 8: Help (10-Item Craft Help Menu Standard)
                ui.menu_button("Help", |ui| {
                    if ui.button("Command Palette... (Ctrl+K)").clicked() {
                        self.active_dialog = Some(ActiveDialog::CommandPalette);
                        ui.close();
                    }
                    if ui.button("Keyboard Shortcuts... (F1)").clicked() {
                        self.active_dialog = Some(ActiveDialog::KeyboardShortcuts);
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Getting Started...").clicked() {
                        self.active_dialog =
                            Some(ActiveDialog::HelpCenter(HelpCenterTab::GetStarted));
                        ui.close();
                    }
                    if ui.button("Usage (GUI, CLI & MCP)...").clicked() {
                        self.active_dialog = Some(ActiveDialog::HelpCenter(HelpCenterTab::Usage));
                        ui.close();
                    }
                    if ui.button("Tips & Tricks...").clicked() {
                        self.active_dialog =
                            Some(ActiveDialog::HelpCenter(HelpCenterTab::TipsAndTricks));
                        ui.close();
                    }
                    if ui.button("Common Pitfalls & Safety...").clicked() {
                        self.active_dialog =
                            Some(ActiveDialog::HelpCenter(HelpCenterTab::PitfallsAndSafety));
                        ui.close();
                    }
                    if ui.button("Planned Extensions...").clicked() {
                        self.active_dialog =
                            Some(ActiveDialog::HelpCenter(HelpCenterTab::PlannedExtensions));
                        ui.close();
                    }
                    if ui.button("Bundled Skills...").clicked() {
                        self.active_dialog = Some(ActiveDialog::HelpCenter(HelpCenterTab::Skills));
                        ui.close();
                    }
                    if ui.button("Project Files & Docs...").clicked() {
                        self.active_dialog =
                            Some(ActiveDialog::HelpCenter(HelpCenterTab::ProjectDocs));
                        ui.close();
                    }
                    ui.separator();
                    if ui.button("Licenses & Notices...").clicked() {
                        self.active_dialog = Some(ActiveDialog::LicensesNotices);
                        ui.close();
                    }
                    if ui.button("Welcome Screen...").clicked() {
                        self.welcome.open = true;
                        ui.close();
                    }
                    if ui.button("About TravelCraft").clicked() {
                        self.active_dialog = Some(ActiveDialog::About);
                        ui.close();
                    }
                });

                // Right quick toggles & sovereignty badge
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        egui::RichText::new("100% Safe Rust • 0 Unsafe • Zero Tofu")
                            .color(TEAL)
                            .small(),
                    );
                    ui.separator();

                    let cur_loc = self.locale;
                    let loc_label = format!("{} {}", cur_loc.flag(), cur_loc.code().to_uppercase());
                    egui::ComboBox::from_id_salt("topbar_locale_selector")
                        .selected_text(loc_label)
                        .show_ui(ui, |ui| {
                            for loc_item in travelcraft_core::i18n::AppLocale::all() {
                                let text =
                                    format!("{} {}", loc_item.flag(), loc_item.display_name());
                                let _ = ui.selectable_value(&mut self.locale, *loc_item, text);
                            }
                        });

                    let theme_icon = if self.is_dark_theme {
                        "Dark HC"
                    } else {
                        "Light HC"
                    };
                    if ui.button(theme_icon).clicked() {
                        self.toggle_theme();
                    }

                    // Edition Switcher in top bar
                    ui.menu_button(
                        if self.selected_country_code == "JP" {
                            "🇯🇵 JapanCraft"
                        } else {
                            "🇦🇹 AustriaCraft"
                        },
                        |ui| {
                            if ui.button("🇯🇵 JapanCraft (Edo to Neo-Tokyo)").clicked() {
                                self.selected_country_code = "JP".to_string();
                                self.selected_waypoint_id = Some("jp_nihonbashi".to_string());
                                self.city_canvas
                                    .set_city(travelcraft_core::cities::TravelCity::Tokyo);
                                self.optimized_route = self.engine.plan_optimized_route("JP").ok();
                                self.refresh_itinerary();
                                self.status_msg = "Loaded JapanCraft Edition".to_string();
                                ui.close();
                            }
                            if ui.button("🇦🇹 AustriaCraft (Habsburg to Alpine)").clicked() {
                                self.selected_country_code = "AT".to_string();
                                self.selected_waypoint_id = Some("at_stephansdom".to_string());
                                self.city_canvas
                                    .set_city(travelcraft_core::cities::TravelCity::Vienna);
                                self.optimized_route = self.engine.plan_optimized_route("AT").ok();
                                self.refresh_itinerary();
                                self.status_msg = "Loaded AustriaCraft Edition".to_string();
                                ui.close();
                            }
                        },
                    );
                });
            });
        });

        // 2. SUB-BAR: Tab navigation & Status
        egui::Panel::top("sub_bar").show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading("TravelCraft - Chrono-Cartography Studio");
                ui.separator();
                if ui
                    .selectable_label(self.active_tab == ActiveViewTab::CityMap, "Maps")
                    .clicked()
                {
                    self.active_tab = ActiveViewTab::CityMap;
                }
                if ui
                    .selectable_label(self.active_tab == ActiveViewTab::Kanban, "Kanban")
                    .clicked()
                {
                    self.active_tab = ActiveViewTab::Kanban;
                }
                if ui
                    .selectable_label(self.active_tab == ActiveViewTab::Cartridges, "Cartridges")
                    .clicked()
                {
                    self.active_tab = ActiveViewTab::Cartridges;
                }
                if ui
                    .selectable_label(self.active_tab == ActiveViewTab::Notebook, "Notebook")
                    .clicked()
                {
                    self.active_tab = ActiveViewTab::Notebook;
                }
                for (tab, key) in [
                    (
                        ActiveViewTab::WaypointDetail,
                        travelcraft_core::i18n::I18nKey::TabWaypointDetail,
                    ),
                    (
                        ActiveViewTab::SensoryAtmosphere,
                        travelcraft_core::i18n::I18nKey::TabSensoryAtmosphere,
                    ),
                    (
                        ActiveViewTab::RoutePlanner,
                        travelcraft_core::i18n::I18nKey::TabRoutePlanner,
                    ),
                    (
                        ActiveViewTab::Itineraries,
                        travelcraft_core::i18n::I18nKey::TabItineraries,
                    ),
                    (
                        ActiveViewTab::SightLens,
                        travelcraft_core::i18n::I18nKey::TabSightLens,
                    ),
                    (
                        ActiveViewTab::SightChat,
                        travelcraft_core::i18n::I18nKey::TabSightChat,
                    ),
                    (
                        ActiveViewTab::Journal,
                        travelcraft_core::i18n::I18nKey::TabJournal,
                    ),
                    (
                        ActiveViewTab::Transit,
                        travelcraft_core::i18n::I18nKey::TabTransit,
                    ),
                ] {
                    let label = travelcraft_core::i18n::t(key, self.locale);
                    if ui.selectable_label(self.active_tab == tab, label).clicked() {
                        self.active_tab = tab;
                    }
                }
                if ui
                    .selectable_label(self.active_tab == ActiveViewTab::Nearby, "Nearby")
                    .clicked()
                {
                    self.active_tab = ActiveViewTab::Nearby;
                }
                if ui
                    .selectable_label(
                        self.active_tab == ActiveViewTab::VirtualTravel,
                        "Virtual Travel",
                    )
                    .clicked()
                {
                    self.active_tab = ActiveViewTab::VirtualTravel;
                }
                if ui
                    .selectable_label(
                        self.active_tab == ActiveViewTab::Transmigrate500,
                        "500 Places",
                    )
                    .clicked()
                {
                    self.active_tab = ActiveViewTab::Transmigrate500;
                }
                ui.separator();
                if ui
                    .selectable_label(
                        self.active_tab == ActiveViewTab::LlmSettings,
                        "LLM & Settings",
                    )
                    .clicked()
                {
                    self.active_tab = ActiveViewTab::LlmSettings;
                }
                ui.separator();
                if ui
                    .selectable_label(self.chat_dock.open, "Chat (Ctrl+J)")
                    .clicked()
                {
                    self.chat_dock.open = !self.chat_dock.open;
                }
                ui.separator();
                ui.label(&self.status_msg);
            });
        });

        // Render modal/popup dialogs (Help suite & Preferences)
        self.render_dialogs(ui.ctx());

        // LEFT PANEL: Country & Waypoint Selector & Sovereign Knowledge Tree
        egui::Panel::left("left_waypoint_tree")
            .resizable(true)
            .default_size(240.0)
            .size_range(170.0..=420.0)
            .show(ui, |ui| {
                ui.set_width(330.0);
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.label(
                        egui::RichText::new("Country Edition")
                            .size(17.0)
                            .strong()
                            .color(GOLD),
                    );
                    ui.horizontal(|ui| {
                        let jp_sel = self.selected_country_code == "JP";
                        if ui.selectable_label(jp_sel, "🗾 JapanCraft").clicked() {
                            self.selected_country_code = "JP".to_string();
                            self.selected_waypoint_id = Some("jp_nihonbashi".to_string());
                            self.selected_info_item_id = None;
                            self.optimized_route = self.engine.plan_optimized_route("JP").ok();
                            self.refresh_itinerary();
                            self.map_zoom = 1.0;
                            self.map_pan = egui::Vec2::ZERO;
                            self.status_msg = "Selected JapanCraft Edition".to_string();
                        }
                        let at_sel = self.selected_country_code == "AT";
                        if ui.selectable_label(at_sel, "🏰 AustriaCraft").clicked() {
                            self.selected_country_code = "AT".to_string();
                            self.selected_waypoint_id = Some("at_stephansdom".to_string());
                            self.selected_info_item_id = None;
                            self.optimized_route = self.engine.plan_optimized_route("AT").ok();
                            self.refresh_itinerary();
                            self.map_zoom = 1.0;
                            self.map_pan = egui::Vec2::ZERO;
                            self.status_msg = "Selected AustriaCraft Edition".to_string();
                        }
                    });

                    ui.add_space(8.0);
                    ui.separator();

                    if let Some(country) = self.current_country() {
                        ui.label(
                            egui::RichText::new(&country.title)
                                .size(15.0)
                                .strong()
                                .color(TEAL),
                        );
                        ui.label(
                            egui::RichText::new(&country.subtitle)
                                .size(13.0)
                                .color(MIST),
                        );
                        ui.add_space(8.0);

                        // SEARCH / FILTER INPUT
                        ui.horizontal(|ui| {
                            ui.label(egui::RichText::new("🔍").size(14.0));
                            ui.add(
                                egui::TextEdit::singleline(&mut self.tree_search_query)
                                    .hint_text("Filter intel (schnitzel, onsen, beisl)...")
                                    .desired_width(220.0),
                            );
                            if !self.tree_search_query.is_empty() && ui.small_button("✖").clicked()
                            {
                                self.tree_search_query.clear();
                            }
                        });
                        ui.add_space(6.0);

                        let query = self.tree_search_query.trim().to_lowercase();

                        // SECTION 1: Chrono-Waypoints
                        let is_search_active = !query.is_empty();
                        egui::CollapsingHeader::new(
                            egui::RichText::new("📍 Chrono-Waypoints & Path")
                                .size(15.0)
                                .strong()
                                .color(GOLD),
                        )
                        .default_open(true)
                        .show(ui, |ui| {
                            for route in &country.curated_routes {
                                ui.label(
                                    egui::RichText::new(format!("Route: {}", route.title))
                                        .size(12.0)
                                        .color(MIST),
                                );
                                for wp in &route.waypoints {
                                    if is_search_active
                                        && !wp.name.to_lowercase().contains(&query)
                                        && !wp.region.to_lowercase().contains(&query)
                                        && !wp.historic_narrative.to_lowercase().contains(&query)
                                        && !wp
                                            .culinary_specialty
                                            .iter()
                                            .any(|c| c.to_lowercase().contains(&query))
                                    {
                                        continue;
                                    }
                                    let is_wp_sel =
                                        self.selected_waypoint_id.as_deref() == Some(&wp.id);
                                    let wp_title = format!(
                                        "{} [{}] {}",
                                        if is_wp_sel { "▶" } else { "•" },
                                        wp.year_ad,
                                        wp.name
                                    );
                                    if ui
                                        .selectable_label(
                                            is_wp_sel,
                                            egui::RichText::new(wp_title).size(13.5),
                                        )
                                        .clicked()
                                    {
                                        self.selected_waypoint_id = Some(wp.id.clone());
                                        self.selected_info_item_id = None;
                                        self.active_tab = ActiveViewTab::WaypointDetail;
                                        self.status_msg = format!("Inspecting {}", wp.name);
                                    }
                                }
                            }
                        });

                        ui.add_space(6.0);

                        // SECTION 2: Sovereign Knowledge Tree (Japan or Austria)
                        let tree_title = if self.selected_country_code == "AT" {
                            "🌳 AustriaCraft Knowledge Tree"
                        } else {
                            "🌳 JapanCraft Knowledge Tree"
                        };
                        egui::CollapsingHeader::new(
                            egui::RichText::new(tree_title)
                                .size(15.0)
                                .strong()
                                .color(GOLD),
                        )
                        .default_open(true)
                        .show(ui, |ui| {
                            let tree = travelcraft_baedeker::BaedekerCatalog::get_knowledge_tree(
                                &self.selected_country_code,
                            );
                            for branch in tree.iter().flat_map(|t| &t.branches) {
                                let matching_items: Vec<&travelcraft_baedeker::InfoTopicItem> =
                                    branch
                                        .items
                                        .iter()
                                        .filter(|item| {
                                            if query.is_empty() {
                                                true
                                            } else {
                                                item.title.to_lowercase().contains(&query)
                                                    || item.subtitle.to_lowercase().contains(&query)
                                                    || item.body.to_lowercase().contains(&query)
                                                    || item
                                                        .tags
                                                        .iter()
                                                        .any(|t| t.to_lowercase().contains(&query))
                                            }
                                        })
                                        .collect();

                                if is_search_active && matching_items.is_empty() {
                                    continue;
                                }

                                let branch_header = if is_search_active {
                                    format!(
                                        "{} {} ({})",
                                        branch.icon,
                                        branch.title,
                                        matching_items.len()
                                    )
                                } else {
                                    format!("{} {}", branch.icon, branch.title)
                                };

                                egui::CollapsingHeader::new(
                                    egui::RichText::new(branch_header)
                                        .size(13.5)
                                        .strong()
                                        .color(TEAL),
                                )
                                .default_open(is_search_active || true)
                                .show(ui, |ui| {
                                    for item in matching_items {
                                        let is_item_sel =
                                            self.selected_info_item_id.as_deref() == Some(&item.id);
                                        let item_title = format!(
                                            "{} {}",
                                            if is_item_sel { "▶" } else { "•" },
                                            item.title
                                        );
                                        let label = egui::RichText::new(item_title)
                                            .size(13.0)
                                            .color(if is_item_sel { GOLD } else { PAPER });
                                        if ui.selectable_label(is_item_sel, label).clicked() {
                                            self.selected_info_item_id = Some(item.id.clone());
                                            self.selected_waypoint_id = None;
                                            self.active_tab = ActiveViewTab::WaypointDetail;
                                            self.status_msg =
                                                format!("Selected intel: {}", item.title);
                                        }
                                    }
                                });
                            }
                        });
                    }
                });
            });

        // RIGHT PANEL: Ctrl+J Advisor Chat Dock
        if self.chat_dock.open {
            let max_w = if self.chat_dock.maximized {
                760.0
            } else {
                480.0
            };
            let default_w = if self.chat_dock.maximized {
                620.0
            } else {
                360.0
            };
            egui::Panel::right("travel_chat_dock")
                .default_size(default_w)
                .min_size(280.0)
                .max_size(max_w)
                .resizable(true)
                .show(ui, |ui| {
                    self.chat_dock.ui(
                        ui,
                        &self.engine,
                        &self.selected_country_code,
                        &active_tab_name,
                    );
                });
        }

        // CENTRAL PANEL
        egui::CentralPanel::default().show(ui, |ui| {
            match self.active_tab {
                ActiveViewTab::CityMap => {
                    if let Some(pick) = city_map::show(ui, &mut self.city_canvas) {
                        if pick.id.starts_with("at_") {
                            self.selected_country_code = "AT".to_string();
                            self.selected_waypoint_id = Some(pick.id.clone());
                        } else if pick.id.starts_with("jp_") {
                            self.selected_country_code = "JP".to_string();
                            self.selected_waypoint_id = Some(pick.id.clone());
                        }
                        self.status_msg = format!("Map: {} ({:.4}, {:.4})", pick.name, pick.lat, pick.lon);
                    }
                }
                ActiveViewTab::Kanban => {
                    if let Some(jump) = kanban_view::show(ui, &self.engine, &mut self.kanban_draft)
                    {
                        self.open_on_map(jump.lat, jump.lon, &jump.label);
                    }
                }
                ActiveViewTab::ChronoMap => {
                    big_heading(ui, "Chrono-Cartographic Interactive Map (WGS84 Mercator)");
                    body_text(
                        ui,
                        "True geographic projection with historical route corridors, coastlines, waterways & culture pins. Drag to pan, scroll to zoom.",
                    );
                    ui.add_space(6.0);

                    let bbox = if self.selected_country_code == "AT" {
                        (46.6, 49.2, 9.5, 17.5)
                    } else {
                        (33.0, 38.5, 131.0, 141.5)
                    };

                    let wps = self.all_waypoints_flat();
                    let tree_items = travelcraft_baedeker::BaedekerCatalog::all_tree_items(
                        &self.selected_country_code,
                    );

                    // Map controls & Quick Jumps
                    ui.horizontal(|ui| {
                        if ui.button("Zoom -").clicked() {
                            self.map_zoom = (self.map_zoom / 1.25).clamp(0.5, 12.0);
                        }
                        if ui.button("Center & Reset").clicked() {
                            self.map_zoom = 1.0;
                            self.map_pan = egui::Vec2::ZERO;
                        }
                        if ui.button("Zoom +").clicked() {
                            self.map_zoom = (self.map_zoom * 1.25).clamp(0.5, 12.0);
                        }
                        ui.label(
                            egui::RichText::new(format!("Zoom {:.1}x", self.map_zoom))
                                .size(15.0)
                                .color(GOLD),
                        );
                        ui.separator();
                        if self.selected_country_code == "AT" {
                            if ui.button("📍 Vienna Basin").clicked() {
                                self.center_map_on(48.2085, 16.3738, 4.0);
                            }
                            if ui.button("🏔️ Salzkammergut").clicked() {
                                self.center_map_on(47.5622, 13.6493, 3.5);
                            }
                            if ui.button("🇦🇹 Full Country").clicked() {
                                self.map_zoom = 1.0;
                                self.map_pan = egui::Vec2::ZERO;
                            }
                        } else {
                            if ui.button("📍 Tokyo & Edo").clicked() {
                                self.center_map_on(35.6840, 139.7745, 3.5);
                            }
                            if ui.button("⛩️ Kyoto & Kansai").clicked() {
                                self.center_map_on(34.9671, 135.7727, 3.5);
                            }
                            if ui.button("🇯🇵 Full Country").clicked() {
                                self.map_zoom = 1.0;
                                self.map_pan = egui::Vec2::ZERO;
                            }
                        }
                    });

                    ui.add_space(4.0);

                    let (rect, response) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 440.0),
                        egui::Sense::click_and_drag(),
                    );

                    // Wheel zoom
                    let wheel = ui.input(|i| i.smooth_scroll_delta.y);
                    if response.hovered() && wheel != 0.0 {
                        let factor = (1.0_f32 + wheel * 0.0015).clamp(0.8, 1.25);
                        self.map_zoom = (self.map_zoom * factor).clamp(0.5, 12.0);
                    }
                    // Drag pan
                    if response.dragged() {
                        self.map_pan += response.drag_delta();
                    }

                    // Click detection
                    if response.clicked() {
                        if let Some(pos) = response.interact_pointer_pos() {
                            let mut clicked_wp: Option<String> = None;
                            let mut best_d = 28.0;
                            for w in &wps {
                                let p = project_coords(
                                    w.lat,
                                    w.lon,
                                    bbox,
                                    rect,
                                    self.map_pan,
                                    self.map_zoom,
                                );
                                let d = (p - pos).length();
                                if d < best_d {
                                    best_d = d;
                                    clicked_wp = Some(w.id.clone());
                                }
                            }
                            if let Some(id) = clicked_wp {
                                self.selected_waypoint_id = Some(id.clone());
                                self.selected_info_item_id = None;
                                self.status_msg = format!("Map selected waypoint {}", id);
                            } else {
                                // Check culture / gastronomy pins
                                for item in &tree_items {
                                    if let (Some(lat), Some(lon)) = (item.lat, item.lon) {
                                        let p = project_coords(
                                            lat,
                                            lon,
                                            bbox,
                                            rect,
                                            self.map_pan,
                                            self.map_zoom,
                                        );
                                        let d = (p - pos).length();
                                        if d < 22.0 {
                                            self.selected_info_item_id = Some(item.id.clone());
                                            self.selected_waypoint_id = None;
                                            self.status_msg =
                                                format!("Map selected intel: {}", item.title);
                                            break;
                                        }
                                    }
                                }
                            }
                        }
                    }

                    let painter = ui.painter();

                    // 1. Deep ocean / dark ink canvas
                    painter.rect_filled(rect, 6.0, egui::Color32::from_rgb(6, 12, 26));
                    painter.rect_stroke(
                        rect,
                        6.0,
                        egui::Stroke::new(2.5, GOLD),
                        egui::StrokeKind::Inside,
                    );

                    // 2. Graticule Lat/Lon Grid lines & Coordinate labels
                    let (grid_lats, grid_lons): (&[f64], &[f64]) =
                        if self.selected_country_code == "AT" {
                            (
                                &[47.0, 48.0, 49.0],
                                &[10.0, 12.0, 14.0, 15.0, 16.0, 17.0],
                            )
                        } else {
                            (
                                &[34.0, 35.0, 36.0, 37.0, 38.0],
                                &[132.0, 134.0, 136.0, 138.0, 140.0],
                            )
                        };

                    for &lat in grid_lats {
                        let p1 = project_coords(lat, bbox.2, bbox, rect, self.map_pan, self.map_zoom);
                        let p2 = project_coords(lat, bbox.3, bbox, rect, self.map_pan, self.map_zoom);
                        painter.line_segment(
                            [p1, p2],
                            egui::Stroke::new(1.0, egui::Color32::from_rgb(25, 45, 75)),
                        );
                        if rect.contains(p1 + egui::vec2(10.0, 0.0)) {
                            painter.text(
                                p1 + egui::vec2(6.0, -10.0),
                                egui::Align2::LEFT_BOTTOM,
                                format!("{:.0}° N", lat),
                                egui::FontId::proportional(11.0),
                                egui::Color32::from_rgb(70, 115, 165),
                            );
                        }
                    }

                    for &lon in grid_lons {
                        let p1 = project_coords(bbox.0, lon, bbox, rect, self.map_pan, self.map_zoom);
                        let p2 = project_coords(bbox.1, lon, bbox, rect, self.map_pan, self.map_zoom);
                        painter.line_segment(
                            [p1, p2],
                            egui::Stroke::new(1.0, egui::Color32::from_rgb(25, 45, 75)),
                        );
                        if rect.contains(p2 + egui::vec2(0.0, 10.0)) {
                            painter.text(
                                p2 + egui::vec2(4.0, 4.0),
                                egui::Align2::LEFT_TOP,
                                format!("{:.0}° E", lon),
                                egui::FontId::proportional(11.0),
                                egui::Color32::from_rgb(70, 115, 165),
                            );
                        }
                    }

                    // 3. Vector Landmass: Regional Hulls Fill, Coastlines & Major Cities
                    let hulls = if self.selected_country_code == "AT" {
                        AUSTRIA_LAND_HULLS
                    } else {
                        JAPAN_LAND_HULLS
                    };
                    for hull in hulls {
                        let hull_pts: Vec<egui::Pos2> = hull
                            .iter()
                            .map(|&(lat, lon)| {
                                project_coords(lat, lon, bbox, rect, self.map_pan, self.map_zoom)
                            })
                            .collect();
                        painter.add(egui::Shape::convex_polygon(
                            hull_pts,
                            egui::Color32::from_rgb(16, 26, 42),
                            egui::Stroke::NONE,
                        ));
                    }

                    if self.selected_country_code == "AT" {
                        // Austria national border
                        let border_pts: Vec<egui::Pos2> = AUSTRIA_BORDER
                            .iter()
                            .map(|&(lat, lon)| {
                                project_coords(lat, lon, bbox, rect, self.map_pan, self.map_zoom)
                            })
                            .collect();
                        for w in border_pts.windows(2) {
                            painter.line_segment(
                                [w[0], w[1]],
                                egui::Stroke::new(2.5, egui::Color32::from_rgb(60, 120, 185)),
                            );
                        }

                        // Danube River (Blue-Cyan glowing waterway)
                        let danube_pts: Vec<egui::Pos2> = AUSTRIA_DANUBE
                            .iter()
                            .map(|&(lat, lon)| {
                                project_coords(lat, lon, bbox, rect, self.map_pan, self.map_zoom)
                            })
                            .collect();
                        for w in danube_pts.windows(2) {
                            // Outer glow
                            painter.line_segment(
                                [w[0], w[1]],
                                egui::Stroke::new(
                                    6.0,
                                    egui::Color32::from_rgba_unmultiplied(65, 165, 245, 50),
                                ),
                            );
                            // River core
                            painter.line_segment(
                                [w[0], w[1]],
                                egui::Stroke::new(3.5, egui::Color32::from_rgb(65, 165, 245)),
                            );
                        }

                        // High Alpine Spine
                        let alpine_pts: Vec<egui::Pos2> = AUSTRIA_ALPINE_SPINE
                            .iter()
                            .map(|&(lat, lon)| {
                                project_coords(lat, lon, bbox, rect, self.map_pan, self.map_zoom)
                            })
                            .collect();
                        for w in alpine_pts.windows(2) {
                            painter.line_segment(
                                [w[0], w[1]],
                                egui::Stroke::new(2.0, egui::Color32::from_rgb(180, 215, 245)),
                            );
                        }
                    } else {
                        // Japan Honshu coastline
                        let honshu_pts: Vec<egui::Pos2> = JAPAN_HONSHU
                            .iter()
                            .map(|&(lat, lon)| {
                                project_coords(lat, lon, bbox, rect, self.map_pan, self.map_zoom)
                            })
                            .collect();
                        for w in honshu_pts.windows(2) {
                            painter.line_segment(
                                [w[0], w[1]],
                                egui::Stroke::new(2.5, egui::Color32::from_rgb(55, 115, 180)),
                            );
                        }

                        // Lake Biwa
                        let biwa_pts: Vec<egui::Pos2> = JAPAN_LAKE_BIWA
                            .iter()
                            .map(|&(lat, lon)| {
                                project_coords(lat, lon, bbox, rect, self.map_pan, self.map_zoom)
                            })
                            .collect();
                        for w in biwa_pts.windows(2) {
                            painter.line_segment(
                                [w[0], w[1]],
                                egui::Stroke::new(2.5, egui::Color32::from_rgb(70, 190, 240)),
                            );
                        }
                    }

                    // Major Cities for cartographic orientation
                    let cities = if self.selected_country_code == "AT" {
                        AUSTRIA_CITIES
                    } else {
                        JAPAN_CITIES
                    };
                    for &(name, clat, clon) in cities {
                        let cp = project_coords(clat, clon, bbox, rect, self.map_pan, self.map_zoom);
                        if rect.contains(cp) {
                            painter.rect_filled(
                                egui::Rect::from_center_size(cp, egui::vec2(5.0, 5.0)),
                                1.0,
                                egui::Color32::from_rgb(190, 215, 245),
                            );
                            painter.text(
                                cp + egui::vec2(6.0, -7.0),
                                egui::Align2::LEFT_BOTTOM,
                                name,
                                egui::FontId::proportional(11.0),
                                egui::Color32::from_rgb(160, 190, 220),
                            );
                        }
                    }

                    // 4. Historical Route Trails (Golden glowing path connecting waypoints)
                    let wp_pts: Vec<egui::Pos2> = wps
                        .iter()
                        .map(|w| {
                            project_coords(
                                w.lat,
                                w.lon,
                                bbox,
                                rect,
                                self.map_pan,
                                self.map_zoom,
                            )
                        })
                        .collect();
                    for w in wp_pts.windows(2) {
                        // Ambient glow track
                        painter.line_segment(
                            [w[0], w[1]],
                            egui::Stroke::new(
                                7.0,
                                egui::Color32::from_rgba_unmultiplied(255, 205, 105, 55),
                            ),
                        );
                        // Core golden trail
                        painter.line_segment([w[0], w[1]], egui::Stroke::new(2.5, GOLD));
                    }

                    // 5. Culture & Gastronomy Pins (from Sovereign Knowledge Tree)
                    for item in &tree_items {
                        if let (Some(lat), Some(lon)) = (item.lat, item.lon) {
                            let p = project_coords(
                                lat,
                                lon,
                                bbox,
                                rect,
                                self.map_pan,
                                self.map_zoom,
                            );
                            if rect.contains(p) {
                                let is_sel =
                                    self.selected_info_item_id.as_deref() == Some(&item.id);
                                let r = if is_sel { 8.5 } else { 5.5 };
                                painter.circle_filled(
                                    p,
                                    r + 4.0,
                                    egui::Color32::from_rgba_unmultiplied(130, 245, 210, 60),
                                );
                                painter.circle_filled(
                                    p,
                                    r,
                                    if is_sel { GOLD } else { TEAL },
                                );
                                painter.circle_stroke(
                                    p,
                                    r,
                                    egui::Stroke::new(1.5, egui::Color32::BLACK),
                                );

                                if is_sel || self.map_zoom > 1.8 {
                                    let pin_label = format!("• {}", item.title);
                                    let font = egui::FontId::proportional(11.5);
                                    let galley = painter.layout_no_wrap(
                                        pin_label,
                                        font,
                                        egui::Color32::WHITE,
                                    );
                                    let l_pos = p + egui::vec2(0.0, -18.0);
                                    let l_rect = egui::Rect::from_center_size(
                                        l_pos,
                                        galley.size() + egui::vec2(8.0, 4.0),
                                    );
                                    painter.rect_filled(
                                        l_rect,
                                        3.0,
                                        egui::Color32::from_rgb(12, 22, 28),
                                    );
                                    painter.rect_stroke(
                                        l_rect,
                                        3.0,
                                        egui::Stroke::new(1.0, TEAL),
                                        egui::StrokeKind::Inside,
                                    );
                                    painter.galley(
                                        l_rect.min + egui::vec2(4.0, 2.0),
                                        galley,
                                        egui::Color32::WHITE,
                                    );
                                }
                            }
                        }
                    }

                    // 6. Chrono Waypoint Markers
                    for w in &wps {
                        let p = project_coords(
                            w.lat,
                            w.lon,
                            bbox,
                            rect,
                            self.map_pan,
                            self.map_zoom,
                        );
                        if !rect.contains(p) {
                            continue;
                        }
                        let selected = self.selected_waypoint_id.as_deref() == Some(&w.id);
                        let r = if selected { 13.0 } else { 8.5 };

                        let era_color = epoch_color(w.year_ad);

                        // Outer halo
                        painter.circle_filled(
                            p,
                            r + 7.0,
                            egui::Color32::from_rgba_unmultiplied(255, 205, 105, 75),
                        );
                        // Core circle
                        painter.circle_filled(p, r, if selected { GOLD } else { era_color });
                        painter.circle_stroke(
                            p,
                            r,
                            egui::Stroke::new(2.5, egui::Color32::WHITE),
                        );

                        // Capsule badge: [Year AD] Name
                        let badge_text = format!("[{} AD] {}", w.year_ad, w.name);
                        let font = egui::FontId::proportional(13.0);
                        let galley = painter.layout_no_wrap(
                            badge_text,
                            font,
                            egui::Color32::WHITE,
                        );
                        let label_pos = p + egui::vec2(0.0, 22.0);
                        let label_rect = egui::Rect::from_center_size(
                            label_pos,
                            galley.size() + egui::vec2(10.0, 6.0),
                        );
                        painter.rect_filled(
                            label_rect,
                            4.0,
                            egui::Color32::from_rgb(8, 12, 22),
                        );
                        painter.rect_stroke(
                            label_rect,
                            4.0,
                            egui::Stroke::new(
                                1.5,
                                if selected { GOLD } else { era_color },
                            ),
                            egui::StrokeKind::Inside,
                        );
                        painter.galley(
                            label_rect.min + egui::vec2(5.0, 3.0),
                            galley,
                            egui::Color32::WHITE,
                        );
                    }

                    // 7. Live Cursor Coordinates & Proximity HUD
                    if let Some(pos) = response.hover_pos() {
                        let (clat, clon) =
                            screen_to_lat_lon(pos, bbox, rect, self.map_pan, self.map_zoom);

                        // Find nearest waypoint or intel within hover range
                        let mut proximity_hint: Option<String> = None;
                        for w in &wps {
                            let p = project_coords(
                                w.lat,
                                w.lon,
                                bbox,
                                rect,
                                self.map_pan,
                                self.map_zoom,
                            );
                            if (p - pos).length() < 30.0 {
                                proximity_hint =
                                    Some(format!("📌 {} ({})", w.name, w.region));
                                break;
                            }
                        }
                        if proximity_hint.is_none() {
                            for item in &tree_items {
                                if let (Some(lat), Some(lon)) = (item.lat, item.lon) {
                                    let p = project_coords(
                                        lat,
                                        lon,
                                        bbox,
                                        rect,
                                        self.map_pan,
                                        self.map_zoom,
                                    );
                                    if (p - pos).length() < 24.0 {
                                        proximity_hint =
                                            Some(format!("🍽️ {}", item.title));
                                        break;
                                    }
                                }
                            }
                        }

                        let hud_text = if let Some(hint) = proximity_hint {
                            format!("🌐 Lat: {:.4}° N | Lon: {:.4}° E  |  {}", clat, clon, hint)
                        } else {
                            format!("🌐 Lat: {:.4}° N | Lon: {:.4}° E", clat, clon)
                        };

                        let hud_font = egui::FontId::proportional(13.0);
                        let galley = painter.layout_no_wrap(hud_text, hud_font, GOLD);
                        let hud_rect = egui::Rect::from_min_size(
                            rect.min + egui::vec2(12.0, 12.0),
                            galley.size() + egui::vec2(16.0, 8.0),
                        );
                        painter.rect_filled(
                            hud_rect,
                            5.0,
                            egui::Color32::from_rgba_unmultiplied(6, 12, 24, 230),
                        );
                        painter.rect_stroke(
                            hud_rect,
                            5.0,
                            egui::Stroke::new(1.5, GOLD),
                            egui::StrokeKind::Inside,
                        );
                        painter.galley(
                            hud_rect.min + egui::vec2(8.0, 4.0),
                            galley,
                            GOLD,
                        );
                    }

                    // 8. Dynamic Cartographic Scale Bar (Bottom-Right)
                    let mid_lat: f64 = (bbox.0 + bbox.1) * 0.5;
                    let km_per_deg_lon = 111.32 * mid_lat.to_radians().cos();
                    let total_km = (bbox.3 - bbox.2) * km_per_deg_lon;
                    let map_w = (bbox.3 - bbox.2) * mid_lat.to_radians().cos();
                    let map_h = bbox.1 - bbox.0;
                    let aspect = (map_w / map_h) as f32;
                    let rect_aspect = rect.width() / rect.height();
                    let draw_w = if rect_aspect > aspect {
                        rect.height() * aspect
                    } else {
                        rect.width()
                    };
                    let px_per_km = (draw_w * self.map_zoom) / (total_km as f32);
                    let scale_km = if px_per_km > 3.0 {
                        25.0
                    } else if px_per_km > 1.2 {
                        50.0
                    } else if px_per_km > 0.5 {
                        100.0
                    } else {
                        250.0
                    };
                    let bar_len_px = (scale_km * px_per_km).clamp(35.0, 140.0);
                    let bar_pos_y = rect.max.y - 18.0;
                    let bar_end_x = rect.max.x - 18.0;
                    let bar_start_x = bar_end_x - bar_len_px;
                    let scale_bg = egui::Rect::from_min_max(
                        egui::pos2(bar_start_x - 8.0, bar_pos_y - 16.0),
                        egui::pos2(bar_end_x + 8.0, bar_pos_y + 8.0),
                    );
                    painter.rect_filled(scale_bg, 4.0, egui::Color32::from_rgba_unmultiplied(6, 12, 24, 210));
                    painter.rect_stroke(scale_bg, 4.0, egui::Stroke::new(1.0, LINE_BRIGHT), egui::StrokeKind::Inside);
                    painter.line_segment([egui::pos2(bar_start_x, bar_pos_y), egui::pos2(bar_end_x, bar_pos_y)], egui::Stroke::new(2.0, egui::Color32::WHITE));
                    painter.line_segment([egui::pos2(bar_start_x, bar_pos_y - 4.0), egui::pos2(bar_start_x, bar_pos_y + 4.0)], egui::Stroke::new(2.0, egui::Color32::WHITE));
                    painter.line_segment([egui::pos2(bar_end_x, bar_pos_y - 4.0), egui::pos2(bar_end_x, bar_pos_y + 4.0)], egui::Stroke::new(2.0, egui::Color32::WHITE));
                    painter.text(egui::pos2((bar_start_x + bar_end_x) * 0.5, bar_pos_y - 8.0), egui::Align2::CENTER_CENTER, format!("{:.0} km", scale_km), egui::FontId::proportional(11.0), GOLD);

                    // 9. Projection Legend badge (Top-Right)
                    let legend_text = "WGS84 Mercator Vector Cartography | Sovereign Field Guide Studio";
                    let l_font = egui::FontId::proportional(11.5);
                    let l_galley = painter.layout_no_wrap(
                        legend_text.to_string(),
                        l_font,
                        MIST,
                    );
                    let l_rect = egui::Rect::from_min_size(
                        egui::pos2(
                            rect.max.x - l_galley.size().x - 24.0,
                            rect.min.y + 12.0,
                        ),
                        l_galley.size() + egui::vec2(12.0, 6.0),
                    );
                    painter.rect_filled(
                        l_rect,
                        4.0,
                        egui::Color32::from_rgba_unmultiplied(6, 12, 24, 210),
                    );
                    painter.rect_stroke(
                        l_rect,
                        4.0,
                        egui::Stroke::new(1.0, LINE_BRIGHT),
                        egui::StrokeKind::Inside,
                    );
                    painter.galley(
                        l_rect.min + egui::vec2(6.0, 3.0),
                        l_galley,
                        MIST,
                    );

                    ui.add_space(4.0);
                    body_text(
                        ui,
                        "Cartography Guide: Gold markers = Chrono-Waypoints | Teal pins = Vienna Dining, Cafés & Shrines | Gold trail = Historical Tokaido & Danube corridors.",
                    );
                }

                ActiveViewTab::WaypointDetail => {
                    if let Some(item_id) = self.selected_info_item_id.as_deref() {
                        if let Some(item) = travelcraft_baedeker::BaedekerCatalog::find_tree_item(
                            &self.selected_country_code,
                            item_id,
                        ) {
                            big_heading(ui, "Sovereign Knowledge Intel");
                            egui::ScrollArea::vertical().show(ui, |ui| {
                                ui.group(|ui| {
                                    ui.label(
                                        egui::RichText::new(&item.title)
                                            .size(23.0)
                                            .strong()
                                            .color(GOLD),
                                    );
                                    ui.label(
                                        egui::RichText::new(&item.subtitle)
                                            .size(15.0)
                                            .color(MIST),
                                    );

                                    if !item.tags.is_empty() {
                                        ui.horizontal_wrapped(|ui| {
                                            for tag in &item.tags {
                                                ui.label(
                                                    egui::RichText::new(format!("#{tag}"))
                                                        .size(13.0)
                                                        .color(TEAL),
                                                );
                                            }
                                        });
                                    }

                                    if let (Some(lat), Some(lon)) = (item.lat, item.lon) {
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                egui::RichText::new(format!(
                                                    "📍 GPS: {:.4}° N, {:.4}° E",
                                                    lat, lon
                                                ))
                                                .size(14.0)
                                                .color(ROSE),
                                            );
                                            if ui.button("Show on map").clicked() {
                                                self.open_on_map(lat, lon, &item.title);
                                            }
                                        });
                                    }

                                    ui.separator();
                                    body_text(ui, &item.body);

                                    if !item.practical_tips.is_empty() {
                                        ui.add_space(10.0);
                                        section_heading(ui, "Practical Insider Tips");
                                        for tip in &item.practical_tips {
                                            body_text(ui, &format!("✓ {tip}"));
                                        }
                                    }
                                });
                            });
                        }
                    } else if let Some(wp) = self.current_waypoint() {
                        big_heading(ui, "Historical Dossier");
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            ui.group(|ui| {
                                ui.label(
                                    egui::RichText::new(&wp.name)
                                        .size(23.0)
                                        .strong()
                                        .color(GOLD),
                                );
                                ui.label(
                                    egui::RichText::new(format!(
                                        "{} | {} AD | {:.4}° N, {:.4}° E",
                                        wp.region, wp.year_ad, wp.lat, wp.lon
                                    ))
                                    .size(16.0)
                                    .color(MIST),
                                );
                                ui.horizontal(|ui| {
                                    if ui.button("Show on map").clicked() {
                                        self.focus_selected();
                                    }
                                });
                                ui.separator();
                                body_text(ui, &wp.historic_narrative);
                                ui.add_space(8.0);
                                section_heading(ui, "Visitor Information");
                                body_text(ui, &wp.visitor_info);
                                ui.add_space(8.0);
                                section_heading(ui, "Culinary Heritage");
                                for dish in &wp.culinary_specialty {
                                    body_text(ui, &format!("- {dish}"));
                                }
                            });
                        });
                    }
                }

                ActiveViewTab::SensoryAtmosphere => {
                    big_heading(ui, "Sensory Atmosphere Profile");
                    if let Some(wp) = self.current_waypoint() {
                        let s = &wp.sensory_profile;
                        ui.group(|ui| {
                            for (k, v) in [
                                ("Acoustic", &s.acoustic_profile),
                                ("Architecture", &s.architectural_era),
                                ("Olfactory", &s.olfactory_notes),
                                ("Light", &s.light_condition),
                            ] {
                                ui.label(egui::RichText::new(k).size(15.0).strong().color(TEAL));
                                body_text(ui, v);
                                ui.add_space(6.0);
                            }
                        });
                    }
                }

                ActiveViewTab::RoutePlanner => {
                    big_heading(ui, "Route");
                    body_text(ui, "A shorter order for the stops of the main route, starting at the first one.");
                    ui.add_space(8.0);
                    if let Some(route) = &self.optimized_route {
                        ui.group(|ui| {
                            body_text(ui, &format!("Edition: {}", route.country_code));
                            body_text(ui, &format!("Distance: {:.1} km (guide order: {:.1} km) | about {:.1} h by rail", route.total_distance_km, route.curated_distance_km, route.estimated_hours));
                            body_text(ui, &format!("Chrono-span: {} years | CO2: {:.1} kg", route.chrono_span_years, route.carbon_footprint_kg));
                            ui.label(egui::RichText::new(&route.assumptions).size(15.0).color(TEAL));
                        });
                        for (i, stop) in route.waypoints.iter().enumerate() {
                            body_text(ui, &format!("{}. {}", i + 1, stop.name));
                        }
                    }
                }

                ActiveViewTab::Itineraries => {
                    let current_ed = self.engine.get_country(&self.selected_country_code).ok();
                    if let Some(act) = itinerary_view::ui_itineraries_tab(
                        ui,
                        &self.engine,
                        current_ed.as_ref(),
                        self.itinerary.as_ref(),
                        self.stay_days,
                        &mut self.itinerary_photos,
                    ) {
                        match act {
                            itinerary_view::ItineraryAction::StayDaysChanged(d) => {
                                self.stay_days = d;
                                self.refresh_itinerary();
                            }
                            itinerary_view::ItineraryAction::ReplaceItinerary(itin) => {
                                self.itinerary = Some(*itin);
                            }
                            itinerary_view::ItineraryAction::VisitVirtual { lat, lon, name } => {
                                self.wander.jump_to_coords(&self.engine, lat, lon, &name);
                                self.active_tab = ActiveViewTab::VirtualTravel;
                            }
                            itinerary_view::ItineraryAction::ShowOnMap { lat, lon, name } => {
                                self.open_on_map(lat, lon, &name);
                            }
                        }
                    }
                }

                ActiveViewTab::SightLens => {
                    big_heading(ui, "SightLens - Point, Click, Identify");
                    body_text(ui, "Laptop camera or photo file + GPS -> offline identify -> beautiful dossier. Stephansdom + KHM Caravaggio built in.");
                    ui.group(|ui| {
                        ui.label(egui::RichText::new("1. Photo source").size(15.0).strong().color(GOLD));
                        ui.horizontal(|ui| {
                            ui.label("Photo path / Immich export:");
                            ui.text_edit_singleline(&mut self.sight_photo_uri);
                        });
                        body_text(ui, "Immich: export original (keeps EXIF GPS). Paste file path here; GPS auto-fill is manual in v1.");
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new("2. GPS fix").size(15.0).strong().color(GOLD));
                        ui.horizontal(|ui| {
                            ui.label("Lat:");
                            ui.text_edit_singleline(&mut self.sight_lat);
                            ui.label("Lon:");
                            ui.text_edit_singleline(&mut self.sight_lon);
                        });
                        ui.horizontal(|ui| {
                            for src in ["manual", "windows-geolocation", "iphone-hotspot-manual", "immich-exif"] {
                                if ui.selectable_label(self.sight_gps_source == src, src).clicked() {
                                    self.sight_gps_source = src.to_string();
                                }
                            }
                        });
                        body_text(ui, "Windows GPS: Settings > Privacy > Location ON. iPhone-as-hotspot shares internet only, NOT GPS - enter coords manually or tether via Immich photo EXIF.");
                        ui.add_space(4.0);
                        ui.label(egui::RichText::new("3. Hint (optional artwork / landmark)").size(15.0).strong().color(GOLD));
                        ui.horizontal(|ui| {
                            ui.text_edit_singleline(&mut self.sight_hint);
                            if ui.button("Identify + Log").clicked() {
                                self.run_sightlens();
                            }
                        });
                        ui.horizontal(|ui| {
                            for h in ["stephansdom", "caravaggio", "klimt kiss", "bruegel"] {
                                if ui.small_button(h).clicked() {
                                    self.sight_hint = (*h).to_string();
                                    self.run_sightlens();
                                }
                            }
                        });
                        if !self.sight_error.is_empty() {
                            ui.label(egui::RichText::new(&self.sight_error).size(16.0).color(ROSE));
                        }
                    });
                    ui.add_space(6.0);
                    if let Some(res) = &self.sight_result {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            ui.group(|ui| {
                                ui.label(egui::RichText::new(&res.info_page_title).size(23.0).strong().color(GOLD));
                                ui.label(egui::RichText::new(&res.sight.headline).size(15.0).color(TEAL));
                                ui.label(egui::RichText::new(format!(
                                    "Kind: {:?} | Confidence {:.0}% | GPS {:.5},{:.5} ({}) | Journal {}",
                                    res.sight.kind,
                                    res.sight.confidence * 100.0,
                                    res.sight.lat,
                                    res.sight.lon,
                                    self.sight_gps_source,
                                    res.journal_entry_id
                                )).size(15.0).color(MIST));
                                ui.separator();
                                body_text(ui, &res.sight.body);
                                ui.add_space(6.0);
                                ui.label(egui::RichText::new("Practical").size(15.0).strong().color(TEAL));
                                body_text(ui, &res.sight.practical);
                            });
                        });
                    } else {
                        body_text(ui, "Point at Stephansdom and click Identify, or try hint caravaggio for the KHM room.");
                    }
                }

                ActiveViewTab::SightChat => {
                    big_heading(ui, "Sight Chat - Ask About This Sight (Text + Voice)");
                    // Context pill: what we are grounded in.
                    let ctx_name = self.chat_sight().name;
                    ui.group(|ui| {
                        body_text(ui, &format!("Grounded in: {ctx_name}"));
                        body_text(ui, "Answers come from the notes about this sight, its map position and offline transit notes. With a local Ollama the model words them, otherwise the matching notes are shown as they are.");
                        ui.horizontal(|ui| {
                            ui.label("Model:");
                            ui.text_edit_singleline(&mut self.chat_model);
                            ui.checkbox(&mut self.chat_online, "online LLM");
                            ui.checkbox(&mut self.chat_live_web, "live web (DeepSeek)");
                        });
                        if !self.chat_status.is_empty() {
                            ui.label(egui::RichText::new(&self.chat_status).size(15.0).color(MIST));
                        }
                    });
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .max_height(380.0)
                        .show(ui, |ui| {
                            for (role, text) in &self.chat_log {
                                let (label, color) = if role == "you" {
                                    ("You", GOLD)
                                } else {
                                    ("Guide", TEAL)
                                };
                                ui.group(|ui| {
                                    ui.label(egui::RichText::new(label).size(15.0).strong().color(color));
                                    body_text(ui, text);
                                });
                            }
                        });
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label("Ask:");
                        let resp = ui.text_edit_singleline(&mut self.chat_input);
                        let send = ui.button("Send").clicked()
                            || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
                        if send && !self.chat_input.trim().is_empty() {
                            let q = self.chat_input.trim().to_string();
                            self.chat_input.clear();
                            let sid = self.chat_sight().id;
                            let model = self.chat_model.clone();
                            self.save_setting("chat_model", &model);
                            self.chat_log.push(("you".to_string(), q.clone()));
                            let answer = self.answer_sight_question(&q);
                            self.chat_log.push(("guide".to_string(), answer.clone()));
                            for (role, text) in [("you", q.as_str()), ("guide", answer.as_str())] {
                                if let Err(e) = self.engine.chat_append(&sid, role, text) {
                                    self.chat_status = format!("Chat history not saved: {e}");
                                }
                            }
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Read aloud (DeepSeek)").clicked() {
                            if let Some((_, last)) = self.chat_log.iter().rev().find(|(r, _)| r == "guide") {
                                let spoken: String = last.chars().take(2000).collect();
                                let dest = std::env::temp_dir().join("travelcraft-deepseek.wav");
                                match craft_ai_core::deepseek::speak_to_file(&spoken, &dest) {
                                    Ok(path) => {
                                        let script = format!(
                                            "Start-Process -LiteralPath '{}'",
                                            path.display()
                                        );
                                        let _ = std::process::Command::new("powershell.exe")
                                            .args(["-NoProfile", "-NonInteractive", "-Command", &script])
                                            .status();
                                        self.chat_status = format!("DeepSeek speech saved: {}", path.display());
                                    }
                                    Err(e) => self.chat_status = format!("DeepSeek speech failed: {e}"),
                                }
                            }
                        }
                        if ui.button("Speak last answer").clicked() {
                            if let Some((_, last)) = self.chat_log.iter().rev().find(|(r, _)| r == "guide") {
                                self.chat_status = speak_text_windows(last);
                            }
                        }
                        if let Some(speech) = self.fleet.url("speech") {
                            if ui.button("Save last answer (speech-mcp wav)").clicked() {
                                if let Some((_, last)) = self.chat_log.iter().rev().find(|(r, _)| r == "guide") {
                                    self.chat_status = speech_mcp_tts_save(speech, last);
                                }
                            }
                        }
                        body_text(ui, "Voice in: paste a transcript, or point at a WAV or Ogg Opus file (at most 120 seconds). Voice out: DeepSeek wav, Windows SAPI, or speech-mcp when connected.");
                    });
                    ui.horizontal(|ui| {
                        ui.label("Audio file:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.chat_asr_path)
                                .desired_width(280.0)
                                .hint_text("WAV or Ogg Opus, 120 seconds max"),
                        );
                        if ui.button("Transcribe (DeepSeek)").clicked() {
                            let path = self.chat_asr_path.clone();
                            match craft_ai_core::deepseek::transcribe_file(std::path::Path::new(&path)) {
                                Ok(text) => {
                                    self.chat_input = text;
                                    self.chat_status = "Transcript is in the Ask box. Press Send.".to_string();
                                }
                                Err(e) => self.chat_status = format!("DeepSeek transcription failed: {e}"),
                            }
                        }
                    });
                }

                ActiveViewTab::Journal => {
                    big_heading(ui, "Travel Journal (local SQLite file)");
                    ui.group(|ui| {
                        ui.label(egui::RichText::new("New reflection:").size(15.0).strong().color(GOLD));
                        ui.text_edit_multiline(&mut self.new_reflection);
                        ui.label("Sensory notes:");
                        ui.text_edit_singleline(&mut self.new_sensory_notes);

                        if ui.button("Save Entry").clicked() && !self.new_reflection.is_empty() {
                            let entry = TravelJournalEntry {
                                entry_id: self.engine.new_entry_id("JOURNAL"),
                                waypoint_id: self.selected_waypoint_id.clone().unwrap_or_else(|| "general".to_string()),
                                timestamp_epoch: chrono::Utc::now().timestamp(),
                                user_reflection: self.new_reflection.clone(),
                                sensory_notes: self.new_sensory_notes.clone(),
                                photo_uris: vec![],
                                photo_lat: None,
                                photo_lon: None,
                                photo_gps_source: None,
                            };
                            match self.engine.add_journal_entry(entry) {
                                Ok(()) => {
                                    self.status_msg = if self.engine.is_persistent() {
                                        "Journal entry saved".to_string()
                                    } else {
                                        "Journal entry kept in memory only (no database)".to_string()
                                    };
                                    self.reload_journal();
                                }
                                Err(e) => self.status_msg = format!("Journal save FAILED: {e}"),
                            }
                            self.new_reflection.clear();
                            self.new_sensory_notes.clear();
                        }
                    });

                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("Past Reflections").size(18.0).strong().color(GOLD));
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for j in self.journal_log.iter().rev() {
                            ui.group(|ui| {
                                ui.label(egui::RichText::new(format!("[{}] {}", j.entry_id, j.waypoint_id)).monospace().color(MIST));
                                body_text(ui, &j.user_reflection);
                                if !j.sensory_notes.is_empty() {
                                    ui.label(egui::RichText::new(format!("Sensory: {}", j.sensory_notes)).size(16.0).color(TEAL));
                                }
                                if !j.photo_uris.is_empty() {
                                    ui.label(egui::RichText::new(format!("Photos: {}", j.photo_uris.join(", "))).size(15.0).color(MIST));
                                }
                            });
                            ui.add_space(4.0);
                        }
                    });
                }

                ActiveViewTab::Transit => {
                    big_heading(ui, "Transit");
                    let gtfs = self.fleet.url("gtfs").is_some();
                    let live = self.fleet.url("publictransport").is_some();
                    if !gtfs && !live {
                        body_text(ui, "Offline notes only. Timetables and live Vienna departures need a transit server, which you can connect in the settings.");
                        if ui.button("Open connections").clicked() {
                            self.active_tab = ActiveViewTab::LlmSettings;
                        }
                    }
                    if gtfs || live {
                        ui.horizontal(|ui| {
                            ui.label("Stop or place:");
                            ui.text_edit_singleline(&mut self.transit_query);
                            if gtfs {
                                ui.label("GTFS stop id:");
                                ui.text_edit_singleline(&mut self.transit_stop_id);
                            }
                        });
                    }
                    let mut wanted = None;
                    ui.horizontal(|ui| {
                        for (shown, label, operation) in [
                            (gtfs, "Search stops", "stops"),
                            (gtfs, "Timetable", "departures"),
                            (live, "Live departures (Vienna)", "live"),
                            (live, "Disruptions (Vienna)", "disruptions"),
                            (!self.fleet.is_empty(), "Check connected servers", "status"),
                        ] {
                            if shown && ui.add_enabled(!self.transit_job.busy(), egui::Button::new(label)).clicked() {
                                wanted = Some(operation);
                            }
                        }
                    });
                    if let Some(operation) = wanted {
                        self.run_transit(operation);
                    }
                    if let Some(id) = &self.selected_waypoint_id {
                        ui.add_space(8.0);
                        section_heading(ui, "Offline notes for the selected place");
                        body_text(ui, &travelcraft_baedeker::transit_blob_for_sight(id));
                    }                    ui.add_space(8.0);
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.label(
                            egui::RichText::new(&self.transit_report)
                                .monospace(),
                        );
                    });
                }
                ActiveViewTab::Nearby => {
                    big_heading(ui, "Nearby");
                    let center = self.current_waypoint().map(|w| nearby_view::NearbyCenter {
                        name: w.name,
                        lat: w.lat,
                        lon: w.lon,
                    });
                    let db = self.engine.db_path().map(std::path::Path::to_path_buf);
                    if let Some(pick) = nearby_view::ui_nearby(ui, &mut self.nearby, center.as_ref(), db) {
                        self.open_on_map(pick.lat, pick.lon, &pick.name);
                    }
                }
                ActiveViewTab::VirtualTravel => {
                    if let Some((lat, lon, name)) =
                        wander_view::ui_wander_tab(ui, &self.engine, &mut self.wander)
                    {
                        self.open_on_map(lat, lon, &name);
                    }
                }
                ActiveViewTab::Transmigrate500 => {
                    if let Some(act) = transmigrate_view::ui_transmigrate_tab(
                        ui,
                        &self.engine,
                        &mut self.transmigrate,
                    ) {
                        match act {
                            transmigrate_view::TransmigrateAction::Teleport(place) => {
                                self.wander.refresh_list(&self.engine);
                                self.wander.select_place(&self.engine, &place);
                                self.active_tab = ActiveViewTab::VirtualTravel;
                            }
                            transmigrate_view::TransmigrateAction::ShowOnMap { lat, lon, name } => {
                                self.open_on_map(lat, lon, &name);
                            }
                        }
                    }
                }
                ActiveViewTab::LlmSettings => {
                    if connections_view::ui_connections(ui, &self.engine, &mut self.connections) {
                        self.fleet = FleetBases::load(&self.engine);
                    }
                    settings_view::ui_llm_settings(ui, &mut self.settings, &mut self.chat_dock);
                }
                ActiveViewTab::Cartridges => {
                    cartridge_view::ui_cartridges_tab(ui, &self.engine, &mut self.cartridge_studio);
                }
                ActiveViewTab::Notebook => {
                    cartridge_view::ui_notebook_tab(ui, &self.engine, &mut self.cartridge_studio);
                }
            }
        });

        let readiness = welcome::WelcomeReadiness::from_engine(&self.engine);
        if let Some(act) = welcome::draw(&ctx, &mut self.welcome, &readiness) {
            match act {
                welcome::WelcomeAction::OpenTransmigrate500 => {
                    self.active_tab = ActiveViewTab::Transmigrate500;
                }
                welcome::WelcomeAction::OpenVirtualTravel => {
                    self.active_tab = ActiveViewTab::VirtualTravel;
                }
                welcome::WelcomeAction::OpenItineraries => {
                    self.active_tab = ActiveViewTab::Itineraries;
                }
                welcome::WelcomeAction::OpenApiKeySetup => {
                    self.active_tab = ActiveViewTab::LlmSettings;
                }
                welcome::WelcomeAction::OpenHelp => {
                    self.active_dialog = Some(ActiveDialog::HelpCenter(HelpCenterTab::ProjectDocs));
                }
                welcome::WelcomeAction::EnterApp => {}
            }
        }
    }
}

// --- Chrono-Cartographic Vector Geometries (WGS84) -----------------------

/// Coastline polyline for Honshu (Japan).
const JAPAN_HONSHU: &[(f64, f64)] = &[
    (35.0, 139.8), // Boso Peninsula South
    (35.7, 140.8), // Choshi / Inubosaki
    (36.4, 140.6), // Ibaraki Coast
    (37.0, 141.0), // Fukushima Coast
    (38.3, 141.0), // Sendai Bay
    (40.5, 141.5), // Hachinohe
    (41.5, 140.9), // Shimokita Peninsula
    (41.2, 140.3), // Tsugaru Peninsula
    (40.0, 139.9), // Oga Peninsula / Akita
    (38.9, 139.8), // Sakata
    (37.9, 139.0), // Niigata
    (37.0, 138.2), // Joetsu
    (36.8, 137.1), // Toyama Bay
    (37.5, 137.3), // Noto Peninsula Tip (Suzu)
    (37.4, 136.9), // Wajima
    (36.6, 136.6), // Kanazawa
    (36.0, 136.0), // Fukui / Echizen
    (35.5, 135.5), // Wakasa Bay / Maizuru
    (35.5, 134.2), // Tottori Coast
    (35.5, 133.0), // Matsue / Shimane
    (34.7, 131.2), // Hagi
    (34.0, 130.9), // Shimonoseki / Kanmon Strait
    (34.0, 131.8), // Yamaguchi Sanyo Coast
    (34.3, 132.4), // Hiroshima Bay
    (34.4, 133.4), // Fukuyama
    (34.6, 133.9), // Okayama / Seto Inland Sea
    (34.7, 134.7), // Himeji Coast
    (34.7, 135.2), // Kobe Port
    (34.6, 135.4), // Osaka Bay
    (34.3, 135.1), // Wakayama
    (33.7, 135.3), // Shirahama
    (33.4, 135.8), // Kushimoto / Shionomisaki (Southernmost Honshu)
    (33.8, 136.1), // Kumano
    (34.5, 136.8), // Ise / Shima Peninsula
    (35.0, 136.9), // Nagoya / Ise Bay
    (34.7, 137.4), // Toyohashi / Atsumi Peninsula
    (34.6, 138.2), // Omaezaki
    (35.0, 138.5), // Shizuoka / Suruga Bay
    (34.6, 138.9), // Izu Peninsula (Shimoda)
    (35.1, 139.1), // Sagami Bay / Odawara
    (35.3, 139.5), // Kamakura / Enoshima
    (35.4, 139.6), // Yokohama
    (35.6, 139.8), // Tokyo Port / Nihonbashi
    (35.3, 139.9), // Kisarazu
    (35.0, 139.8), // Close loop to Boso
];

/// Outline of Lake Biwa (Kyoto/Shiga, Japan).
const JAPAN_LAKE_BIWA: &[(f64, f64)] = &[
    (35.1, 135.9),
    (35.3, 136.1),
    (35.5, 136.2),
    (35.4, 136.1),
    (35.2, 136.0),
    (35.0, 135.9),
    (35.1, 135.9),
];

/// National border polygon of Austria.
const AUSTRIA_BORDER: &[(f64, f64)] = &[
    (47.5, 9.7),  // Bregenz / Lake Constance
    (47.1, 10.2), // Arlberg
    (46.9, 10.5), // Nauders (Three borders CH/IT/AT)
    (46.8, 11.0), // Oetztal Alps
    (47.0, 11.5), // Brenner Pass
    (47.0, 12.1), // Zillertal Alps
    (47.1, 12.8), // Grossglockner / Hohe Tauern
    (46.6, 12.9), // Carnic Alps
    (46.5, 13.7), // Karawanks / Arnoldstein
    (46.5, 14.5), // Loibl Pass
    (46.7, 15.3), // South Styria wine hills
    (46.8, 16.0), // Bad Radkersburg
    (47.2, 16.5), // South Burgenland
    (47.7, 16.8), // Neusiedler See / Eisenstadt
    (48.0, 17.1), // Kittsee / Bratislava border
    (48.2, 17.0), // March river confluence / Hainburg
    (48.6, 16.9), // Hohenau / March-Thaya
    (48.8, 16.4), // Laa an der Thaya
    (48.9, 15.3), // Waldviertel (Gmuend)
    (48.6, 14.9), // Freistadt
    (48.7, 13.8), // Dreilaendereck AT/CZ/DE (Bohmerwald)
    (48.5, 13.5), // Passau (Inn / Danube)
    (48.2, 13.0), // Braunau am Inn
    (47.8, 13.0), // Salzburg basin
    (47.6, 12.9), // Berchtesgaden notch
    (47.6, 12.4), // Lofer / Steinberge
    (47.6, 12.2), // Kufstein
    (47.5, 11.3), // Karwendel
    (47.4, 10.7), // Reutte / Fernpass
    (47.5, 9.7),  // Back to Bregenz
];

/// Danube River (Donau) vector polyline through Austria.
const AUSTRIA_DANUBE: &[(f64, f64)] = &[
    (48.56, 13.43),     // Passau
    (48.45, 13.85),     // Schlogener Schlinge
    (48.30, 14.28),     // Linz
    (48.22, 14.52),     // Enns
    (48.19, 14.90),     // Ybbs an der Donau
    (48.2297, 15.3319), // Melk Abbey
    (48.36, 15.42),     // Spitz an der Donau
    (48.39, 15.52),     // Duernstein Ruin
    (48.41, 15.61),     // Krems an der Donau
    (48.33, 16.05),     // Tulln
    (48.30, 16.31),     // Klosterneuburg
    (48.21, 16.39),     // Vienna (Donaukanal / Stephansdom)
    (48.14, 16.94),     // Hainburg an der Donau
];

/// High Alpine Spine across Austria.
const AUSTRIA_ALPINE_SPINE: &[(f64, f64)] = &[
    (47.1, 10.3),   // Arlberg
    (47.0, 11.5),   // Brenner
    (47.07, 12.69), // Grossglockner (3,798m)
    (47.48, 13.61), // Dachstein Massif (2,995m)
    (47.60, 14.45), // Gesaeuse
    (47.70, 15.30), // Hochschwab
    (47.76, 15.80), // Rax / Schneeberg
];

/// Major Austrian cities for cartographic orientation.
const AUSTRIA_CITIES: &[(&str, f64, f64)] = &[
    ("Wien", 48.2085, 16.3738),
    ("Salzburg", 47.8095, 13.0550),
    ("Linz", 48.3069, 14.2858),
    ("Graz", 47.0707, 15.4395),
    ("Innsbruck", 47.2692, 11.4041),
    ("Bregenz", 47.5031, 9.7471),
    ("Klagenfurt", 46.6247, 14.3053),
];

/// Major Japanese cities for cartographic orientation.
const JAPAN_CITIES: &[(&str, f64, f64)] = &[
    ("Tokyo", 35.6840, 139.7745),
    ("Kyoto", 35.0116, 135.7681),
    ("Osaka", 34.6937, 135.5023),
    ("Nagoya", 35.1815, 136.9066),
    ("Hiroshima", 34.3853, 132.4553),
    ("Kanazawa", 36.5613, 136.6562),
    ("Sendai", 38.2682, 140.8694),
];

/// Convex sub-polygons for Austrian landmass background fill.
const AUSTRIA_LAND_HULLS: &[&[(f64, f64)]] = &[
    // West (Vorarlberg & Tyrol)
    &[
        (47.5, 9.7),
        (47.1, 10.2),
        (47.0, 11.5),
        (47.6, 12.2),
        (47.5, 11.3),
        (47.4, 10.7),
    ],
    // Central (Salzburg & Upper Austria)
    &[
        (47.6, 12.2),
        (47.0, 12.1),
        (47.1, 12.8),
        (47.48, 13.61),
        (47.8, 13.0),
        (48.3, 14.28),
        (48.5, 13.5),
    ],
    // East (Lower Austria & Vienna Basin)
    &[
        (48.5, 13.5),
        (48.3, 14.28),
        (48.8, 15.3),
        (48.8, 16.4),
        (48.2, 17.0),
        (47.7, 16.8),
        (47.76, 15.80),
    ],
    // South (Carinthia & Styria)
    &[
        (47.1, 12.8),
        (46.6, 12.9),
        (46.5, 14.5),
        (46.8, 16.0),
        (47.2, 16.5),
        (47.07, 15.44),
        (47.48, 13.61),
    ],
];

/// Convex sub-polygons for Honshu landmass background fill.
const JAPAN_LAND_HULLS: &[&[(f64, f64)]] = &[
    // Kanto & Chubu
    &[
        (35.0, 139.8),
        (35.7, 140.8),
        (36.8, 139.6),
        (36.8, 137.1),
        (35.0, 136.9),
        (34.6, 138.2),
        (35.0, 138.5),
    ],
    // Kansai Basin
    &[
        (35.0, 136.9),
        (35.5, 135.5),
        (34.7, 135.2),
        (34.6, 135.4),
        (33.4, 135.8),
        (34.5, 136.8),
    ],
    // Chugoku & Sanyo
    &[
        (35.5, 135.5),
        (35.5, 133.0),
        (34.0, 130.9),
        (34.3, 132.4),
        (34.6, 133.9),
        (34.7, 135.2),
    ],
    // Tohoku
    &[
        (36.8, 139.6),
        (37.0, 141.0),
        (40.0, 140.0),
        (37.9, 139.0),
        (36.8, 137.1),
    ],
];

/// Exact WGS84 Mercator projection from (lat, lon) to screen pos2.
fn project_coords(
    lat: f64,
    lon: f64,
    bbox: (f64, f64, f64, f64),
    rect: egui::Rect,
    pan: egui::Vec2,
    zoom: f32,
) -> egui::Pos2 {
    let (min_lat, max_lat, min_lon, max_lon) = bbox;
    let u = ((lon - min_lon) / (max_lon - min_lon)).clamp(-0.5, 1.5);

    let lat_rad = lat.to_radians();
    let min_lat_rad = min_lat.to_radians();
    let max_lat_rad = max_lat.to_radians();
    let merc = (lat_rad * 0.5 + std::f64::consts::FRAC_PI_4).tan().ln();
    let merc_min = (min_lat_rad * 0.5 + std::f64::consts::FRAC_PI_4).tan().ln();
    let merc_max = (max_lat_rad * 0.5 + std::f64::consts::FRAC_PI_4).tan().ln();
    let v = 1.0 - ((merc - merc_min) / (merc_max - merc_min)).clamp(-0.5, 1.5);

    let mid_lat_rad = ((min_lat + max_lat) * 0.5).to_radians();
    let map_w = (max_lon - min_lon) * mid_lat_rad.cos();
    let map_h = max_lat - min_lat;
    let aspect = (map_w / map_h) as f32;

    let rect_aspect = rect.width() / rect.height();
    let (draw_w, draw_h) = if rect_aspect > aspect {
        (rect.height() * aspect, rect.height())
    } else {
        (rect.width(), rect.width() / aspect)
    };

    let offset_x = rect.min.x + (rect.width() - draw_w) * 0.5;
    let offset_y = rect.min.y + (rect.height() - draw_h) * 0.5;

    let base_x = offset_x + (u as f32) * draw_w;
    let base_y = offset_y + (v as f32) * draw_h;

    let center = rect.center();
    egui::pos2(
        center.x + (base_x - center.x) * zoom + pan.x,
        center.y + (base_y - center.y) * zoom + pan.y,
    )
}

/// Inverse Mercator projection from screen pos2 to (lat, lon).
fn screen_to_lat_lon(
    pos: egui::Pos2,
    bbox: (f64, f64, f64, f64),
    rect: egui::Rect,
    pan: egui::Vec2,
    zoom: f32,
) -> (f64, f64) {
    let (min_lat, max_lat, min_lon, max_lon) = bbox;
    let center = rect.center();
    let unscaled_x = (pos.x - center.x - pan.x) / zoom + center.x;
    let unscaled_y = (pos.y - center.y - pan.y) / zoom + center.y;

    let mid_lat_rad = ((min_lat + max_lat) * 0.5).to_radians();
    let map_w = (max_lon - min_lon) * mid_lat_rad.cos();
    let map_h = max_lat - min_lat;
    let aspect = (map_w / map_h) as f32;

    let rect_aspect = rect.width() / rect.height();
    let (draw_w, draw_h) = if rect_aspect > aspect {
        (rect.height() * aspect, rect.height())
    } else {
        (rect.width(), rect.width() / aspect)
    };

    let offset_x = rect.min.x + (rect.width() - draw_w) * 0.5;
    let offset_y = rect.min.y + (rect.height() - draw_h) * 0.5;

    let u = ((unscaled_x - offset_x) / draw_w) as f64;
    let v = ((unscaled_y - offset_y) / draw_h) as f64;

    let lon = min_lon + u * (max_lon - min_lon);

    let min_lat_rad = min_lat.to_radians();
    let max_lat_rad = max_lat.to_radians();
    let merc_min = (min_lat_rad * 0.5 + std::f64::consts::FRAC_PI_4).tan().ln();
    let merc_max = (max_lat_rad * 0.5 + std::f64::consts::FRAC_PI_4).tan().ln();
    let merc = merc_min + (1.0 - v) * (merc_max - merc_min);
    let lat_rad = 2.0 * (merc.exp().atan() - std::f64::consts::FRAC_PI_4);
    let lat = lat_rad.to_degrees();

    (lat, lon)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    if args.smoke {
        println!("[travelcraft] Running headless smoke verification...");
        let engine = TravelCraftEngine::new_in_memory()?;
        let plan = engine.plan_optimized_route("JP")?;
        let itin = engine.plan_itinerary("AT", 3)?;
        let sight = engine.identify_sight(48.2085, 16.3738, "stephansdom")?;
        let art = engine.identify_sight(48.2039, 16.3619, "caravaggio")?;
        let hokusai_art = engine.identify_sight(35.7188, 139.7765, "hokusai")?;
        let chat_ctx = engine.sight_chat_context(&art);
        let chat_answer =
            engine.sight_chat_offline(&art, "Who painted the Rosenkranzmadonna and where is it?");

        // Smoke verification of Region Pack engine support
        let sample_pack = RegionPack {
            pack_id: "smoke_test_pack".into(),
            title: "Smoke Test Region Pack".into(),
            country_code: "JP".into(),
            description: "Automated smoke validation pack".into(),
            version: "1.0.0".into(),
            waypoints: vec![],
            sights: vec![],
            artworks: vec![],
            routes: vec![],
        };
        engine.import_region_pack(&sample_pack)?;
        let loaded_packs = engine.list_region_packs()?;
        let kanban_seeded = engine.kanban_seed_cities()?;
        let kanban_cards = engine.kanban_list()?.len();
        let vienna_places =
            travelcraft_core::cities::places_in_city(travelcraft_core::cities::TravelCity::Vienna)
                .len();
        let tokyo_places =
            travelcraft_core::cities::places_in_city(travelcraft_core::cities::TravelCity::Tokyo)
                .len();

        // Only values this run worked out. A feature flag written as `true` proves nothing.
        let smoke_payload = json!({
            "app": "travelcraft",
            "version": env!("CARGO_PKG_VERSION"),
            "status": "ready",
            "success": true,
            "jp_route_distance_km": plan.total_distance_km,
            "jp_curated_distance_km": plan.curated_distance_km,
            "jp_waypoints_count": plan.waypoints.len(),
            "at_itinerary_days": itin.days.len(),
            "sight_name": sight.name,
            "artwork_name": art.name,
            "hokusai_artwork_name": hokusai_art.name,
            "loaded_region_packs_count": loaded_packs.len(),
            "chat_context_chars": chat_ctx.system_prompt().len(),
            "chat_offline_chars": chat_answer.len(),
            "map_blob": chat_ctx.map_blob,
            "transit_blob": chat_ctx.transit_blob,
            "kanban_seeded": kanban_seeded,
            "kanban_cards": kanban_cards,
            "vienna_places": vienna_places,
            "tokyo_places": tokyo_places,
        });
        println!("[travelcraft] Smoke OK: {}", smoke_payload);
        return Ok(());
    }

    let app = TravelCraftApp::new()?;
    let native_options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1360.0, 840.0])
            .with_title("TravelCraft - Chrono-Cartography Studio"),
        ..Default::default()
    };

    eframe::run_native(
        "TravelCraft",
        native_options,
        Box::new(|_cc| Ok(Box::new(app))),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> Result<TravelCraftApp, Box<dyn std::error::Error>> {
        let mut app = TravelCraftApp::with_engine(TravelCraftEngine::new_in_memory()?, None);
        // No model scan: tests stay off the network.
        app.settings.auto_scanned = true;
        Ok(app)
    }

    /// Draws two frames without a window and returns every text on screen.
    fn draw(app: &mut TravelCraftApp) -> String {
        fn collect(shape: &egui::Shape, out: &mut String) {
            match shape {
                egui::Shape::Text(text) => {
                    out.push_str(text.galley.text());
                    out.push('\n');
                }
                egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, out)),
                _ => {}
            }
        }
        let ctx = egui::Context::default();
        let mut frame = eframe::Frame::_new_kittest();
        let mut shown = String::new();
        for _ in 0..2 {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1360.0, 840.0),
                )),
                ..Default::default()
            };
            let mut output = ctx.run_ui(input, |ui| eframe::App::ui(app, ui, &mut frame));
            // Nothing paints here, so the font textures are not needed.
            output.textures_delta.clear();
            shown.clear();
            for clipped in &output.shapes {
                collect(&clipped.shape, &mut shown);
            }
        }
        shown
    }

    /// Every tab except the street map, which loads tiles from the internet.
    #[test]
    fn every_tab_draws_in_both_themes() -> Result<(), Box<dyn std::error::Error>> {
        let mut app = app()?;
        for (tab, expected) in [
            (ActiveViewTab::Kanban, "Done  (0)"),
            (ActiveViewTab::Cartridges, "Cartridge"),
            (ActiveViewTab::Notebook, "Notebook"),
            (ActiveViewTab::ChronoMap, "Zoom"),
            (ActiveViewTab::WaypointDetail, "Nihonbashi"),
            (ActiveViewTab::SensoryAtmosphere, "Nihonbashi"),
            (ActiveViewTab::RoutePlanner, "guide order"),
            (ActiveViewTab::Itineraries, "Day 1"),
            (ActiveViewTab::SightLens, "Identify"),
            (ActiveViewTab::SightChat, "Grounded in: "),
            (ActiveViewTab::Journal, "New reflection"),
            (ActiveViewTab::Transit, "Offline notes only"),
            (ActiveViewTab::Nearby, "Around "),
            (ActiveViewTab::VirtualTravel, "Virtual Travel (Wander)"),
            (
                ActiveViewTab::Transmigrate500,
                "500 Places You Must See Before You Transmigrate",
            ),
            (ActiveViewTab::LlmSettings, "Connections (optional)"),
        ] {
            let name = format!("{tab:?}");
            app.active_tab = tab;
            for _ in 0..2 {
                app.toggle_theme();
                let shown = draw(&mut app);
                assert!(
                    shown.contains(expected),
                    "{name}: no '{expected}' in\n{shown}"
                );
                for gone in ["14129", "10913", "Guest"] {
                    assert!(!shown.contains(gone), "{name} shows '{gone}'");
                }
            }
        }
        Ok(())
    }

    #[test]
    fn every_dialog_draws() -> Result<(), Box<dyn std::error::Error>> {
        let mut app = app()?;
        app.active_tab = ActiveViewTab::Journal;
        let plain = draw(&mut app).len();
        let mut dialogs = vec![
            ActiveDialog::CommandPalette,
            ActiveDialog::KeyboardShortcuts,
            ActiveDialog::LicensesNotices,
            ActiveDialog::About,
            ActiveDialog::Preferences,
            ActiveDialog::ImportRegionPack,
        ];
        dialogs.extend(HelpCenterTab::ALL.map(ActiveDialog::HelpCenter));
        for dialog in dialogs {
            app.active_dialog = Some(dialog);
            assert!(draw(&mut app).len() > plain + 40);
        }
        Ok(())
    }

    #[test]
    fn publishing_is_offered_only_with_a_hub() -> Result<(), Box<dyn std::error::Error>> {
        let app = app()?;
        let url = |a: &TravelCraftApp| {
            connections_view::ConnectionsState::url(&a.engine, INTEL_HUB_SETTING)
        };
        assert_eq!(url(&app), None);
        app.engine
            .setting_set(INTEL_HUB_SETTING, "http://hub.test")?;
        assert_eq!(url(&app).as_deref(), Some("http://hub.test"));
        Ok(())
    }
}
