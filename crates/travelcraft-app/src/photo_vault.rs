//! Shared background photo vault for TravelCraft views.
//!
//! Checks SQLite (`media_cache`) synchronously first for instant offline display,
//! then auto-fetches missing photos in a single background worker thread via
//! Wikimedia / Wikipedia REST + KartaView fallback and caches them permanently
//! in SQLite. Never touches the network on in-memory test engines.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

use eframe::egui::{self, CornerRadius, Stroke, TextureHandle, TextureId, Vec2};
use travelcraft_core::wander::LiveWanderTransport;
use travelcraft_core::TravelCraftEngine;

use crate::skins::SkinPalette;
use crate::wander_view::decode_image_to_color;

const MAX_IN_FLIGHT: usize = 16;

struct PhotoJob {
    place_id: String,
    title_hint: String,
    lat: f64,
    lon: f64,
}

struct PhotoOutcome {
    place_id: String,
    bytes: Option<Vec<u8>>,
    extract: String,
}

#[derive(Default)]
pub struct PhotoVault {
    textures: HashMap<String, TextureHandle>,
    essays: HashMap<String, String>,
    in_flight: HashSet<String>,
    failed: HashSet<String>,
    checked_disk: HashSet<String>,
    tx: Option<Sender<PhotoJob>>,
    rx: Option<Receiver<PhotoOutcome>>,
}

impl PhotoVault {
    /// Drain completed background photo fetches and upload them to GPU textures.
    pub fn poll(&mut self, ctx: &egui::Context) {
        let mut disconnected = false;
        if let Some(ref rx) = self.rx {
            loop {
                match rx.try_recv() {
                    Ok(out) => {
                        self.in_flight.remove(&out.place_id);
                        if !out.extract.trim().is_empty() {
                            self.essays.insert(out.place_id.clone(), out.extract);
                        }
                        if let Some(bytes) = out.bytes {
                            if let Ok(img) = decode_image_to_color(&bytes) {
                                let handle = ctx.load_texture(
                                    format!("vault-photo-{}", out.place_id),
                                    img,
                                    egui::TextureOptions::LINEAR,
                                );
                                self.textures.insert(out.place_id, handle);
                            } else {
                                self.failed.insert(out.place_id);
                            }
                        } else {
                            self.failed.insert(out.place_id);
                        }
                    }
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if disconnected {
            self.tx = None;
            self.rx = None;
            self.in_flight.clear();
        }
        if !self.in_flight.is_empty() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
    }

    /// Return a GPU texture for `place_id` if already cached in memory or SQLite,
    /// otherwise enqueue a non-blocking background fetch (persistent engines only).
    pub fn ensure(
        &mut self,
        ctx: &egui::Context,
        engine: &TravelCraftEngine,
        place_id: &str,
        title_hint: &str,
        lat: f64,
        lon: f64,
    ) -> Option<TextureId> {
        if let Some(tex) = self.textures.get(place_id) {
            return Some(tex.id());
        }
        if self.failed.contains(place_id) {
            return None;
        }

        // Fast synchronous SQLite check (once per place_id per session).
        if !self.checked_disk.contains(place_id) {
            self.checked_disk.insert(place_id.to_string());
            if let Ok(Some((bytes, _mime, extract))) = engine.cached_place_photo(place_id) {
                if !extract.trim().is_empty() {
                    self.essays.insert(place_id.to_string(), extract);
                }
                if let Ok(img) = decode_image_to_color(&bytes) {
                    let handle = ctx.load_texture(
                        format!("vault-photo-{place_id}"),
                        img,
                        egui::TextureOptions::LINEAR,
                    );
                    let id = handle.id();
                    self.textures.insert(place_id.to_string(), handle);
                    return Some(id);
                }
            }
        }

        // Never hit the network during in-memory headless tests.
        if !engine.is_persistent() {
            return None;
        }
        if self.in_flight.contains(place_id) || self.in_flight.len() >= MAX_IN_FLIGHT {
            return None;
        }

        self.ensure_worker(engine.db_path().map(PathBuf::from));
        if let Some(ref tx) = self.tx {
            if tx
                .send(PhotoJob {
                    place_id: place_id.to_string(),
                    title_hint: title_hint.to_string(),
                    lat,
                    lon,
                })
                .is_ok()
            {
                self.in_flight.insert(place_id.to_string());
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }
        None
    }

    pub fn is_loading(&self, place_id: &str) -> bool {
        self.in_flight.contains(place_id)
    }

    pub fn essay(&self, place_id: &str) -> Option<&str> {
        self.essays.get(place_id).map(String::as_str)
    }

    pub fn retry(&mut self, place_id: &str) {
        self.failed.remove(place_id);
        self.checked_disk.remove(place_id);
    }

    fn ensure_worker(&mut self, db_path: Option<PathBuf>) {
        if self.tx.is_some() {
            return;
        }
        let (job_tx, job_rx) = mpsc::channel::<PhotoJob>();
        let (out_tx, out_rx) = mpsc::channel::<PhotoOutcome>();
        self.tx = Some(job_tx);
        self.rx = Some(out_rx);

        std::thread::spawn(move || {
            let eng = match db_path {
                Some(p) => TravelCraftEngine::open(p).ok(),
                None => TravelCraftEngine::new_in_memory().ok(),
            };
            let transport = LiveWanderTransport::new().ok();
            let (Some(eng), Some(transport)) = (eng, transport) else {
                return;
            };
            while let Ok(job) = job_rx.recv() {
                let fetched = eng
                    .fetch_place_photo_with(
                        &job.place_id,
                        &job.title_hint,
                        job.lat,
                        job.lon,
                        &transport,
                    )
                    .ok()
                    .flatten();
                let outcome = match fetched {
                    Some((bytes, _mime, extract)) => PhotoOutcome {
                        place_id: job.place_id,
                        bytes: Some(bytes),
                        extract,
                    },
                    None => PhotoOutcome {
                        place_id: job.place_id,
                        bytes: None,
                        extract: String::new(),
                    },
                };
                if out_tx.send(outcome).is_err() {
                    break;
                }
            }
        });
    }
}

/// Render a rounded photo thumbnail or subtle themed placeholder.
pub fn draw_photo_slot(
    ui: &mut egui::Ui,
    tex: Option<TextureId>,
    loading: bool,
    size: Vec2,
    pal: &SkinPalette,
) {
    if let Some(tex_id) = tex {
        ui.add(
            egui::Image::new((tex_id, size))
                .corner_radius(CornerRadius::same(6))
                .fit_to_exact_size(size),
        );
    } else {
        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), pal.input_bg);
        ui.painter().rect_stroke(
            rect,
            CornerRadius::same(6),
            Stroke::new(1.0, pal.border),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            if loading { "Loading..." } else { "Photo" },
            egui::FontId::proportional(11.5),
            pal.muted,
        );
    }
}
