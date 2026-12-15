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
