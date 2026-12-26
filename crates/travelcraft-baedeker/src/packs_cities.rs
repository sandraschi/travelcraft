//! City cartridges for Vienna and Tokyo, built only from places already in the catalogue.
//!
//! Until 2026-12 these two cities lived in a hardcoded enum. Ids stay the same, so journal
//! entries and trip cards still find their place.

use crate::cartridge::{Cartridge, GeoBbox, MapViewport, TransitSnapshot};
use crate::packs_europe::salzburg_city_cartridge;
use crate::packs_japan::kyoto_city_cartridge;
use crate::{ArtworkRecord, BaedekerCatalog, ChronoWaypoint, JAPAN_PRACTICAL, VIENNA_PRACTICAL};

/// Vienna city proper: stops short of the Wachau and Hallstatt.
pub const VIENNA_BBOX: GeoBbox = GeoBbox {
    min_lat: 48.12,
    max_lat: 48.33,
    min_lon: 16.18,
    max_lon: 16.58,
};

/// Tokyo central wards: stops short of Hakone and Nikko.
pub const TOKYO_BBOX: GeoBbox = GeoBbox {
    min_lat: 35.53,
    max_lat: 35.82,
    min_lon: 139.60,
    max_lon: 139.92,
};

fn inside(bbox: &GeoBbox) -> (Vec<ChronoWaypoint>, Vec<ArtworkRecord>) {
    let waypoints = BaedekerCatalog::all_waypoints()
        .into_iter()
        .map(|(_, w)| w)
        .filter(|w| bbox.contains(w.lat, w.lon))
        .collect();
    let artworks = BaedekerCatalog::artworks()
        .into_iter()
        .filter(|a| bbox.contains(a.lat, a.lon))
        .collect();
    (waypoints, artworks)
}

/// Keeps the shape of `template` and replaces everything about the place itself.
fn city_from(
    mut c: Cartridge,
    id: &str,
    title: &str,
    subtitle: &str,
    bbox: GeoBbox,
    viewport: MapViewport,
    practical: &str,
) -> Cartridge {
    let (waypoints, artworks) = inside(&bbox);
    c.id = id.to_string();
    c.title = title.to_string();
    c.subtitle = subtitle.to_string();
    c.description = format!(
        "{title} from the built-in catalogue: {} stops and {} artworks so far.",
        waypoints.len(),
        artworks.len()
    );
    c.version = "1.0.0".to_string();
    c.sources = vec!["travelcraft built-in catalogue".to_string()];
    c.viewport = Some(viewport);
    c.bbox = Some(bbox);
    c.zones = Vec::new();
    c.phrases = Vec::new();
    c.waypoints = waypoints;
    c.artworks = artworks;
    c.spots = Vec::new();
    c.transit = TransitSnapshot {
        summary: practical.to_string(),
        ..TransitSnapshot::default()
    };
    c.itineraries = Vec::new();
    c.routes = Vec::new();
    c.gotchas = Vec::new();
    c.events = Vec::new();
    c.events_refreshed_at = None;
    c.media = Vec::new();
    c.knowledge_tree = None;
    c.survival_kit = Default::default();
    c
}

pub fn vienna_city_cartridge() -> Cartridge {
    city_from(
        salzburg_city_cartridge(),
        "at-vienna",
        "Vienna",
        "Innere Stadt, Ringstrasse and the museum quarter",
        VIENNA_BBOX,
        MapViewport {
            lon: 16.3730,
            lat: 48.2080,
            zoom: 12.0,
        },
        VIENNA_PRACTICAL,
    )
}

pub fn tokyo_city_cartridge() -> Cartridge {
    city_from(
        kyoto_city_cartridge(),
        "jp-tokyo",
        "Tokyo",
        "Central wards from Nihonbashi to Ueno",
        TOKYO_BBOX,
        MapViewport {
            lon: 139.7600,
            lat: 35.6900,
            zoom: 11.6,
        },
        JAPAN_PRACTICAL,
    )
}
