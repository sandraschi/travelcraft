use crate::skins::{self, palette_from_ui};
use eframe::egui::{self, RichText, ScrollArea, Ui};
use std::sync::mpsc::{self, Receiver};
use travelcraft_core::llm::{
    append_chat_transcript, build_preprompt, call_llm_turn, execute_tool_call, is_read_only_tool,
    load_llm_config, ChatMessage, LlmConfig, LlmTurnOutput, PendingToolCall,
};
use travelcraft_core::TravelCraftEngine;

pub enum ChatWorkerMsg {
    TurnDone(Result<LlmTurnOutput, String>),
}

pub struct ChatDockState {
    pub open: bool,
    pub maximized: bool,
    pub cfg: LlmConfig,
    pub input: String,
    pub messages: Vec<ChatMessage>,
    pub pending_confirm: Option<PendingToolCall>,
    pub last_error: Option<String>,
    pub show_prompt_modal: bool,
    pub open_settings_requested: bool,
    pub last_preprompt: String,
    pub last_tokens: usize,
    pub busy: bool,
    pub rx: Option<Receiver<ChatWorkerMsg>>,
    pub tool_rounds: u8,
}

impl Default for ChatDockState {
    fn default() -> Self {
        Self {
            open: false,
            maximized: false,
            cfg: load_llm_config(),
            input: String::new(),
            messages: vec![ChatMessage {
                role: "assistant".into(),
                content: "Hallo! Ich bin der TravelCraft-Berater (Chrono-Cartography + Transit + SightLens). Frag mich z.B.:\n- 'Plane mir 3 Tage Wien mit Schwerpunkt Kunst & Kaffeehaus.'\n- 'Welche Sehenswürdigkeiten liegen in Tokio nahe Asakusa?'\n- 'Fährt die U1 gerade ab Stephansplatz?'".into(),
                tool_name: None,
                tool_args: None,
                tool_result: None,
                is_error: false,
            }],
            pending_confirm: None,
            last_error: None,
            show_prompt_modal: false,
            open_settings_requested: false,
            last_preprompt: String::new(),
            last_tokens: 0,
            busy: false,
            rx: None,
            tool_rounds: 0,
        }
    }
}

impl ChatDockState {
    pub fn poll(&mut self, engine: &TravelCraftEngine, active_country: &str, active_view: &str) {
        let Some(rx) = self.rx.as_ref() else {
            return;
        };
        if let Ok(ChatWorkerMsg::TurnDone(res)) = rx.try_recv() {
            self.busy = false;
            self.rx = None;
            match res {
                Ok(LlmTurnOutput::AssistantText(txt)) => {
                    self.last_error = None;
                    self.tool_rounds = 0;
                    let msg = ChatMessage {
                        role: "assistant".into(),
                        content: txt,
                        tool_name: None,
                        tool_args: None,
                        tool_result: None,
                        is_error: false,
                    };
                    if self.cfg.save_transcripts {
                        append_chat_transcript(&msg);
                    }
                    self.messages.push(msg);
                }
                Ok(LlmTurnOutput::ToolCalls(tcs)) => {
                    if let Some(tc) = tcs.into_iter().next() {
                        if self.tool_rounds >= 6 {
                            self.last_error = Some("Maximale Tool-Runden (6) erreicht.".into());
                            self.tool_rounds = 0;
                            return;
                        }
                        if is_read_only_tool(&tc.name) {
                            self.run_tool_and_continue(engine, active_country, active_view, &tc);
                        } else {
                            self.pending_confirm = Some(tc);
                        }
                    }
                }
                Err(e) => {
                    self.last_error = Some(e);
                }
            }
        }
    }

    fn run_tool_and_continue(
        &mut self,
        engine: &TravelCraftEngine,
        active_country: &str,
        active_view: &str,
        tc: &PendingToolCall,
    ) {
        self.tool_rounds += 1;
        let (out, is_err) = match execute_tool_call(engine, &tc.name, &tc.arguments) {
            Ok(s) => (s, false),
            Err(e) => (format!("{{\"error\": \"{e}\"}}"), true),
        };
        let msg = ChatMessage {
            role: "tool".into(),
            content: format!("[Tool {} Ergebnis]: {}", tc.name, out),
            tool_name: Some(tc.name.clone()),
            tool_args: Some(tc.arguments.clone()),
            tool_result: Some(out),
            is_error: is_err,
        };
        if self.cfg.save_transcripts {
            append_chat_transcript(&msg);
        }
        self.messages.push(msg);
        self.spawn_turn(engine, active_country, active_view);
    }

    pub fn send_user_message(
        &mut self,
        engine: &TravelCraftEngine,
        active_country: &str,
        active_view: &str,
    ) {
        let text = self.input.trim().to_string();
        if text.is_empty() || self.busy {
            return;
        }
        self.input.clear();
        self.last_error = None;
        self.tool_rounds = 0;
        let msg = ChatMessage {
            role: "user".into(),
            content: text,
            tool_name: None,
            tool_args: None,
            tool_result: None,
            is_error: false,
        };
        if self.cfg.save_transcripts {
            append_chat_transcript(&msg);
        }
        self.messages.push(msg);
        self.spawn_turn(engine, active_country, active_view);
    }

