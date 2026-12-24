//! "500 Places You Must See Before You Transmigrate" curated atlas loader.
//!
//! Backed by `assets/transmigrate_500.json` (compiled in via `include_str!`),
//! organized into 10 thematic wings of 50 target slots each.

use serde::{Deserialize, Serialize};

/// Target total size of the atlas.
pub const TRANSMIGRATE_TARGET: usize = 500;

/// The 10 curatorial wings (50 target places each).
pub const TRANSMIGRATE_WINGS: &[&str] = &[
    "Sensational Interiors",
    "Active Volcanoes & Calderas",
    "High Peaks & Alpine",
    "Lost Cities & Wonders",
    "Palaces & Strongholds",
    "Canyons & Extreme Earth",
    "Iconic Streets & Cities",
    "Temples & Sanctuaries",
    "Libraries & Architecture",
    "Edge of the World",
];

/// One curated entry in "500 Places You Must See Before You Transmigrate".
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransmigratePlace {
    pub rank: u32,
    pub id: String,
    pub name: String,
    pub country: String,
    pub wing: String,
    pub lat: f64,
    pub lon: f64,
    pub heading: f64,
    pub pitch: f64,
    pub fov: f64,
    pub wiki_title: String,
    pub description: String,
}

const RAW_JSON: &str = include_str!("../assets/transmigrate_500.json");

/// Load the compiled-in curated catalog.
pub fn transmigrate_500() -> Vec<TransmigratePlace> {
    serde_json::from_str(RAW_JSON).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::{transmigrate_500, TRANSMIGRATE_TARGET, TRANSMIGRATE_WINGS};
    use std::collections::{HashMap, HashSet};

    #[test]
    fn catalog_parses_with_unique_ids_valid_coords_and_known_wings() {
        let items = transmigrate_500();
        assert_eq!(
            items.len(),
            TRANSMIGRATE_TARGET,
            "expected complete 500-place atlas, got {}",
            items.len()
        );
        let mut ids = HashSet::new();
        let mut ranks = HashSet::new();
        let mut wing_counts: HashMap<&str, usize> = HashMap::new();
        for p in &items {
            assert!(ids.insert(p.id.as_str()), "duplicate id: {}", p.id);
            assert!(ranks.insert(p.rank), "duplicate rank: {}", p.rank);
            assert!((-85.0..=85.0).contains(&p.lat), "bad lat on {}", p.id);
            assert!((-180.0..=180.0).contains(&p.lon), "bad lon on {}", p.id);
            assert!(
                TRANSMIGRATE_WINGS.contains(&p.wing.as_str()),
                "unknown wing '{}' on {}",
                p.wing,
                p.id
            );
            assert!(
                p.description.trim().len() >= 60,
                "annotation too short on {}",
                p.id
            );
            assert!(
                !p.wiki_title.trim().is_empty(),
                "empty wiki_title on {}",
                p.id
            );
            *wing_counts.entry(p.wing.as_str()).or_insert(0) += 1;
        }
        for wing in TRANSMIGRATE_WINGS {
            assert_eq!(
                wing_counts.get(wing).copied().unwrap_or(0),
                50,
                "wing '{wing}' should have exactly 50 entries"
            );
        }
        // Signature anchors requested by user
        for must_have in [
            "t500-versailles-mirrors",
            "t500-angkor-wat",
            "t500-mt-fuji-crater",
            "t500-grossglockner",
            "t500-kilauea-halemaumau",
            "t500-admont-library",
        ] {
            assert!(
                ids.contains(must_have),
                "missing signature anchor {must_have}"
            );
        }
    }
}
