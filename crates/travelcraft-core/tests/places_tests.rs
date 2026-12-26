#![allow(clippy::unwrap_used, clippy::expect_used)]

use travelcraft_baedeker::builtins::builtin_cartridges;
use travelcraft_baedeker::cartridge::CartridgeKind;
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