    fn spawn_turn(&mut self, engine: &TravelCraftEngine, active_country: &str, active_view: &str) {
        let prep = build_preprompt(
            engine,
            active_country,
            active_view,
            &self.cfg.user_extra_prompt,
        );
        self.last_preprompt = prep.full_text.clone();
        self.last_tokens = prep.estimated_tokens;
        let cfg = self.cfg.clone();
        let history = self.messages.clone();

        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        self.busy = true;
        std::thread::spawn(move || {
            let res = call_llm_turn(&cfg, &prep.full_text, &history);
            let _ = tx.send(ChatWorkerMsg::TurnDone(res));
        });
    }

    pub fn ui(
        &mut self,
        ui: &mut Ui,
        engine: &TravelCraftEngine,
        active_country: &str,
        active_view: &str,
    ) {
        let pal = palette_from_ui(ui);
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
        ui.horizontal(|ui| {
            let led_col = if self.busy {
                pal.accent
            } else if self.last_error.is_some() {
                pal.warn
            } else {
                pal.ok
            };
            skins::status_led(ui, led_col);
            ui.heading("TravelCraft Advisor");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("X").clicked() {
                    self.open = false;
                }
                if ui
                    .small_button(if self.maximized { "Normal" } else { "Max" })
                    .clicked()
                {
                    self.maximized = !self.maximized;
                }
                if ui.small_button("Clear").clicked() {
                    self.messages.truncate(1);
                    self.last_error = None;
                    self.pending_confirm = None;
                }
            });
        });

        ui.horizontal_wrapped(|ui| {
            let model_txt = if self.cfg.model.trim().is_empty() {
                "Auto / Settings..."
            } else {
                self.cfg.model.as_str()
            };
            let pill = format!("{} | {}", self.cfg.provider.label(), model_txt);
            if ui.small_button(pill).clicked() {
                self.open_settings_requested = true;
            }
            ui.checkbox(&mut self.cfg.tools_enabled, "Tools");
            if ui.small_button("View prompt").clicked() {
                let prep = build_preprompt(
                    engine,
                    active_country,
                    active_view,
                    &self.cfg.user_extra_prompt,
                );
                self.last_preprompt = prep.full_text;
                self.last_tokens = prep.estimated_tokens;
                self.show_prompt_modal = true;
            }
            ui.label(
                RichText::new(format!("~{} tok / 16k", self.last_tokens))
                    .small()
                    .weak(),
            );
        });

        if !self.cfg.provider.is_local(&self.cfg.base_url) {
            ui.colored_label(
                pal.warn,
                format!(
                    "Notice: Chat sends travel data to {}.",
                    self.cfg.provider.label()
                ),
            );
        }

        ui.separator();

        let (user_col, tool_col, assistant_col) = (pal.accent, pal.ok, pal.text);

        ScrollArea::vertical()
            .id_salt("travel_chat_scroll")
            .max_height((ui.available_height() - 115.0).max(120.0))
            .stick_to_bottom(true)
            .show(ui, |ui| {
                for m in &self.messages {
                    let (prefix, color) = match m.role.as_str() {
                        "user" => ("You", user_col),
                        "tool" => ("Tool", tool_col),
                        _ => ("TravelCraft", assistant_col),
                    };
                    skins::card(ui, |ui| {
                        ui.label(RichText::new(prefix).size(11.5).strong().color(color));
                        ui.label(&m.content);
                    });
                    ui.add_space(5.0);
                }

                if let Some(tc) = self.pending_confirm.clone() {
                    skins::card(ui, |ui| {
                        ui.label(
                            RichText::new(format!("Confirm write action: {}", tc.name))
                                .strong()
                                .color(pal.warn),
                        );
                        ui.label(tc.arguments.to_string());
                        ui.horizontal(|ui| {
                            if ui.button("Allow once").clicked() {
                                self.pending_confirm = None;
                                self.run_tool_and_continue(
                                    engine,
                                    active_country,
                                    active_view,
                                    &tc,
                                );
                            }
                            if ui.button("Deny").clicked() {
                                self.pending_confirm = None;
                                self.messages.push(ChatMessage {
                                    role: "tool".into(),
                                    content: "Denied by user.".into(),
                                    tool_name: Some(tc.name),
                                    tool_args: None,
                                    tool_result: None,
                                    is_error: false,
                                });
                            }
                        });
                    });
                }

                if let Some(err) = self.last_error.clone() {
                    skins::card(ui, |ui| {
                        ui.colored_label(pal.danger, format!("Error: {err}"));
                        ui.horizontal(|ui| {
                            if ui.small_button("Retry").clicked() {
                                self.last_error = None;
                                self.spawn_turn(engine, active_country, active_view);
                            }
                            if ui.small_button("LLM & Settings").clicked() {
                                self.open_settings_requested = true;
                            }
                        });
                    });
                }
            });

        ui.separator();
        if self.busy {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Thinking...");
            });
        }

        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let send_clicked = ui
                .add_enabled(!self.busy, egui::Button::new("Send"))
                .clicked();
            let resp = ui.add(
                egui::TextEdit::singleline(&mut self.input)
                    .hint_text("Ask about Vienna, Tokyo, routes, SightLens, transit...")
                    .desired_width(ui.available_width()),
            );
            let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if (send_clicked || enter) && !self.busy {
                self.send_user_message(engine, active_country, active_view);
            }
        });

        if self.show_prompt_modal {
            egui::Window::new("Chat Preprompt (Skills + Live Status)")
                .open(&mut self.show_prompt_modal)
                .default_width(600.0)
                .show(ui.ctx(), |ui| {
                    ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                        ui.monospace(&self.last_preprompt);
                    });
                });
        }
    }
}
