use crate::chat_dock::ChatDockState;
use crate::skins::{self, palette_from_ui, SkinState};
use craft_biz_ui::i18n::{locale_selector, LocaleState};
use eframe::egui::{self, RichText, ScrollArea, Ui};
use std::sync::mpsc::{self, Receiver};
use travelcraft_core::llm::{
    discover_llms, resolve_api_key, save_llm_config, test_llm_connection, DiscoveryReport,
    LlmProvider,
};

pub enum SettingsWorkerMsg {
    ScanDone(DiscoveryReport),
    TestDone(Result<String, String>),
}

#[derive(Default)]
pub struct SettingsState {
    pub report: Option<DiscoveryReport>,
    pub scanning: bool,
    pub testing: bool,
    pub test_result: Option<Result<String, String>>,
    pub save_msg: String,
    pub rx: Option<Receiver<SettingsWorkerMsg>>,
    pub auto_scanned: bool,
}

impl SettingsState {
    pub fn start_scan(&mut self, ollama_url: &str, lm_url: &str) {
        if self.scanning || self.testing {
            return;
        }
        let o_url = ollama_url.to_string();
        let l_url = lm_url.to_string();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.scanning = true;
        std::thread::spawn(move || {
            let rep = discover_llms(&o_url, &l_url);
            let _ = tx.send(SettingsWorkerMsg::ScanDone(rep));
        });
    }

    pub fn start_test(&mut self, chat: &ChatDockState) {
        if self.scanning || self.testing {
            return;
        }
        let cfg = chat.cfg.clone();
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.testing = true;
        self.test_result = None;
        std::thread::spawn(move || {
            let res = test_llm_connection(&cfg);
            let _ = tx.send(SettingsWorkerMsg::TestDone(res));
        });
    }

    pub fn poll(&mut self, chat: &mut ChatDockState) {
        if !self.auto_scanned {
            self.auto_scanned = true;
            let o_url = if chat.cfg.provider == LlmProvider::Ollama {
                chat.cfg.base_url.as_str()
            } else {
                "http://127.0.0.1:11434"
            };
            let l_url = if chat.cfg.provider == LlmProvider::LmStudio {
                chat.cfg.base_url.as_str()
            } else {
                "http://127.0.0.1:1234"
            };
            self.start_scan(o_url, l_url);
        }

        let Some(rx) = self.rx.as_ref() else {
            return;
        };
        if let Ok(msg) = rx.try_recv() {
            self.rx = None;
            match msg {
                SettingsWorkerMsg::ScanDone(rep) => {
                    self.scanning = false;
                    if chat.cfg.model.trim().is_empty() {
                        if let Some(prov) = rep.recommended_provider {
                            chat.cfg.provider = prov;
                            chat.cfg.base_url = prov.default_base_url().to_string();
                        }
                        if let Some(m) = &rep.recommended_model {
                            chat.cfg.model = m.clone();
                            let _ = save_llm_config(&chat.cfg);
                        }
                    }
                    self.report = Some(rep);
                }
                SettingsWorkerMsg::TestDone(res) => {
                    self.testing = false;
                    self.test_result = Some(res);
                }
            }
        }
    }
}

