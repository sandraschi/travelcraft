//! Street-map cities. Every installed city cartridge is a map: its box,
//! its home view and its pins come from the cartridge. Nothing is invented.

use giscraft_core::geo::{haversine_m, LonLat};
use travelcraft_baedeker::cartridge::{Cartridge, CartridgeKind, GeoBbox};

use crate::cartridges::CartridgeFilter;
use crate::{TravelCraftEngine, TravelCraftError};

/// A pin on a city map.
#[derive(Debug, Clone, PartialEq)]
pub struct CityPlace {
    pub id: String,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub note: String,
    /// `stop` for a waypoint, `work` for an artwork that is not already
    /// standing on a stop (same building), `spot` for a place to eat or stay.
    pub kind: &'static str,
}

/// One city cartridge, ready for the street map and the trip board.
#[derive(Debug, Clone, PartialEq)]
pub struct CityView {
    pub id: String,
    pub title: String,
    pub country_code: String,
    /// `(lng, lat, slippy zoom)` that frames the whole city.
    pub home: (f64, f64, f32),
    pub bbox: GeoBbox,
    /// Only the pins inside `bbox`.
    pub places: Vec<CityPlace>,
}

impl CityView {
    pub fn contains(&self, lat: f64, lon: f64) -> bool {
        self.bbox.contains(lat, lon)
    }

    fn area(&self) -> f64 {
        (self.bbox.max_lat - self.bbox.min_lat) * (self.bbox.max_lon - self.bbox.min_lon)
    }
}

/// Cards the first board run starts with: Vienna and Tokyo, as before.
pub const SEED_CITY_IDS: [&str; 2] = ["at-vienna", "jp-tokyo"];

/// Old board city values (v0.3.x) and the cartridge they now mean.
pub fn legacy_city_id(raw: &str) -> Option<&'static str> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "vienna" | "wien" => Some("at-vienna"),
        "tokyo" => Some("jp-tokyo"),
        _ => None,
    }
}

/// A city cartridge as a map. The box comes from the cartridge, or from its
/// pins with a small margin; a city with neither has no map and gives None.
pub fn city_view_of(cartridge: &Cartridge) -> Option<CityView> {
    if cartridge.kind != CartridgeKind::City {
        return None;
    }
    let all = places_in_cartridge(cartridge);
    let bbox = match cartridge.bbox.as_ref().filter(|b| b.is_valid()) {
        Some(b) => b.clone(),
        None => bbox_around(&all)?,
    };
    let places: Vec<CityPlace> = all
        .into_iter()
        .filter(|p| bbox.contains(p.lat, p.lon))
        .collect();
    let home = match &cartridge.viewport {
        Some(v) => (v.lon, v.lat, v.zoom),
        None => (
            (bbox.min_lon + bbox.max_lon) / 2.0,
            (bbox.min_lat + bbox.max_lat) / 2.0,
            12.0,
        ),
    };
    Some(CityView {
        id: cartridge.id.clone(),
        title: cartridge.title.clone(),
        country_code: cartridge.country_code.clone(),
        home,
        bbox,
        places,
    })
}

fn bbox_around(places: &[CityPlace]) -> Option<GeoBbox> {
    let first = places.first()?;
    let mut b = GeoBbox {
        min_lat: first.lat,
        max_lat: first.lat,
        min_lon: first.lon,
        max_lon: first.lon,
    };
    for p in places {
        b.min_lat = b.min_lat.min(p.lat);
        b.max_lat = b.max_lat.max(p.lat);
        b.min_lon = b.min_lon.min(p.lon);
        b.max_lon = b.max_lon.max(p.lon);
    }
    let pad = 0.02;
    b.min_lat = (b.min_lat - pad).max(-90.0);
    b.max_lat = (b.max_lat + pad).min(90.0);
    b.min_lon = (b.min_lon - pad).max(-180.0);
    b.max_lon = (b.max_lon + pad).min(180.0);
    Some(b)
}

impl TravelCraftEngine {
    /// Every installed city cartridge that has a map, sorted by title.
    pub fn city_views(&self) -> Result<Vec<CityView>, TravelCraftError> {
        let filter = CartridgeFilter {
            kind: Some(CartridgeKind::City),
            ..CartridgeFilter::default()
        };
        let mut out = Vec::new();
        for summary in self.cartridge_list(&filter)? {
            let cartridge = self.cartridge_get(&summary.id)?;
            if let Some(view) = city_view_of(&cartridge) {
                out.push(view);
            }
        }
        out.sort_by(|a, b| a.title.cmp(&b.title));
        Ok(out)
    }

    pub fn city_view(&self, id: &str) -> Result<CityView, TravelCraftError> {
        let id = legacy_city_id(id).unwrap_or(id);
        let cartridge = self.cartridge_get(id)?;
        city_view_of(&cartridge).ok_or_else(|| {
            TravelCraftError::Invalid(format!("{id} is not a city cartridge with a map"))
        })
    }

    /// Changes whenever a cartridge is added, edited or deleted. Cheap enough
    /// to ask every frame, so views can refresh their city lists.
    pub fn cartridge_stamp(&self) -> (i64, i64) {
        let conn = self.lock();
        conn.query_row(
            "SELECT COUNT(*), COALESCE(MAX(updated_at), 0) FROM cartridges",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap_or((0, 0))
    }

    /// The smallest installed city whose box holds the point, if any.
    pub fn city_view_at(&self, lat: f64, lon: f64) -> Option<CityView> {
        let views = self.city_views().ok()?;
        views
            .into_iter()
            .filter(|v| v.contains(lat, lon))
            .min_by(|a, b| a.area().total_cmp(&b.area()))
    }
}
fn near(lat_a: f64, lon_a: f64, lat_b: f64, lon_b: f64, meters: f64) -> bool {
    let Ok(a) = LonLat::new(lon_a, lat_a) else {
        return false;
    };
    let Ok(b) = LonLat::new(lon_b, lat_b) else {
        return false;
    };
    haversine_m(a, b) < meters
}

fn clip_chars(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let keep = max.saturating_sub(3);
    let mut out: String = text.chars().take(keep).collect();
    out.push_str("...");
    out
}

/// Extract map pins (waypoints, distinct artworks, and geo-located spots) from any Cartridge.
pub fn places_in_cartridge(
    cartridge: &travelcraft_baedeker::cartridge::Cartridge,
) -> Vec<CityPlace> {
    let mut places: Vec<CityPlace> = cartridge
        .waypoints
        .iter()
        .map(|wp| CityPlace {
            id: wp.id.clone(),
            name: wp.name.clone(),
            lat: wp.lat,
            lon: wp.lon,
            note: clip_chars(&wp.visitor_info, 500),
            kind: "stop",
        })
        .collect();
    let stops = places.clone();
    for art in &cartridge.artworks {
        let on_a_stop = stops
            .iter()
            .any(|s| near(s.lat, s.lon, art.lat, art.lon, 120.0));
        if on_a_stop {
            continue;
        }
        places.push(CityPlace {
            id: art.id.clone(),
            name: format!("{} ({})", art.title, art.museum),
            lat: art.lat,
            lon: art.lon,
            note: clip_chars(&art.look_for, 500),
            kind: "work",
        });
    }
    for spot in &cartridge.spots {
        if let (Some(lat), Some(lon)) = (spot.lat, spot.lon) {
            places.push(CityPlace {
                id: spot.id.clone(),
                name: spot.name.clone(),
                lat,
                lon,
                note: clip_chars(&spot.note, 500),
                kind: "spot",
            });
        }
    }
    places
}
