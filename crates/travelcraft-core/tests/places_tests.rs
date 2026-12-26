#![allow(clippy::unwrap_used, clippy::expect_used)]

use travelcraft_baedeker::builtins::builtin_cartridges;
use travelcraft_baedeker::cartridge::{CartridgeKind, SpotCategory};
use travelcraft_core::TravelCraftEngine;

fn engine() -> TravelCraftEngine {
    TravelCraftEngine::new_in_memory().expect("engine")
}

#[test]
fn resolve_accepts_code_name_and_id() {
    let e = engine();
    for (query, id) in [
        ("AT", "at"),
        ("austria", "at"),
        ("Wien", "at-vienna"),
        ("vienna", "at-vienna"),
        ("at-vienna", "at-vienna"),
        ("IT", "it"),
        ("Tokyo", "jp-tokyo"),
        ("  Kyoto ", "jp-kyoto"),
    ] {
        assert_eq!(
            e.resolve_place(query).expect(query).cartridge.id,
            id,
            "{query}"
        );
    }
}

#[test]
fn resolve_unknown_is_not_found() {
    let e = engine();
    for query in ["Atlantis", "", "XX"] {
        assert_eq!(e.resolve_place(query).expect_err(query).kind(), "not_found");
    }
}

#[test]
fn ambiguous_title_lists_ids() {
    let e = engine();
    let mut mine = e.cartridge_get("at-vienna").expect("vienna");
    mine.id = "my-vienna".to_string();
    e.cartridge_upsert(&mine).expect("mine");
    let err = e.resolve_place("Vienna").expect_err("two Viennas");
    assert_eq!(err.kind(), "invalid");
    let text = err.to_string();
    assert!(
        text.contains("at-vienna") && text.contains("my-vienna"),
        "{text}"
    );
}

#[test]
fn builtin_cities_are_inside_their_bbox() {
    for c in builtin_cartridges() {
        if c.kind != CartridgeKind::City {
            continue;
        }
        let bbox = c.bbox.clone().expect("city has a bbox");
        for w in &c.waypoints {
            assert!(bbox.contains(w.lat, w.lon), "{} {} outside", c.id, w.id);
        }
    }
}

#[test]
fn every_country_has_an_edition_with_its_cities() {
    let e = engine();
    let codes: Vec<String> = e
        .list_countries()
        .into_iter()
        .map(|c| c.country_code)
        .collect();
    for code in ["AT", "FR", "GB", "IT", "JP"] {
        assert!(
            codes.contains(&code.to_string()),
            "{code} missing in {codes:?}"
        );
    }
    let at = e.get_country("AT").expect("AT");
    let ids: Vec<String> = at
        .curated_routes
        .iter()
        .flat_map(|r| r.waypoints.iter().map(|w| w.id.clone()))
        .collect();
    assert!(ids.contains(&"at_stephansdom".to_string()));
    let szg = e.cartridge_get("at-salzburg").expect("salzburg").waypoints;
    assert!(
        szg.iter().all(|w| ids.contains(&w.id)),
        "Salzburg stops missing"
    );
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), ids.len(), "a stop appears twice");
}

#[test]
fn italy_and_venice_can_be_planned_now() {
    let e = engine();
    for place in ["IT", "it-venice", "London", "jp-tokyo"] {
        let plan = e.plan_itinerary(place, 3).expect(place);
        assert!(!plan.days.is_empty(), "{place}");
    }
    assert!(e.plan_optimized_route("Paris").is_ok());
    assert_eq!(
        e.get_country("Atlantis").expect_err("none").kind(),
        "not_found"
    );
}

/// The content floor from the plan: 10 sights in at least 4 zones, 8 places
/// to eat, an airport link and a phrasebook, every pin inside the city box
/// and every place to eat with a source. Cities not yet at the floor are
/// listed in `SHORT` so the gap stays visible instead of silently passing.
#[test]
fn trip_cities_meet_the_content_floor() {
    const AT_FLOOR: [&str; 2] = ["de-berlin", "cn-shenzhen"];
    const SHORT: [&str; 4] = ["jp-tokyo", "jp-kyoto", "gb-london", "fr-paris"];
    let engine = engine();
    for id in AT_FLOOR {
        let r = engine.cartridge_resolve(id).expect(id);
        let c = &r.cartridge;
        let bbox = c.bbox.clone().expect("bbox");
        assert!(
            c.waypoints.len() >= 10,
            "{id}: {} sights",
            c.waypoints.len()
        );
        let mut zones: Vec<&str> = c.waypoints.iter().map(|w| w.region.as_str()).collect();
        zones.sort_unstable();
        zones.dedup();
        assert!(zones.len() >= 4, "{id}: sights in {zones:?}");
        for z in &zones {
            assert!(
                c.zones.iter().any(|zone| zone.id == *z),
                "{id}: zone {z} not declared"
            );
        }
        for w in &c.waypoints {
            assert!(
                bbox.contains(w.lat, w.lon),
                "{id}: {} outside the box",
                w.id
            );
            assert!(
                !w.historic_narrative.is_empty() && !w.visitor_info.is_empty(),
                "{id}: {} text",
                w.id
            );
        }
        let eat: Vec<_> = c
            .spots
            .iter()
            .filter(|s| {
                matches!(
                    s.category,
                    SpotCategory::Restaurant
                        | SpotCategory::Cafe
                        | SpotCategory::Market
                        | SpotCategory::Bacaro
                        | SpotCategory::Pasticceria
                )
            })
            .collect();
        assert!(eat.len() >= 8, "{id}: {} places to eat", eat.len());
        for s in &eat {
            let (lat, lon) = (s.lat.expect("lat"), s.lon.expect("lon"));
            assert!(bbox.contains(lat, lon), "{id}: {} outside the box", s.id);
            assert!(
                !s.source_urls.is_empty() && s.verified_at.is_some(),
                "{id}: {} unsourced",
                s.id
            );
        }
        assert!(!c.transit.airport_links.is_empty(), "{id}: no airport link");
        assert!(
            r.effective_phrases.len() >= 5,
            "{id}: {} phrases",
            r.effective_phrases.len()
        );
    }
    for id in SHORT {
        let c = engine.cartridge_get(id).expect(id);
        assert!(
            c.waypoints.len() < 10 || c.spots.len() < 8,
            "{id} now meets the floor: move it to AT_FLOOR"
        );
    }
}

#[test]
fn berlin_and_shenzhen_resolve_and_plan() {
    let engine = engine();
    assert_eq!(
        engine.resolve_place("Germany").expect("de").cartridge.id,
        "de"
    );
    assert_eq!(
        engine
            .resolve_place("Deutschland")
            .expect("alias")
            .cartridge
            .id,
        "de"
    );
    assert_eq!(engine.resolve_place("CN").expect("cn").cartridge.id, "cn");
    assert_eq!(
        engine.resolve_place("Shenzhen").expect("sz").cartridge.id,
        "cn-shenzhen"
    );
    let berlin = engine.plan_itinerary("Berlin", 3).expect("berlin plan");
    assert_eq!(berlin.days.len(), 3);
    let sz = engine
        .plan_itinerary("cn-shenzhen", 2)
        .expect("shenzhen plan");
    assert_eq!(sz.days.len(), 2);
    let views = engine.city_views().expect("views");
    for id in ["de-berlin", "cn-shenzhen"] {
        let v = views.iter().find(|v| v.id == id).expect(id);
        assert!(v.places.len() >= 18, "{id}: {} pins", v.places.len());
    }
}
