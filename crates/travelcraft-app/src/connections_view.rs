//! Optional servers the person has connected. Empty means off: nothing is contacted.

use eframe::egui;
use travelcraft_core::fleet::{setting_key, COMPANIONS};
use travelcraft_core::publish::INTEL_HUB_SETTING;
use travelcraft_core::TravelCraftEngine;

struct Row {
    key: String,
    label: String,
    local_default: &'static str,
    value: String,
}

pub struct ConnectionsState {
    rows: Vec<Row>,
    google_maps_key: String,
    google_key_note: String,
    note: String,
}

impl ConnectionsState {
    pub fn load(engine: &TravelCraftEngine) -> Self {
        let mut rows = vec![Row {
            key: INTEL_HUB_SETTING.to_string(),
            label: "Intel Hub (publish sight pages)".to_string(),
            local_default: "http://127.0.0.1:11027",
            value: String::new(),
        }];
        rows.extend(COMPANIONS.iter().map(|c| Row {
            key: setting_key(c.id),
            label: format!("{} ({})", c.repo, c.role),
            local_default: c.default_base,
            value: String::new(),
        }));
        for row in &mut rows {
            row.value = engine
                .setting_get(&row.key)
                .ok()
                .flatten()
                .unwrap_or_default();
        }
        Self {
            rows,
            google_maps_key: engine
                .setting_get("google_maps_api_key")
                .ok()
                .flatten()
                .unwrap_or_default(),
            google_key_note: String::new(),
            note: String::new(),
        }
    }

    /// The saved address, or `None` when the connection is off.
    pub fn url(engine: &TravelCraftEngine, key: &str) -> Option<String> {
        engine
            .setting_get(key)
            .ok()
            .flatten()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    }

    /// Saves every row, or none when one of them is not an address. True when saved.
    fn save(&mut self, engine: &TravelCraftEngine) -> bool {
        for row in &self.rows {
            let value = row.value.trim();
            if !value.is_empty() && !value.starts_with("http://") && !value.starts_with("https://")
            {
                self.note = format!(
                    "Not saved: {} must start with http:// or https://",
                    row.label
                );
                return false;
            }
        }
        for row in &self.rows {
            if let Err(e) = engine.setting_set(&row.key, row.value.trim()) {
                self.note = format!("Not saved: {e}");
                return false;
            }
        }
        self.note = "Saved.".to_string();
        true
    }
}

/// Draws the section. Returns true when addresses were saved.
pub fn ui_connections(
    ui: &mut egui::Ui,
    engine: &TravelCraftEngine,
    state: &mut ConnectionsState,
) -> bool {
    let mut saved = false;
    egui::CollapsingHeader::new("Connections (optional)").show(ui, |ui| {
        ui.label("TravelCraft works without any of these. An empty field means off.");
        egui::Grid::new("travel_connections_grid")
            .num_columns(2)
            .show(ui, |ui| {
                for row in &mut state.rows {
                    ui.label(&row.label);
                    ui.add(
                        egui::TextEdit::singleline(&mut row.value)
                            .hint_text("off")
                            .desired_width(320.0),
                    );
                    ui.end_row();
                }
            });
        ui.horizontal(|ui| {
            if ui.button("Save connections").clicked() {
                saved = state.save(engine);
            }
            if ui.button("Fill in local defaults").clicked() {
                for row in &mut state.rows {
                    row.value = row.local_default.to_string();
                }
                state.note = "Filled in. Press Save connections to use them.".to_string();
            }
            ui.label(&state.note);
        });
        ui.separator();
        ui.label("Virtual Travel Street View (optional Google Maps API key):");
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.google_maps_key)
                    .password(true)
                    .hint_text("Optional (or set TRAVELCRAFT_GOOGLE_MAPS_KEY)")
                    .desired_width(320.0),
            );
            if ui.button("Save key").clicked() {
                match engine.set_google_maps_api_key(&state.google_maps_key) {
                    Ok(()) => {
                        state.google_key_note = if state.google_maps_key.trim().is_empty() {
                            "Cleared (using keyless KartaView/Wikimedia mode).".to_string()
                        } else {
                            "Saved locally.".to_string()
                        };
                    }
                    Err(e) => {
                        state.google_key_note = format!("Failed: {e}");
                    }
                }
            }
            ui.label(&state.google_key_note);
        });
        egui::CollapsingHeader::new("How to get a Google Maps API key (free monthly tier)")
            .default_open(!engine.has_google_maps_api_key())
            .show(ui, |ui| {
                ui.label("TravelCraft works out of the box without a key (KartaView + Wikimedia Commons). Add a Google Maps key for full Street View, indoor photospheres (e.g. Versailles Hall of Mirrors), and small-town streets (e.g. Hollabrunn Pfarrgasse 4):");
                ui.label("1. Open Google Cloud Console and create or pick a project:");
                ui.hyperlink_to(
                    "https://console.cloud.google.com/google/maps-apis/overview",
                    "https://console.cloud.google.com/google/maps-apis/overview",
                );
                ui.label("2. Enable billing (Google includes a free monthly Maps Platform credit covering ~28,000 Street View Static loads/month; set a $1 budget alert to stay safe).");
                ui.label("3. Under APIs & Services -> Library, enable:");
                ui.label("   - Street View Static API (native Desktop egui viewport)");
                ui.label("   - Maps JavaScript API (60fps Browser & Pico VR viewer)");
                ui.label("   - Routes API (optional: live transit/walk times in Itineraries)");
                ui.label("   - Geocoding API (optional: address fallback when Nominatim misses)");
                ui.label("4. Under APIs & Services -> Credentials -> Create Credentials -> API key.");
                ui.label("5. Restrict the key to only those two APIs, then paste it above and click Save key (or set the TRAVELCRAFT_GOOGLE_MAPS_KEY environment variable).");
            });
    });
    saved
}

#[cfg(test)]
mod tests {
    use super::ConnectionsState;
    use travelcraft_core::publish::INTEL_HUB_SETTING;
    use travelcraft_core::{TravelCraftEngine, TravelCraftError};

    #[test]
    fn one_bad_address_saves_nothing_and_empty_means_off() -> Result<(), TravelCraftError> {
        let engine = TravelCraftEngine::new_in_memory()?;
        let mut state = ConnectionsState::load(&engine);
        assert_eq!(state.rows.len(), 7);
        state.rows[0].value = "http://hub.test".to_string();
        state.rows[1].value = "no-scheme".to_string();
        assert!(!state.save(&engine));
        assert_eq!(ConnectionsState::url(&engine, INTEL_HUB_SETTING), None);

        state.rows[1].value = String::new();
        assert!(state.save(&engine));
        assert_eq!(
            ConnectionsState::url(&engine, INTEL_HUB_SETTING).as_deref(),
            Some("http://hub.test")
        );
        state.rows[0].value = "  ".to_string();
        assert!(state.save(&engine));
        assert_eq!(ConnectionsState::url(&engine, INTEL_HUB_SETTING), None);
        Ok(())
    }
}
