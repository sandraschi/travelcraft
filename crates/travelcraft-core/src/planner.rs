//! Ordering stops so that the way between them gets shorter.

use travelcraft_baedeker::ChronoWaypoint;

/// What the route figures rest on. Shown wherever they are.
pub const ROUTE_ASSUMPTIONS: &str =
    "Straight-line distances. Hours assume 110 km/h, CO2 assumes 0.038 kg per km by rail.";

/// Straight-line distance in kilometres.
pub fn distance_km(a: &ChronoWaypoint, b: &ChronoWaypoint) -> f64 {
    let (lat_a, lat_b) = (a.lat.to_radians(), b.lat.to_radians());
    let dlat = lat_b - lat_a;
    let dlon = (b.lon - a.lon).to_radians();
    let h = (dlat / 2.0).sin().powi(2) + lat_a.cos() * lat_b.cos() * (dlon / 2.0).sin().powi(2);
    2.0 * 6371.0088 * h.clamp(0.0, 1.0).sqrt().asin()
}

/// Length of the open path that visits `stops` in `order`.
pub fn path_km(stops: &[ChronoWaypoint], order: &[usize]) -> f64 {
    order
        .windows(2)
        .filter_map(|leg| {
            Some(distance_km(
                stops.get(*leg.first()?)?,
                stops.get(*leg.get(1)?)?,
            ))
        })
        .sum()
}

/// A short open path through all stops, starting at the first one.
///
/// Improves both the given order and a nearest-neighbour order with 2-opt and returns the
/// shorter, so the result is never longer than the order it was given. Good, not proven optimal.
pub fn order_stops(stops: &[ChronoWaypoint]) -> Vec<usize> {
    let given: Vec<usize> = (0..stops.len()).collect();
    if stops.len() < 3 {
        return given;
    }
    let a = two_opt(stops, given);
    let b = two_opt(stops, nearest_neighbour(stops));
    if path_km(stops, &b) < path_km(stops, &a) {
        b
    } else {
        a
    }
}

fn nearest_neighbour(stops: &[ChronoWaypoint]) -> Vec<usize> {
    let mut order = vec![0];
    let mut left: Vec<usize> = (1..stops.len()).collect();
    let mut here = 0;
    while !left.is_empty() {
        let next = left
            .iter()
            .enumerate()
            .map(|(at, &i)| (at, distance_km(&stops[here], &stops[i])))
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .map_or(0, |(at, _)| at);
        here = left.remove(next);
        order.push(here);
    }
    order
}

/// Reverses stretches of the path while that makes it shorter. The first stop never moves.
fn two_opt(stops: &[ChronoWaypoint], mut order: Vec<usize>) -> Vec<usize> {
    let leg = |a: usize, b: usize| distance_km(&stops[a], &stops[b]);
    loop {
        let mut improved = false;
        for i in 1..order.len() {
            for j in i + 1..order.len() {
                let (before, first, last) = (order[i - 1], order[i], order[j]);
                let mut gain = leg(before, first) - leg(before, last);
                if let Some(&after) = order.get(j + 1) {
                    gain += leg(last, after) - leg(first, after);
                }
                if gain > 1e-9 {
                    order[i..=j].reverse();
                    improved = true;
                }
            }
        }
        if !improved {
            return order;
        }
    }
}