pub fn ui_llm_settings(
    ui: &mut Ui,
    st: &mut SettingsState,
    chat: &mut ChatDockState,
    skin: &mut SkinState,
    locale_state: &mut LocaleState,
) -> bool {
    let mut locale_changed = false;
    let pal = palette_from_ui(ui);
    let biz_pal = skin.palette();
    ui.heading("Appearance, Language & LLM Settings");
    ui.label(
        RichText::new(
            "Configure skins, backdrops, interface language, local LLM discovery (Ollama / LM Studio), BYOK keys, and Agentic IDE MCP integration.",
        )
        .weak(),
    );
    ui.add_space(6.0);

    ScrollArea::vertical().show(ui, |ui| {
        skins::skin_settings_card(ui, skin);
        ui.add_space(8.0);
        skins::skin_card(ui, &biz_pal, |ui| {
            ui.horizontal(|ui| {
                ui.strong("Interface Language:");
                if locale_selector(ui, "travelcraft_settings_lang", &mut locale_state.locale) {
                    locale_state.save();
                    locale_changed = true;
                }
            });
        });
        ui.add_space(8.0);

        ui.columns(2, |cols| {
            skins::skin_card(&mut cols[0], &biz_pal, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("1. Local LLMs & Env Keys");
                    if ui
                        .add_enabled(
                            !st.scanning && !st.testing,
                            egui::Button::new(if st.scanning {
                                "Scanning..."
                            } else {
                                "Scan Now"
                            }),
                        )
                        .clicked()
                    {
                        st.start_scan("http://127.0.0.1:11434", "http://127.0.0.1:1234");
                    }
                });
                ui.separator();

                if let Some(rep) = &st.report {
                    ui.horizontal(|ui| {
                        skins::status_led(
                            ui,
                            if rep.ollama_online { pal.ok } else { pal.warn },
                        );
                        ui.label(RichText::new("Ollama:").strong());
                        if rep.ollama_online {
                            ui.colored_label(
                                pal.ok,
                                format!("ONLINE ({} models)", rep.ollama_models.len()),
                            );
                        } else {
                            ui.colored_label(pal.warn, "OFFLINE");
                        }
                    });
                    if let Some(err) = &rep.ollama_error {
                        ui.label(RichText::new(err).small().weak());
                    } else {
                        ui.label(RichText::new("Click a model to select:").small().weak());
                        ScrollArea::vertical()
                            .id_salt("travel_ollama_model_list")
                            .max_height(190.0)
                            .show(ui, |ui| {
                                for m in &rep.ollama_models {
                                    let selected = chat.cfg.provider == LlmProvider::Ollama
                                        && chat.cfg.model == m.name;
                                    let mut badges = Vec::new();
                                    if m.is_loaded {
                                        badges.push("VRAM".to_string());
                                    }
                                    if !m.parameter_size.is_empty() {
                                        badges.push(m.parameter_size.clone());
                                    }
                                    if m.supports_tools {
                                        badges.push("tools".to_string());
                                    }
                                    if m.is_embedding {
                                        badges.push("embed".to_string());
                                    }
                                    if m.size_gb > 0.0 {
                                        badges.push(format!("{:.1} GB", m.size_gb));
                                    }
                                    let label = if badges.is_empty() {
                                        m.name.clone()
                                    } else {
                                        format!("{} [{}]", m.name, badges.join(" | "))
                                    };
                                    if ui
                                        .add_enabled(
                                            !m.is_embedding,
                                            egui::Button::selectable(selected, label),
                                        )
                                        .clicked()
                                    {
                                        chat.cfg.provider = LlmProvider::Ollama;
                                        chat.cfg.base_url = rep.ollama_url.clone();
                                        chat.cfg.model = m.name.clone();
                                        st.save_msg.clear();
                                    }
                                }
                            });
                    }

                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        skins::status_led(
                            ui,
                            if rep.lm_studio_online {
                                pal.ok
                            } else {
                                pal.muted
                            },
                        );
                        ui.label(RichText::new("LM Studio:").strong());
                        if rep.lm_studio_online {
                            ui.colored_label(
                                pal.ok,
                                format!("ONLINE ({} models)", rep.lm_studio_models.len()),
                            );
                        } else {
                            ui.label(RichText::new("OFFLINE").weak());
                        }
                    });
                    if rep.lm_studio_online {
                        for m in &rep.lm_studio_models {
                            let selected = chat.cfg.provider == LlmProvider::LmStudio
                                && chat.cfg.model == m.name;
                            if ui.selectable_label(selected, &m.name).clicked() {
                                chat.cfg.provider = LlmProvider::LmStudio;
                                chat.cfg.base_url = rep.lm_studio_url.clone();
                                chat.cfg.model = m.name.clone();
                            }
                        }
                    }

                    ui.add_space(6.0);
                    ui.label(RichText::new("Environment API Keys:").strong());
                    ui.horizontal_wrapped(|ui| {
                        for (k, ok) in &rep.env_keys {
                            skins::status_led(ui, if *ok { pal.ok } else { pal.muted });
                            if *ok {
                                ui.colored_label(pal.ok, format!("[{k}: SET]"));
                            } else {
                                ui.label(RichText::new(format!("[{k}: -]")).small().weak());
                            }
                        }
                    });
                } else {
                    ui.spinner();
                    ui.label("Scanning local models and environment keys...");
                }
            });

            skins::skin_card(&mut cols[1], &biz_pal, |ui| {
                ui.heading("2. Active Provider & BYOK");
                ui.separator();

                ui.horizontal_wrapped(|ui| {
                    for p in LlmProvider::ALL {
                        if ui
                            .selectable_label(chat.cfg.provider == p, p.label())
                            .clicked()
                        {
                            chat.cfg.provider = p;
                            chat.cfg.base_url = p.default_base_url().to_string();
                            let hint = p.default_model_hint();
                            if !hint.is_empty() {
                                chat.cfg.model = hint.to_string();
                            }
                            st.test_result = None;
                        }
                    }
                });

                if chat.cfg.provider == LlmProvider::OpenAiCompat {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Presets:").small());
                        if ui.small_button("OpenAI").clicked() {
                            chat.cfg.base_url = "https://api.openai.com".into();
                            chat.cfg.model = "gpt-4o-mini".into();
                        }
                        if ui.small_button("OpenRouter").clicked() {
                            chat.cfg.base_url = "https://openrouter.ai/api".into();
                            chat.cfg.model = "google/gemini-2.5-flash".into();
                        }
                        if ui.small_button("Groq").clicked() {
                            chat.cfg.base_url = "https://api.groq.com/openai".into();
                            chat.cfg.model = "llama-3.3-70b-versatile".into();
                        }
                    });
                } else if chat.cfg.provider == LlmProvider::Gemini {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Gemini Models:").small());
                        for m in ["gemini-2.5-flash", "gemini-2.5-pro", "gemini-2.0-flash"] {
                            if ui.small_button(m).clicked() {
                                chat.cfg.model = m.into();
                            }
                        }
                    });
                }

                ui.add_space(4.0);
                egui::Grid::new("travel_llm_settings_grid")
                    .num_columns(2)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        ui.label("Base URL:");
                        ui.add(
                            egui::TextEdit::singleline(&mut chat.cfg.base_url)
                                .desired_width(260.0),
                        );
                        ui.end_row();

                        ui.label("Model:");
                        ui.add(
                            egui::TextEdit::singleline(&mut chat.cfg.model).desired_width(260.0),
                        );
                        ui.end_row();

                        ui.label("API Key (BYOK):");
                        ui.add(
                            egui::TextEdit::singleline(&mut chat.cfg.api_key)
                                .password(true)
                                .hint_text("empty = use Env key (if set)")
                                .desired_width(260.0),
                        );
                        ui.end_row();
                    });

                let key_status = if chat.cfg.provider.is_local(&chat.cfg.base_url) {
                    "Local - no API key required."
                } else if !chat.cfg.api_key.trim().is_empty() {
                    "BYOK key configured."
                } else if resolve_api_key(&chat.cfg).is_some() {
                    "Env key auto-detected (leaving empty is fine)."
                } else {
                    "No API key found - enter BYOK or set an environment variable."
                };
                ui.label(RichText::new(key_status).small().weak());

                ui.add_space(6.0);
                ui.checkbox(&mut chat.cfg.tools_enabled, "Enable tool calling in chat");
                ui.checkbox(
                    &mut chat.cfg.save_transcripts,
                    "Save chat transcripts locally (.jsonl)",
                );
                ui.label("Extra System Note:");
                ui.text_edit_multiline(&mut chat.cfg.user_extra_prompt);

                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            !st.testing && !st.scanning,
                            egui::Button::new(if st.testing {
                                "Testing..."
                            } else {
                                "Test Connection"
                            }),
                        )
                        .clicked()
                    {
                        st.start_test(chat);
                    }
                    if ui.button("Save Settings").clicked() {
                        match save_llm_config(&chat.cfg) {
                            Ok(()) => st.save_msg = "Saved.".into(),
                            Err(e) => st.save_msg = format!("Error: {e}"),
                        }
                    }
                    if !st.save_msg.is_empty() {
                        ui.colored_label(pal.ok, &st.save_msg);
                    }
                });

                if let Some(res) = &st.test_result {
                    ui.add_space(4.0);
                    match res {
                        Ok(msg) => {
                            ui.colored_label(pal.ok, msg);
                        }
                        Err(err) => {
                            ui.colored_label(pal.danger, format!("Test failed: {err}"));
                        }
                    }
                }

                ui.add_space(10.0);
                ui.separator();
                ui.heading("3. Agentic IDE Coop (MCP)");
                ui.label(
                    RichText::new(
                        "TravelCraft ships a complete stdio MCP server (Tools + Bundled Skills). In Antigravity / Claude / Cursor no separate API key is needed:",
                    )
                    .small()
                    .weak(),
                );
                let exe_hint = std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|d| d.join("travelcraft-mcp.exe")))
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "travelcraft-mcp.exe".into());
                ui.monospace(format!("Command: {exe_hint}"));
                ui.monospace("CLI Smoke: .\\start.ps1 -Smoke | MCP: .\\start.ps1 -Mcp");
            });
        });
    });
    locale_changed
}
