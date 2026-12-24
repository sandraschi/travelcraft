//! Ordering stops so that the way between them gets shorter, and clustering
//! waypoints geographically into realistic day-by-day itineraries with leg
//! travel-time estimates.

use travelcraft_baedeker::{
    ChronoWaypoint, CountryEdition, ItineraryDay, ItineraryLeg, StayItinerary, JAPAN_PRACTICAL,
    VIENNA_PRACTICAL,
};

use crate::TravelCraftError;

/// What the route figures rest on. Shown wherever they are.
pub const ROUTE_ASSUMPTIONS: &str =
    "Straight-line distances. Hours assume 110 km/h, CO2 assumes 0.038 kg per km by rail.";

/// Maximum pairwise distance (km) allowed between any two stops scheduled on the same day.
pub const MAX_DAY_CLUSTER_KM: f64 = 25.0;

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

/// Mode-aware offline travel time and distance estimate between two waypoints.
/// Applies a 1.25x street/rail detour factor over straight-line distance.
pub fn estimate_leg(a: &ChronoWaypoint, b: &ChronoWaypoint) -> ItineraryLeg {
    let straight_km = distance_km(a, b);
    let routed_km = (straight_km * 1.25 * 10.0).round() / 10.0;
    let (mode, mins) = if routed_km < 2.5 {
        let m = ((routed_km / 4.5) * 60.0).round() as u32;
        ("walk", m.max(5))
    } else if routed_km < 20.0 {
        let m = ((routed_km / 20.0) * 60.0).round() as u32 + 8;
        ("transit", m)
    } else {
        let m = ((routed_km / 90.0) * 60.0).round() as u32 + 20;
        ("rail", m)
    };
    ItineraryLeg {
        from_id: a.id.clone(),
        from_name: a.name.clone(),
        to_id: b.id.clone(),
        to_name: b.name.clone(),
        distance_km: routed_km,
        duration_minutes: mins,
        mode: mode.to_string(),
        source: "offline_estimate".to_string(),
    }
}

