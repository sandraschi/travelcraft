//! Offline GTFS feed parsing (via `giscraft_core::transit`) and map-ready
//! transit overlay structures (stops, colored route polylines, and instant
//! offline next-departure lookups) for TravelCraft's Street Map.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use giscraft_core::transit::{feed_timezone, hhmm, now_in, read_feed};
use gtfs_structures::RouteType;
use serde::{Deserialize, Serialize};

use crate::{data_dir, TravelCraftError};

const MAX_LINES: usize = 140;
const MAX_POINTS_PER_LINE: usize = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TransitMode {
    Subway,
    Tram,
    Rail,
    Bus,
    Ferry,
    Other,
}

impl TransitMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Subway => "Metro/Subway",
            Self::Tram => "Tram",
            Self::Rail => "Rail/S-Bahn",
            Self::Bus => "Bus",
            Self::Ferry => "Ferry",
            Self::Other => "Transit",
        }
    }

    pub fn default_rgb(self) -> [u8; 3] {
        match self {
            Self::Subway => [38, 118, 224],
            Self::Tram => [218, 92, 34],
            Self::Rail => [34, 148, 86],
            Self::Bus => [26, 146, 168],
            Self::Ferry => [44, 158, 198],
            Self::Other => [120, 128, 144],
        }
    }

    fn priority(self) -> u8 {
        match self {
            Self::Subway => 5,
            Self::Rail => 4,
            Self::Tram => 3,
            Self::Ferry => 2,
            Self::Bus => 1,
            Self::Other => 0,
        }
    }

    fn from_route_type(rt: RouteType) -> Self {
        match rt {
            RouteType::Subway => Self::Subway,
            RouteType::Tramway => Self::Tram,
            RouteType::Rail => Self::Rail,
            RouteType::Bus => Self::Bus,
            RouteType::Ferry => Self::Ferry,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransitStop {
    pub id: String,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
    pub route_names: Vec<String>,
    pub mode: TransitMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransitLine {
    pub route_id: String,
    pub short_name: String,
    pub long_name: String,
    pub mode: TransitMode,
    pub color_rgb: [u8; 3],
    /// `(lat, lon)` polyline vertices.
    pub points: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawDeparture {
    pub route_name: String,
    pub headsign: String,
    pub dep_secs: u32,
    pub mode: TransitMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduledDeparture {
    pub route_name: String,
    pub headsign: String,
    pub departure_hhmm: String,
    pub minutes_away: i32,
    pub mode: TransitMode,
}

#[derive(Debug, Clone)]
pub struct TransitOverlay {
    pub feed_label: String,
    pub timezone: String,
    pub stops: Vec<TransitStop>,
    pub lines: Vec<TransitLine>,
    departures_by_stop: HashMap<String, Vec<RawDeparture>>,
}

impl TransitOverlay {
    /// Current local seconds-since-midnight in the feed's timezone (or UTC fallback).
    pub fn current_local_secs(&self) -> u32 {
        now_in(&self.timezone)
            .map(|(_, secs)| secs)
            .unwrap_or_else(|_| {
                let now = chrono::Utc::now();
                use chrono::Timelike;
                now.hour() * 3600 + now.minute() * 60 + now.second()
            })
    }

    /// Return up to `limit` upcoming offline scheduled departures for `stop_id`
    /// starting at `now_secs` (wrapping cleanly past midnight).
    pub fn next_departures(
        &self,
        stop_id: &str,
        now_secs: u32,
        limit: usize,
    ) -> Vec<ScheduledDeparture> {
        let Some(all) = self.departures_by_stop.get(stop_id) else {
            return Vec::new();
        };
        if all.is_empty() || limit == 0 {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(limit);
        let mut seen = BTreeSet::new();

        // First pass: departures >= now_secs today
        for d in all.iter().filter(|d| d.dep_secs >= now_secs) {
            let key = (&d.route_name, &d.headsign, d.dep_secs / 60);
            if !seen.insert(key) {
                continue;
            }
            let mins = ((d.dep_secs - now_secs) / 60) as i32;
            out.push(ScheduledDeparture {
                route_name: d.route_name.clone(),
                headsign: d.headsign.clone(),
                departure_hhmm: hhmm(d.dep_secs),
                minutes_away: mins,
                mode: d.mode,
            });
            if out.len() >= limit {
                return out;
            }
        }
        // Second pass: wrap around to early next morning
        for d in all.iter().filter(|d| d.dep_secs < now_secs) {
            let key = (&d.route_name, &d.headsign, d.dep_secs / 60);
            if !seen.insert(key) {
                continue;
            }
            let mins = (((86_400 + d.dep_secs) - now_secs) / 60) as i32;
            out.push(ScheduledDeparture {
                route_name: d.route_name.clone(),
                headsign: d.headsign.clone(),
                departure_hhmm: hhmm(d.dep_secs),
                minutes_away: mins,
                mode: d.mode,
            });
            if out.len() >= limit {
                break;
            }
        }
        out
    }
}

/// Directory where users can drop local GTFS `.zip` feeds or unzipped GTFS folders
/// for one-click loading on TravelCraft's Street Map.
pub fn gtfs_feeds_dir() -> PathBuf {
    data_dir().join("gtfs")
}

/// Scan `<data_dir>/gtfs` for `.zip` files and unzipped GTFS directories (`stops.txt`).
pub fn discover_local_gtfs_feeds() -> Vec<PathBuf> {
    let dir = gtfs_feeds_dir();
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut feeds = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_file() {
            if p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("zip"))
            {
                feeds.push(p);
            }
        } else if p.is_dir() && p.join("stops.txt").exists() {
            feeds.push(p);
        }
    }
    feeds.sort();
    feeds
}

/// Load any local GTFS `.zip` file or directory via `giscraft_core::transit::read_feed`
/// and build a map-ready `TransitOverlay` with stops, route polylines, and departures.
pub fn load_gtfs_overlay(path: &Path) -> Result<TransitOverlay, TravelCraftError> {
    if !path.exists() {
        return Err(TravelCraftError::NotFound(format!(
            "GTFS feed not found: {}",
            path.display()
        )));
    }
    let gtfs = read_feed(path)
        .map_err(|e| TravelCraftError::Protocol(format!("GTFS load failed: {e}")))?;
    let timezone = feed_timezone(&gtfs);
    let feed_label = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("gtfs")
        .to_string();

    let mut stop_routes: HashMap<String, BTreeSet<String>> = HashMap::new();
    let mut stop_mode: HashMap<String, TransitMode> = HashMap::new();
    let mut departures_by_stop: HashMap<String, Vec<RawDeparture>> = HashMap::new();

    // Pick one representative shape (or longest stop sequence) per route.
    let mut route_shape: HashMap<String, String> = HashMap::new();
    let mut route_fallback_pts: HashMap<String, Vec<(f64, f64)>> = HashMap::new();

    for trip in gtfs.trips.values() {
        let Some(route) = gtfs.routes.get(&trip.route_id) else {
            continue;
        };
        let mode = TransitMode::from_route_type(route.route_type);
        let short_name = route
            .short_name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .or(route.long_name.as_deref())
            .unwrap_or(&route.id)
            .to_string();
        let headsign = trip
            .trip_headsign
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .or(route.long_name.as_deref())
            .unwrap_or(&short_name)
            .to_string();

        if let Some(ref sid) = trip.shape_id {
            if !sid.is_empty() && gtfs.shapes.contains_key(sid) {
                route_shape
                    .entry(route.id.clone())
                    .or_insert_with(|| sid.clone());
            }
        }

        let mut trip_pts = Vec::new();
        for st in &trip.stop_times {
            let sid = &st.stop.id;
            stop_routes
                .entry(sid.clone())
                .or_default()
                .insert(short_name.clone());
            stop_mode
                .entry(sid.clone())
                .and_modify(|m| {
                    if mode.priority() > m.priority() {
                        *m = mode;
                    }
                })
                .or_insert(mode);
            if let Some(dep) = st.departure_time.or(st.arrival_time) {
                departures_by_stop
                    .entry(sid.clone())
                    .or_default()
                    .push(RawDeparture {
                        route_name: short_name.clone(),
                        headsign: headsign.clone(),
                        dep_secs: dep,
                        mode,
                    });
            }
            if let (Some(lat), Some(lon)) = (st.stop.latitude, st.stop.longitude) {
                trip_pts.push((lat, lon));
            }
        }
        if trip_pts.len() >= 2 && !route_shape.contains_key(&route.id) {
            let entry = route_fallback_pts.entry(route.id.clone()).or_default();
            if trip_pts.len() > entry.len() {
                *entry = trip_pts;
            }
        }
    }

    for deps in departures_by_stop.values_mut() {
        deps.sort_by_key(|d| d.dep_secs);
    }

    // Build stops list
    let mut stops = Vec::with_capacity(gtfs.stops.len());
    for stop in gtfs.stops.values() {
        let (Some(lat), Some(lon)) = (stop.latitude, stop.longitude) else {
            continue;
        };
        if !lat.is_finite() || !lon.is_finite() || (lat == 0.0 && lon == 0.0) {
            continue;
        }
        let routes: Vec<String> = stop_routes
            .get(&stop.id)
            .map(|set| set.iter().take(8).cloned().collect())
            .unwrap_or_default();
        let mode = stop_mode
            .get(&stop.id)
            .copied()
            .unwrap_or(TransitMode::Other);
        stops.push(TransitStop {
            id: stop.id.clone(),
            name: stop
                .name
                .clone()
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| stop.id.clone()),
            lat,
            lon,
            route_names: routes,
            mode,
        });
    }
    stops.sort_by(|a, b| a.name.cmp(&b.name));

    // Build route polylines (prefer high-priority modes: Subway/Rail/Tram first)
    let mut routes_sorted: Vec<_> = gtfs.routes.values().collect();
    routes_sorted.sort_by(|a, b| {
        let pa = TransitMode::from_route_type(a.route_type).priority();
        let pb = TransitMode::from_route_type(b.route_type).priority();
        pb.cmp(&pa).then_with(|| a.id.cmp(&b.id))
    });

    let mut lines = Vec::new();
    for route in routes_sorted.into_iter().take(MAX_LINES) {
        let mode = TransitMode::from_route_type(route.route_type);
        let raw_pts: Vec<(f64, f64)> = route_shape
            .get(&route.id)
            .and_then(|sid| gtfs.shapes.get(sid))
            .map(|pts| pts.iter().map(|p| (p.latitude, p.longitude)).collect())
            .or_else(|| route_fallback_pts.remove(&route.id))
            .unwrap_or_default();
        if raw_pts.len() < 2 {
            continue;
        }
        let points = decimate_polyline(&raw_pts, MAX_POINTS_PER_LINE);
        let color_rgb = route
            .color
            .as_ref()
            .map(|c| [c.r, c.g, c.b])
            .unwrap_or_else(|| mode.default_rgb());
        lines.push(TransitLine {
            route_id: route.id.clone(),
            short_name: route.short_name.clone().unwrap_or_else(|| route.id.clone()),
            long_name: route.long_name.clone().unwrap_or_default(),
            mode,
            color_rgb,
            points,
        });
    }

    Ok(TransitOverlay {
        feed_label,
        timezone,
        stops,
        lines,
        departures_by_stop,
    })
}

fn decimate_polyline(pts: &[(f64, f64)], max_pts: usize) -> Vec<(f64, f64)> {
    if pts.len() <= max_pts || max_pts < 2 {
        return pts.to_vec();
    }
    let step = (pts.len() - 1) as f64 / (max_pts - 1) as f64;
    let mut out = Vec::with_capacity(max_pts);
    for i in 0..max_pts {
        let idx = ((i as f64) * step).round() as usize;
        out.push(pts[idx.min(pts.len() - 1)]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_gtfs_directory_via_giscraft_and_computes_next_departures() {
        let tmp =
            std::env::temp_dir().join(format!("travelcraft-gtfs-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        assert!(std::fs::create_dir_all(&tmp).is_ok());

        let files = [
            (
                "agency.txt",
                "agency_id,agency_name,agency_url,agency_timezone\nWL,Wiener Linien,https://wienerlinien.at,Europe/Vienna\n",
            ),
            (
                "stops.txt",
                "stop_id,stop_name,stop_lat,stop_lon\nS1,Stephansplatz,48.2082,16.3738\nS2,Karlsplatz,48.2003,16.3690\n",
            ),
            (
                "routes.txt",
                "route_id,agency_id,route_short_name,route_long_name,route_type,route_color\nR1,WL,U1,Oberlaa - Leopoldau,1,E20A16\n",
            ),
            (
                "calendar.txt",
                "service_id,monday,tuesday,wednesday,thursday,friday,saturday,sunday,start_date,end_date\nSVC1,1,1,1,1,1,1,1,20260101,20271231\n",
            ),
            (
                "trips.txt",
                "route_id,service_id,trip_id,trip_headsign\nR1,SVC1,T1,Leopoldau\nR1,SVC1,T2,Leopoldau\n",
            ),
            (
                "stop_times.txt",
                "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
                 T1,08:10:00,08:10:00,S1,1\n\
                 T1,08:13:00,08:13:00,S2,2\n\
                 T2,08:25:00,08:25:00,S1,1\n\
                 T2,08:28:00,08:28:00,S2,2\n",
            ),
        ];
        for (name, body) in files {
            assert!(std::fs::write(tmp.join(name), body).is_ok());
        }

        let overlay = load_gtfs_overlay(&tmp);
        let _ = std::fs::remove_dir_all(&tmp);
        assert!(overlay.is_ok(), "GTFS load failed: {:?}", overlay.err());
        if let Ok(ov) = overlay {
            assert_eq!(ov.timezone, "Europe/Vienna");
            assert_eq!(ov.stops.len(), 2);
            assert_eq!(ov.lines.len(), 1);
            assert_eq!(ov.lines[0].short_name, "U1");
            assert_eq!(ov.lines[0].color_rgb, [0xE2, 0x0A, 0x16]);
            assert_eq!(ov.lines[0].points.len(), 2);

            let deps = ov.next_departures("S1", 8 * 3600 + 5 * 60, 5);
            assert_eq!(deps.len(), 2);
            assert_eq!(deps[0].departure_hhmm, "08:10");
            assert_eq!(deps[0].minutes_away, 5);
            assert_eq!(deps[1].departure_hhmm, "08:25");
            assert_eq!(deps[1].minutes_away, 20);
        }
    }
}
