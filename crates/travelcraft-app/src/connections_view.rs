//! Optional servers the person has connected. Empty means off: nothing is contacted.

use eframe::egui;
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
        for row in &mut rows {
            row.value = engine
                .setting_get(&row.key)
                .ok()
                .flatten()
                .unwrap_or_default();
        }
        Self {
            rows,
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

    fn save(&mut self, engine: &TravelCraftEngine) {
        for row in &self.rows {
            let value = row.value.trim();
            if !value.is_empty() && !value.starts_with("http://") && !value.starts_with("https://")
            {
                self.note = format!(
                    "Not saved: {} must start with http:// or https://",
                    row.label
                );
                return;
            }
        }
        for row in &self.rows {
            if let Err(e) = engine.setting_set(&row.key, row.value.trim()) {
                self.note = format!("Not saved: {e}");
                return;
            }
        }
        self.note = "Saved.".to_string();
    }
}

pub fn ui_connections(ui: &mut egui::Ui, engine: &TravelCraftEngine, state: &mut ConnectionsState) {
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
                state.save(engine);
            }
            if ui.button("Fill in local defaults").clicked() {
                for row in &mut state.rows {
                    row.value = row.local_default.to_string();
                }
                state.note = "Filled in. Press Save connections to use them.".to_string();
            }
            ui.label(&state.note);
        });
    });
}
