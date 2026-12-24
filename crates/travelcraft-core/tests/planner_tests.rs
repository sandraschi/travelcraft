#![allow(clippy::unwrap_used, clippy::expect_used)]

use travelcraft_core::cartridges::CartridgeFilter;
use travelcraft_core::planner::{order_stops, path_km};
use travelcraft_core::TravelCraftEngine;

#[test]
fn route_is_never_longer_than_curated_and_keeps_every_stop() {
    let engine = TravelCraftEngine::new_in_memory().expect("engine");
    engine.cartridge_seed_all().expect("seed");
    let all = engine
        .cartridge_list(&CartridgeFilter::default())
        .expect("list");
    assert!(all.len() >= 10);
    for summary in all {
        let stops = engine.cartridge_get(&summary.id).expect("get").waypoints;
        let given: Vec<usize> = (0..stops.len()).collect();
        let order = order_stops(&stops);
        assert_eq!(order.first(), given.first(), "{}", summary.id);
        let mut sorted = order.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, given, "{}", summary.id);
        assert!(
            path_km(&stops, &order) <= path_km(&stops, &given) + 1e-6,
            "{}",
            summary.id
        );
    }
}

#[test]
fn japan_gets_a_really_shorter_route() {
    let engine = TravelCraftEngine::new_in_memory().expect("engine");
    let plan = engine.plan_optimized_route("JP").expect("plan");
    assert_eq!(plan.waypoints[0].id, "jp_nihonbashi");
    assert!(
        plan.total_distance_km < plan.curated_distance_km,
        "{} vs {}",
        plan.total_distance_km,
        plan.curated_distance_km
    );
    assert!(plan.assumptions.contains("Straight-line"));
}

#[test]
fn no_stops_and_one_stop_are_fine() {
    let engine = TravelCraftEngine::new_in_memory().expect("engine");
    let one = engine.plan_optimized_route("AT").expect("plan").waypoints[..1].to_vec();
    assert!(order_stops(&[]).is_empty());
    assert_eq!(order_stops(&one), vec![0]);
}

#[test]
fn geographic_itinerary_never_mixes_distant_stops_on_same_day() {
    use travelcraft_core::planner::{distance_km, MAX_DAY_CLUSTER_KM};

    let engine = TravelCraftEngine::new_in_memory().expect("engine");
    for code in ["AT", "JP"] {
        let edition = engine.get_country(code).expect("edition");
        let all: Vec<_> = edition
            .curated_routes
            .iter()
            .flat_map(|r| r.waypoints.iter())
            .collect();
        for days in [1u32, 2, 3, 5, 7, 14] {
            let itin = engine.plan_itinerary(code, days).expect("itinerary");
            assert_eq!(itin.source, "computed");
            for day in &itin.days {
                let stops: Vec<_> = day
                    .waypoint_ids
                    .iter()
                    .filter_map(|id| all.iter().find(|w| &w.id == id).copied())
                    .collect();
                for (i, a) in stops.iter().enumerate() {
                    for b in stops.iter().skip(i + 1) {
                        assert!(
                            distance_km(a, b) <= MAX_DAY_CLUSTER_KM + 1e-6,
                            "{code} {days}d day {} mixed {} and {} ({:.1} km)",
                            day.day,
                            a.id,
                            b.id,
                            distance_km(a, b)
                        );
                    }
                }
                if stops.len() >= 2 {
                    assert_eq!(day.legs.len(), stops.len() - 1);
                    for leg in &day.legs {
                        assert!(leg.duration_minutes >= 5);
                    }
                }
            }
        }
    }
}

#[test]
fn austria_14_days_reports_coverage_and_invalid_days_error() {
    let engine = TravelCraftEngine::new_in_memory().expect("engine");
    let itin = engine.plan_itinerary("AT", 14).expect("14d AT");
    assert_eq!(itin.total_days, 14);
    assert!(itin.days.len() < 14);
    assert!(itin.coverage_note.contains("of 14 days"));
    assert!(engine.plan_itinerary("AT", 0).is_err());
    assert!(engine.plan_itinerary("AT", 500).is_err());
}

#[test]
fn google_routes_enrichment_upgrades_legs_in_memory() {
    use travelcraft_baedeker::ChronoWaypoint;
    use travelcraft_core::planner::{enrich_itinerary_live_times, RoutesTransport};
    use travelcraft_core::TravelCraftError;

    struct FakeRoutes;
    impl RoutesTransport for FakeRoutes {
        fn compute_leg(
            &self,
            _a: &ChronoWaypoint,
            _b: &ChronoWaypoint,
            prefer_walk: bool,
            _api_key: &str,
        ) -> Result<Option<(f64, u32, String)>, TravelCraftError> {
            let mode = if prefer_walk { "walk" } else { "transit" };
            Ok(Some((1.8, 14, mode.to_string())))
        }
    }

    let engine = TravelCraftEngine::new_in_memory().expect("engine");
    let ed = engine.get_country("AT").expect("AT");
    let itin = engine.plan_itinerary("AT", 3).expect("3d AT");
    let (enriched, count) =
        enrich_itinerary_live_times(&itin, &ed, "fake-key", &FakeRoutes).expect("enrich");
    assert!(count >= 1);
    let any_live = enriched
        .days
        .iter()
        .flat_map(|d| d.legs.iter())
        .any(|l| l.source == "google_routes" && l.duration_minutes == 14);
    assert!(any_live);
}