/// Format duration in minutes as human-readable text (e.g. `18 min` or `2h 15m`).
pub fn format_duration_minutes(mins: u32) -> String {
    if mins < 60 {
        format!("{mins} min")
    } else {
        let h = mins / 60;
        let m = mins % 60;
        if m == 0 {
            format!("{h}h")
        } else {
            format!("{h}h {m}m")
        }
    }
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

/// Complete-linkage geographic clustering: no two stops in the same cluster are
/// more than `max_km` apart.
fn cluster_by_geography(stops: &[ChronoWaypoint], max_km: f64) -> Vec<Vec<usize>> {
    let mut clusters: Vec<Vec<usize>> = Vec::new();
    for (idx, stop) in stops.iter().enumerate() {
        let mut best_cluster: Option<(usize, f64)> = None;
        for (c_idx, members) in clusters.iter().enumerate() {
            let max_dist = members
                .iter()
                .filter_map(|&m| stops.get(m))
                .map(|m| distance_km(stop, m))
                .fold(0.0_f64, f64::max);
            if max_dist <= max_km {
                match best_cluster {
                    Some((_, best_d)) if max_dist >= best_d => {}
                    _ => best_cluster = Some((c_idx, max_dist)),
                }
            }
        }
        if let Some((c_idx, _)) = best_cluster {
            if let Some(c) = clusters.get_mut(c_idx) {
                c.push(idx);
            }
        } else {
            clusters.push(vec![idx]);
        }
    }
    clusters
}

fn cluster_centroid(stops: &[ChronoWaypoint], members: &[usize]) -> (f64, f64) {
    let mut lat = 0.0;
    let mut lon = 0.0;
    let mut count = 0.0;
    for &m in members {
        if let Some(s) = stops.get(m) {
            lat += s.lat;
            lon += s.lon;
            count += 1.0;
        }
    }
    if count > 0.0 {
        (lat / count, lon / count)
    } else {
        (0.0, 0.0)
    }
}

fn centroid_dist_km(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (lat_a, lat_b) = (a.0.to_radians(), b.0.to_radians());
    let dlat = lat_b - lat_a;
    let dlon = (b.1 - a.1).to_radians();
    let h = (dlat / 2.0).sin().powi(2) + lat_a.cos() * lat_b.cos() * (dlon / 2.0).sin().powi(2);
    2.0 * 6371.0088 * h.clamp(0.0, 1.0).sqrt().asin()
}

/// Build a geographically coherent day-by-day itinerary with leg-by-leg travel
/// estimates, inter-day transfers, and honest coverage reporting.
pub fn plan_geographic_itinerary(
    edition: &CountryEdition,
    days: u32,
) -> Result<StayItinerary, TravelCraftError> {
    if !(1..=14).contains(&days) {
        return Err(TravelCraftError::Invalid(format!(
            "days must be between 1 and 14 (got {days})"
        )));
    }
    let stops: Vec<ChronoWaypoint> = edition
        .curated_routes
        .iter()
        .flat_map(|r| r.waypoints.clone())
        .collect();
    if stops.is_empty() {
        return Err(TravelCraftError::Invalid(format!(
            "{} has no places to plan yet",
            edition.title
        )));
    }

    let clusters = cluster_by_geography(&stops, MAX_DAY_CLUSTER_KM);
    let centroids: Vec<(f64, f64)> = clusters
        .iter()
        .map(|m| cluster_centroid(&stops, m))
        .collect();

    // Main cluster: largest stop count, ties broken by earliest first stop.
    let main_idx = clusters
        .iter()
        .enumerate()
        .max_by(|(i_a, a), (i_b, b)| a.len().cmp(&b.len()).then_with(|| i_b.cmp(i_a)))
        .map_or(0, |(i, _)| i);
    let main_c = centroids.get(main_idx).copied().unwrap_or((0.0, 0.0));

    // Rank clusters: main first, then by size desc, then proximity to main.
    let mut ranked: Vec<usize> = (0..clusters.len()).collect();
    ranked.sort_by(|&a, &b| {
        if a == main_idx {
            return std::cmp::Ordering::Less;
        }
        if b == main_idx {
            return std::cmp::Ordering::Greater;
        }
        let la = clusters.get(a).map_or(0, Vec::len);
        let lb = clusters.get(b).map_or(0, Vec::len);
        let da = centroid_dist_km(main_c, centroids.get(a).copied().unwrap_or(main_c));
        let db = centroid_dist_km(main_c, centroids.get(b).copied().unwrap_or(main_c));
        lb.cmp(&la).then_with(|| da.total_cmp(&db))
    });

    let capacity: usize = if days == 1 { 3 } else { 4 };
    let mut days_left = days as usize;
    let mut selected_clusters: Vec<(usize, Vec<usize>, usize)> = Vec::new(); // (cluster_idx, member_indices, allocated_days)
    let mut left_out: Vec<String> = Vec::new();

    for c_idx in ranked {
        let Some(members) = clusters.get(c_idx) else {
            continue;
        };
        if days_left == 0 {
            for &m in members {
                if let Some(s) = stops.get(m) {
                    left_out.push(s.id.clone());
                }
            }
            continue;
        }
        let needed = members.len().div_ceil(capacity).max(1);
        if needed <= days_left {
            days_left -= needed;
            selected_clusters.push((c_idx, members.clone(), needed));
        } else {
            let take_n = (days_left * capacity).min(members.len());
            let taken = members.get(..take_n).unwrap_or_default().to_vec();
            for &m in members.get(take_n..).unwrap_or_default() {
                if let Some(s) = stops.get(m) {
                    left_out.push(s.id.clone());
                }
            }
            selected_clusters.push((c_idx, taken, days_left));
            days_left = 0;
        }
    }

    // Distribute spare days to clusters that have multiple stops (up to ceil(n/2) days).
    while days_left > 0 {
        let candidate = selected_clusters
            .iter()
            .enumerate()
            .filter(|(_, (_, mems, d))| {
                let max_d = mems.len().div_ceil(2).max(1);
                *d < max_d
            })
            .max_by(|(_, (_, m_a, d_a)), (_, (_, m_b, d_b))| {
                let ratio_a = (m_a.len() as f64) / (*d_a as f64);
                let ratio_b = (m_b.len() as f64) / (*d_b as f64);
                ratio_a.total_cmp(&ratio_b)
            })
            .map(|(i, _)| i);
        if let Some(i) = candidate {
            if let Some(entry) = selected_clusters.get_mut(i) {
                entry.2 += 1;
                days_left -= 1;
            }
        } else {
            break;
        }
    }

    // Order selected clusters: main first, then nearest unvisited cluster.
    let mut visit_order: Vec<(usize, Vec<usize>, usize)> = Vec::new();
    let mut remaining = selected_clusters;
    if !remaining.is_empty() {
        visit_order.push(remaining.remove(0));
    }
    while !remaining.is_empty() {
        let last_c = visit_order
            .last()
            .and_then(|(c_idx, _, _)| centroids.get(*c_idx).copied())
            .unwrap_or((0.0, 0.0));
        let next_pos = remaining
            .iter()
            .enumerate()
            .map(|(pos, (c_idx, _, _))| {
                let c = centroids.get(*c_idx).copied().unwrap_or(last_c);
                (pos, centroid_dist_km(last_c, c))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(0, |(pos, _)| pos);
        visit_order.push(remaining.remove(next_pos));
    }

    let mut out_days: Vec<ItineraryDay> = Vec::new();
    let mut prev_last_stop: Option<ChronoWaypoint> = None;
    let mut day_num: u32 = 1;

    for (_c_idx, mems, alloc_days) in visit_order {
        let sub_stops: Vec<ChronoWaypoint> =
            mems.iter().filter_map(|&m| stops.get(m).cloned()).collect();
        let ord = order_stops(&sub_stops);
        let ordered: Vec<ChronoWaypoint> = ord
            .into_iter()
            .filter_map(|i| sub_stops.get(i).cloned())
            .collect();

        let n = ordered.len();
        let d_count = alloc_days.min(n).max(1);
        let mut cursor = 0usize;
        for slice_i in 0..d_count {
            let rem_stops = n.saturating_sub(cursor);
            let rem_days = d_count.saturating_sub(slice_i);
            let take = rem_stops.div_ceil(rem_days).max(1);
            let day_stops = ordered.get(cursor..cursor + take).unwrap_or_default();
            cursor += take;
            if day_stops.is_empty() {
                continue;
            }

            let mut legs = Vec::new();
            let mut day_dist = 0.0;
            let mut day_mins = 0u32;
            for pair in day_stops.windows(2) {
                if let (Some(a), Some(b)) = (pair.first(), pair.get(1)) {
                    let leg = estimate_leg(a, b);
                    day_dist += leg.distance_km;
                    day_mins += leg.duration_minutes;
                    legs.push(leg);
                }
            }
            day_dist = (day_dist * 10.0).round() / 10.0;

            let (transfer_km, transfer_minutes, transfer_mode) =
                match (&prev_last_stop, day_stops.first()) {
                    (Some(prev), Some(first)) => {
                        let tleg = estimate_leg(prev, first);
                        (tleg.distance_km, tleg.duration_minutes, tleg.mode)
                    }
                    _ => (0.0, 0, String::new()),
                };

            let region = day_stops
                .first()
                .map(|w| w.region.as_str())
                .unwrap_or("Region");
            let first_name = day_stops.first().map(|w| w.name.as_str()).unwrap_or("Stop");
            let title = if day_stops.len() > 1 {
                format!(
                    "Day {day_num}: {region} ({first_name} + {} more)",
                    day_stops.len() - 1
                )
            } else {
                format!("Day {day_num}: {region} ({first_name})")
            };

            let mut notes = Vec::new();
            if transfer_km > 120.0 {
                notes.push(format!(
                    "Long transfer from previous day (~{transfer_km:.0} km, ~{} by {transfer_mode}): consider an overnight stay.",
                    format_duration_minutes(transfer_minutes)
                ));
            } else if transfer_km > 15.0 {
                notes.push(format!(
                    "Transfer from previous day: ~{transfer_km:.1} km (~{} by {transfer_mode}).",
                    format_duration_minutes(transfer_minutes)
                ));
            }
            if legs.is_empty() {
                notes.push("Single focus stop for an unhurried day.".to_string());
            } else {
                notes.push(format!(
                    "In-day travel: ~{day_dist:.1} km total (~{} across {} leg{}).",
                    format_duration_minutes(day_mins),
                    legs.len(),
                    if legs.len() == 1 { "" } else { "s" }
                ));
            }

            if let Some(last) = day_stops.last() {
                prev_last_stop = Some(last.clone());
            }

            out_days.push(ItineraryDay {
                day: day_num,
                title,
                waypoint_ids: day_stops.iter().map(|w| w.id.clone()).collect(),
                note: notes.join(" "),
                distance_km: day_dist,
                transfer_km,
                transfer_minutes,
                legs,
            });
            day_num += 1;
        }
    }

    let planned = out_days.len() as u32;
    let coverage_note = if planned < days {
        format!(
            "Enough places for {planned} of {days} days. Install city cartridges or add custom stops to extend."
        )
    } else {
        String::new()
    };

    let pace = match days {
        1 => "Blitz - single-zone highlights",
        2..=3 => "Compact - geographically clustered essentials",
        4..=7 => "Classic - regional bases + realistic transfers",
        _ => "Slow - deep exploration",
    };
    let practical = if edition.country_code == "JP" {
        JAPAN_PRACTICAL.to_string()
    } else {
        VIENNA_PRACTICAL.to_string()
    };

    Ok(StayItinerary {
        country_code: edition.country_code.clone(),
        total_days: days,
        pace_label: pace.to_string(),
        days: out_days,
        practical_tip: practical,
        source: "computed".to_string(),
        left_out,
        coverage_note,
    })
}

/// Transport for optional live door-to-door itinerary leg times (Google Routes API v2).
/// Responses are kept in memory only (never persisted to SQLite per Google Maps ToS).
pub trait RoutesTransport: Send + Sync {
    /// Returns `(distance_km, duration_minutes, mode_label)` for `a -> b`.
    fn compute_leg(
        &self,
        a: &ChronoWaypoint,
        b: &ChronoWaypoint,
        prefer_walk: bool,
        api_key: &str,
    ) -> Result<Option<(f64, u32, String)>, TravelCraftError>;
}

/// Live Google Routes API v2 transport (`directions/v2:computeRoutes`).
pub struct LiveGoogleRoutesTransport {
    client: reqwest::blocking::Client,
}

impl LiveGoogleRoutesTransport {
    pub fn new() -> Result<Self, TravelCraftError> {
        let client = reqwest::blocking::Client::builder()
            .user_agent("TravelCraft/0.3 (+https://github.com/sandraschi/travelcraft)")
            .timeout(std::time::Duration::from_secs(12))
            .build()
            .map_err(|e| TravelCraftError::Offline(format!("routes http client: {e}")))?;
        Ok(Self { client })
    }

    fn query_mode(
        &self,
        a: &ChronoWaypoint,
        b: &ChronoWaypoint,
        travel_mode: &str,
        api_key: &str,
    ) -> Result<Option<(f64, u32)>, TravelCraftError> {
        let body = serde_json::json!({
            "origin": { "location": { "latLng": { "latitude": a.lat, "longitude": a.lon } } },
            "destination": { "location": { "latLng": { "latitude": b.lat, "longitude": b.lon } } },
            "travelMode": travel_mode,
        });
        let resp = self
            .client
            .post("https://routes.googleapis.com/directions/v2:computeRoutes")
            .header("X-Goog-Api-Key", api_key)
            .header("X-Goog-FieldMask", "routes.distanceMeters,routes.duration")
            .json(&body)
            .send()
            .map_err(|_| TravelCraftError::Offline("Google Routes API unreachable".into()))?;
        if !resp.status().is_success() {
            return Ok(None);
        }
        let v: serde_json::Value = resp
            .json()
            .map_err(|e| TravelCraftError::Protocol(format!("routes json: {e}")))?;
        let Some(route) = v
            .get("routes")
            .and_then(|r| r.as_array())
            .and_then(|arr| arr.first())
        else {
            return Ok(None);
        };
        let dist_m = route
            .get("distanceMeters")
            .and_then(|d| d.as_f64())
            .unwrap_or(0.0);
        let dur_secs = route
            .get("duration")
            .and_then(|s| s.as_str())
            .and_then(|s| s.trim_end_matches('s').parse::<f64>().ok())
            .unwrap_or(0.0);
        if dur_secs <= 0.0 {
            return Ok(None);
        }
        let km = ((dist_m / 1000.0) * 10.0).round() / 10.0;
        let mins = (dur_secs / 60.0).round().max(1.0) as u32;
        Ok(Some((km, mins)))
    }
}

impl RoutesTransport for LiveGoogleRoutesTransport {
    fn compute_leg(
        &self,
        a: &ChronoWaypoint,
        b: &ChronoWaypoint,
        prefer_walk: bool,
        api_key: &str,
    ) -> Result<Option<(f64, u32, String)>, TravelCraftError> {
        if prefer_walk {
            if let Some((km, mins)) = self.query_mode(a, b, "WALK", api_key)? {
                return Ok(Some((km, mins, "walk".into())));
            }
        }
        if let Some((km, mins)) = self.query_mode(a, b, "TRANSIT", api_key)? {
            return Ok(Some((km, mins, "transit".into())));
        }
        if let Some((km, mins)) = self.query_mode(a, b, "DRIVE", api_key)? {
            return Ok(Some((km, mins, "drive".into())));
        }
        Ok(None)
    }
}

/// Upgrade an itinerary's legs in memory using live Google Routes API (walk / transit / drive).
pub fn enrich_itinerary_live_times(
    itin: &StayItinerary,
    edition: &CountryEdition,
    api_key: &str,
    transport: &dyn RoutesTransport,
) -> Result<(StayItinerary, usize), TravelCraftError> {
    let all_stops: Vec<&ChronoWaypoint> = edition
        .curated_routes
        .iter()
        .flat_map(|r| r.waypoints.iter())
        .collect();
    let mut out = itin.clone();
    let mut upgraded = 0usize;

    for day in &mut out.days {
        let mut day_dist = 0.0;
        let mut day_mins = 0u32;
        for leg in &mut day.legs {
            let a = all_stops.iter().find(|w| w.id == leg.from_id).copied();
            let b = all_stops.iter().find(|w| w.id == leg.to_id).copied();
            if let (Some(wa), Some(wb)) = (a, b) {
                let prefer_walk = distance_km(wa, wb) < 2.0;
                if let Ok(Some((km, mins, mode))) =
                    transport.compute_leg(wa, wb, prefer_walk, api_key)
                {
                    leg.distance_km = km;
                    leg.duration_minutes = mins;
                    leg.mode = mode;
                    leg.source = "google_routes".to_string();
                    upgraded += 1;
                }
            }
            day_dist += leg.distance_km;
            day_mins += leg.duration_minutes;
        }
        if !day.legs.is_empty() {
            day.distance_km = (day_dist * 10.0).round() / 10.0;
            day.note = format!(
                "In-day travel: ~{:.1} km total (~{} across {} leg{}).",
                day.distance_km,
                format_duration_minutes(day_mins),
                day.legs.len(),
                if day.legs.len() == 1 { "" } else { "s" }
            );
        }
    }
    Ok((out, upgraded))
}
