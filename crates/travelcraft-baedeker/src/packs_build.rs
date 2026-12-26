//! Small builders for hand-written cartridges, so each pack reads as data.

use crate::cartridge::{LocalSpot, PhraseEntry, PriceTier, SpotCategory, Zone};
use crate::{ChronoWaypoint, SensoryAtmosphere};

pub(crate) fn s(v: &str) -> String {
    v.to_string()
}

pub(crate) fn zone(id: &str, name: &str, lat: f64, lon: f64, summary: &str) -> Zone {
    Zone {
        id: s(id),
        name: s(name),
        summary: s(summary),
        lat: Some(lat),
        lon: Some(lon),
    }
}

/// A sight. Coordinates come from the Wikipedia or Wikidata entry named in
/// the pack's `sources`; the sensory fields stay empty rather than invented.
#[allow(clippy::too_many_arguments)]
pub(crate) fn stop(
    id: &str,
    name: &str,
    zone_id: &str,
    lat: f64,
    lon: f64,
    year_ad: i32,
    era: &str,
    narrative: &str,
    visitor_info: &str,
) -> ChronoWaypoint {
    ChronoWaypoint {
        id: s(id),
        name: s(name),
        region: s(zone_id),
        lat,
        lon,
        year_ad,
        historic_narrative: s(narrative),
        sensory_profile: SensoryAtmosphere {
            acoustic_profile: String::new(),
            architectural_era: s(era),
            olfactory_notes: String::new(),
            light_condition: String::new(),
        },
        culinary_specialty: Vec::new(),
        visitor_info: s(visitor_info),
    }
}

/// A place to eat. `sources` holds the page or map entry the position was
/// checked against, then the venue's own site when it has one.
#[allow(clippy::too_many_arguments)]
pub(crate) fn eat(
    id: &str,
    name: &str,
    category: SpotCategory,
    tier: PriceTier,
    zone_id: &str,
    address: &str,
    lat: f64,
    lon: f64,
    currency: &str,
    note: &str,
    tags: &[&str],
    sources: &[&str],
    checked: &str,
) -> LocalSpot {
    LocalSpot {
        id: s(id),
        name: s(name),
        category,
        tier: Some(tier),
        zone_id: s(zone_id),
        address: s(address),
        lat: Some(lat),
        lon: Some(lon),
        price_band: s(currency),
        booking_note: String::new(),
        note: s(note),
        tags: tags.iter().map(|t| s(t)).collect(),
        photo_uris: Vec::new(),
        source_urls: sources.iter().map(|t| s(t)).collect(),
        verified_at: Some(s(checked)),
    }
}

pub(crate) fn phrase(phrase: &str, local: &str, pronunciation: &str, context: &str) -> PhraseEntry {
    PhraseEntry {
        phrase: s(phrase),
        local: s(local),
        pronunciation: s(pronunciation),
        context: s(context),
    }
}
