//! Places near a point, from OpenStreetMap. Online and only when asked.

use crate::jobs::{Job, Polled};
use eframe::egui;
use std::path::PathBuf;
use travelcraft_core::nearby::{NearbyRequest, NearbyResult, PRESETS};
use travelcraft_core::TravelCraftEngine;

pub struct NearbyPanel {
    job: Job<Result<NearbyResult, String>>,
    category: usize,
    radius_m: u32,
    result: Option<NearbyResult>,
    error: String,
}

impl Default for NearbyPanel {
    fn default() -> Self {
        Self {
            job: Job::default(),
            category: PRESETS
                .iter()
                .position(|p| p.name == "cafe")
                .unwrap_or_default(),
            radius_m: 800,
            result: None,
            error: String::new(),
        }
    }
}

impl NearbyPanel {
    pub fn busy(&self) -> bool {
        self.job.busy()
    }

    /// Asks Overpass on a worker thread with its own engine, so the window never waits for the
    /// network or the database. Returns false when a search is already running.
    pub fn start(&mut self, req: NearbyRequest, db: Option<PathBuf>) -> bool {
        self.start_with(move || {
            let engine = match db {
                Some(path) => TravelCraftEngine::open(path),
                None => TravelCraftEngine::new_in_memory(),
            }
            .map_err(|e| e.to_string())?;
            engine.nearby(&req).map_err(|e| e.to_string())
        })
    }

    fn start_with(
        &mut self,
        work: impl FnOnce() -> Result<NearbyResult, String> + Send + 'static,
    ) -> bool {
        let started = self.job.start(work);
        if started {
            self.error.clear();
        }
        started
    }

    pub fn poll(&mut self) {
        match self.job.poll() {
            Polled::Nothing => {}
            Polled::Done(Ok(result)) => self.result = Some(result),
            Polled::Done(Err(e)) => {
                self.error = e;
                self.result = None;
            }
            Polled::Lost => {
                self.error = "The search stopped without an answer.".to_string();
                self.result = None;
            }
        }
    }
}

/// Where the search is centred.
pub struct NearbyCenter {
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

/// Draws the tab. Returns a place when the person wants to see it on the map.
pub fn ui_nearby(
    ui: &mut egui::Ui,
    panel: &mut NearbyPanel,
    center: Option<&NearbyCenter>,
    db: Option<PathBuf>,
) -> Option<NearbyCenter> {
    let Some(center) = center else {
        ui.label("Select a place in the sidebar first. The search runs around it.");
        return None;
    };
    ui.label(format!(
        "Around {} ({:.4}, {:.4}). Needs the internet. Answers are kept for 24 hours.",
        center.name, center.lat, center.lon
    ));
    ui.horizontal_wrapped(|ui| {
        let selected = PRESETS.get(panel.category).map_or("", |p| p.about);
        egui::ComboBox::from_id_salt("nearby_category")
            .selected_text(selected)
            .show_ui(ui, |ui| {
                for (i, preset) in PRESETS.iter().enumerate() {
                    ui.selectable_value(&mut panel.category, i, preset.about);
                }
            });
        ui.add(egui::Slider::new(&mut panel.radius_m, 100..=5000).text("metres"));
        let clicked = ui
            .add_enabled(!panel.busy(), egui::Button::new("Search"))
            .clicked();
        if clicked {
            let req = NearbyRequest {
                category: PRESETS.get(panel.category).map(|p| p.name.to_string()),
                lat: Some(center.lat),
                lon: Some(center.lon),
                radius_m: Some(panel.radius_m),
                limit: Some(30),
                ..NearbyRequest::default()
            };
            panel.start(req, db);
        }
        if panel.busy() {
            ui.spinner();
            ui.label("Asking OpenStreetMap. A slow mirror can take a minute.");
        }
    });
    if !panel.error.is_empty() {
        ui.strong(format!("Search failed: {}", panel.error));
    }
    let result = panel.result.as_ref()?;
    if let Some(warning) = &result.warning {
        ui.strong(warning);
    }
    if result.truncated {
        ui.strong(
            "Too many places in this radius, so nearer ones may be missing. Use a smaller radius.",
        );
    }
    ui.label(format!(
        "{} of {} places for {} within {} m ({}). {}",
        result.count,
        result.total_found,
        result.query,
        result.radius_m,
        result.source,
        result.attribution
    ));
    let mut show = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        for hit in &result.hits {
            ui.group(|ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(&hit.name);
                    ui.label(format!("{} m", hit.distance_m));
                    if ui.button("Show on map").clicked() {
                        show = Some(NearbyCenter {
                            name: hit.name.clone(),
                            lat: hit.lat,
                            lon: hit.lon,
                        });
                    }
                    ui.hyperlink_to("OpenStreetMap", &hit.osm_url);
                });
                for (label, value) in [
                    ("Address", &hit.address),
                    ("Opening hours (as tagged)", &hit.opening_hours),
                    ("Phone", &hit.phone),
                    ("Website", &hit.website),
                ] {
                    if let Some(value) = value {
                        ui.label(format!("{label}: {value}"));
                    }
                }
            });
        }
    });
    show
}

#[cfg(test)]
mod tests {
    use super::NearbyPanel;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn failed_search_shows_its_error_and_allows_a_new_one() {
        let (release, gate) = mpsc::channel::<()>();
        let mut panel = NearbyPanel::default();
        assert!(panel.start_with(move || {
            let _ = gate.recv();
            Err("all mirrors timed out".to_string())
        }));
        assert!(!panel.start_with(|| Err("must not run".to_string())));
        assert!(release.send(()).is_ok());
        for _ in 0..500 {
            panel.poll();
            if !panel.busy() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!panel.busy());
        assert_eq!(panel.error, "all mirrors timed out");
        assert!(panel.start_with(|| Err("again".to_string())));
    }
}
