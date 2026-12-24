//! Curated global preset destinations for Virtual Travel ("Wander") mode.
//!
//! Backed by the "500 Places You Must See Before You Transmigrate" atlas so
//! every curated wonder is immediately available offline in Wander, Pico WebXR,
//! MCP, and CLI.

use serde::{Deserialize, Serialize};

use crate::transmigrate::transmigrate_500;

/// A built-in preset destination for virtual exploration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresetDestination {
    pub id: String,
    pub name: String,
    pub country: String,
    pub category: String,
    pub lat: f64,
    pub lon: f64,
    pub heading: f64,
    pub pitch: f64,
    pub fov: f64,
    pub description: String,
    pub wiki_title: String,
}

/// Curated global destinations sourced from the Transmigrate 500 atlas.
pub fn builtin_presets() -> Vec<PresetDestination> {
    transmigrate_500()
        .into_iter()
        .map(|p| PresetDestination {
            id: p.id,
            name: p.name,
            country: p.country,
            category: p.wing,
            lat: p.lat,
            lon: p.lon,
            heading: p.heading,
            pitch: p.pitch,
            fov: p.fov,
            description: p.description,
            wiki_title: p.wiki_title,
        })
        .collect()
}
