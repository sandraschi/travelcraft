//! Offline GTFS feed parsing (via `giscraft_core::transit`), real point-to-point
//! transit routing (`TransitNet`), one-click open-data GTFS download, and live
//! `gtfs-mcp` stop overlays for TravelCraft's Street Map.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use giscraft_core::transit::{feed_timezone, hhmm, now_in, read_feed, Leg, TransitNet};
use gtfs_structures::RouteType;
use serde::{Deserialize, Serialize};

use crate::fleet::FleetBases;
use crate::{data_dir, TravelCraftError};

const MAX_LINES: usize = 140;
const MAX_POINTS_PER_LINE: usize = 120;

/// Verified open-data GTFS feed entry for one-click download into `<data_dir>/gtfs`.
#[derive(Debug, Clone, Copy)]
pub struct KnownGtfsFeed {
    pub city_id: &'static str,
    pub label: &'static str,
    pub filename: &'static str,
    pub url: &'static str,
}

/// Verified open-data GTFS feeds (sourced from fleet configs, never invented).
pub const KNOWN_GTFS_FEEDS: &[KnownGtfsFeed] = &[KnownGtfsFeed {
    city_id: "at-vienna",
    label: "Vienna (Wiener Linien OGD)",
    filename: "wiener-linien-gtfs.zip",
    url: "https://www.wienerlinien.at/ogd_realtime/doku/ogd/gtfs/gtfs.zip",
}];

pub fn known_feed_for_city(city_id: &str) -> Option<&'static KnownGtfsFeed> {
    KNOWN_GTFS_FEEDS
        .iter()
        .find(|f| f.city_id.eq_ignore_ascii_case(city_id))
}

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
pub struct PlannedLeg {
    pub is_walk: bool,
    pub label: String,
    pub detail: String,
    pub depart_hhmm: String,
    pub arrive_hhmm: String,
    pub color_rgb: [u8; 3],
    /// `(lat, lon)` polyline vertices for map rendering.
    pub points_lat_lon: Vec<(f64, f64)>,
}

#[derive(Debug, Clone)]
pub struct PlannedTransitTrip {
    pub from_label: String,
    pub to_label: String,
    pub depart_hhmm: String,
    pub arrive_hhmm: String,
    pub total_minutes: u32,
    pub legs: Vec<PlannedLeg>,
}

#[derive(Debug, Clone)]
pub struct VehicleSegment {
    pub route_name: String,
    pub headsign: String,
    pub mode: TransitMode,
    pub color_rgb: [u8; 3],
    pub from_name: String,
    pub to_name: String,
    pub from_lat: f64,
    pub from_lon: f64,
    pub to_lat: f64,
    pub to_lon: f64,
    pub dep_secs: u32,
    pub arr_secs: u32,
}

#[derive(Debug, Clone)]
pub struct ActiveVehicle {
    pub route_name: String,
    pub headsign: String,
    pub mode: TransitMode,
    pub color_rgb: [u8; 3],
    pub lat: f64,
    pub lon: f64,
    pub bearing_rad: f32,
    pub from_name: String,
    pub next_stop_name: String,
    pub next_arrival_hhmm: String,
    pub secs_to_next_stop: u32,
}

#[derive(Clone)]
pub struct TransitOverlay {
    pub feed_label: String,
    pub timezone: String,
    pub stops: Vec<TransitStop>,
    pub lines: Vec<TransitLine>,
    departures_by_stop: HashMap<String, Vec<RawDeparture>>,
    segments_by_hour: Vec<Vec<VehicleSegment>>,
    net: Option<Arc<TransitNet>>,
}

impl std::fmt::Debug for TransitOverlay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TransitOverlay")
            .field("feed_label", &self.feed_label)
            .field("timezone", &self.timezone)
            .field("stops", &self.stops.len())
            .field("lines", &self.lines.len())
            .field("has_net", &self.net.is_some())
            .finish()
    }
}

impl TransitOverlay {
    pub fn supports_routing(&self) -> bool {
        self.net.is_some()
    }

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

    /// Current local seconds-since-midnight in the feed's timezone (with sub-second precision).
    pub fn current_local_secs_f64(&self) -> f64 {
        let whole = f64::from(self.current_local_secs());
        let sub = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| f64::from(d.subsec_millis()) / 1000.0)
            .unwrap_or(0.0);
        whole + sub
    }

    /// Interpolate near-real-time vehicle positions at `now_secs` from GTFS stop-to-stop
    /// departure and next-station arrival times, optionally filtered to a map bounding box.
    pub fn active_vehicles(
        &self,
        now_secs: f64,
        bbox: Option<(f64, f64, f64, f64)>,
        limit: usize,
    ) -> Vec<ActiveVehicle> {
        if self.segments_by_hour.is_empty() || limit == 0 || now_secs < 0.0 {
            return Vec::new();
        }
        let hour = ((now_secs as usize) / 3600).min(self.segments_by_hour.len() - 1);
        let start_hour = hour.saturating_sub(1);
        let mut out = Vec::new();

        for bucket in &self.segments_by_hour[start_hour..=hour] {
            for seg in bucket {
                let dep = f64::from(seg.dep_secs);
                let arr = f64::from(seg.arr_secs);
                if now_secs < dep || now_secs > arr {
                    continue;
                }
                let span = (arr - dep).max(1.0);
                let t = ((now_secs - dep) / span).clamp(0.0, 1.0);
                let lat = seg.from_lat + (seg.to_lat - seg.from_lat) * t;
                let lon = seg.from_lon + (seg.to_lon - seg.from_lon) * t;
                if let Some((min_lat, max_lat, min_lon, max_lon)) = bbox {
                    if lat < min_lat || lat > max_lat || lon < min_lon || lon > max_lon {
                        continue;
                    }
                }
                let dlat = seg.to_lat - seg.from_lat;
                let dlon = (seg.to_lon - seg.from_lon) * lat.to_radians().cos();
                let bearing_rad = dlon.atan2(dlat) as f32;
                let secs_left = (arr - now_secs).max(0.0).round() as u32;
                out.push(ActiveVehicle {
                    route_name: seg.route_name.clone(),
                    headsign: seg.headsign.clone(),
                    mode: seg.mode,
                    color_rgb: seg.color_rgb,
                    lat,
                    lon,
                    bearing_rad,
                    from_name: seg.from_name.clone(),
                    next_stop_name: seg.to_name.clone(),
                    next_arrival_hhmm: hhmm(seg.arr_secs),
                    secs_to_next_stop: secs_left,
                });
            }
        }
        out.sort_by(|a, b| {
            b.mode
                .priority()
                .cmp(&a.mode.priority())
                .then_with(|| a.route_name.cmp(&b.route_name))
        });
        out.truncate(limit);
        out
    }

    /// Plan a real multi-leg public transport trip using `giscraft_core::transit::TransitNet`.
    #[allow(clippy::too_many_arguments)]
    pub fn plan_trip(
        &self,
        from_label: &str,
        from_lat: f64,
        from_lon: f64,
        to_label: &str,
        to_lat: f64,
        to_lon: f64,
        depart_secs: Option<u32>,
    ) -> Result<PlannedTransitTrip, TravelCraftError> {
        let Some(ref net) = self.net else {
            return Err(TravelCraftError::Offline(
                "Loaded transit layer has no offline timetable network (load a GTFS .zip feed)."
                    .into(),
            ));
        };
        let dep = depart_secs.unwrap_or_else(|| self.current_local_secs());
        let trip = net
            .plan((from_lon, from_lat), (to_lon, to_lat), dep)
            .map_err(|e| TravelCraftError::Protocol(format!("Transit routing failed: {e}")))?;

        let total_minutes = trip.minutes();
        let legs = trip
            .legs
            .into_iter()
            .map(|leg| match leg {
                Leg::Walk {
                    from,
                    to,
                    meters,
                    depart_s,
                    arrive_s,
                    coords,
                } => PlannedLeg {
                    is_walk: true,
                    label: format!("Walk {:.0} m", meters),
                    detail: format!("{from} -> {to}"),
                    depart_hhmm: hhmm(depart_s),
                    arrive_hhmm: hhmm(arrive_s),
                    color_rgb: [120, 130, 148],
                    points_lat_lon: coords.into_iter().map(|(lng, lat)| (lat, lng)).collect(),
                },
                Leg::Ride {
                    line,
                    color,
                    headsign,
                    board,
                    alight,
                    stops,
                    depart_s,
                    arrive_s,
                    coords,
                } => {
                    let rgb = color
                        .as_deref()
                        .and_then(parse_hex_rgb)
                        .unwrap_or([38, 118, 224]);
                    let hs = headsign
                        .as_deref()
                        .filter(|s| !s.trim().is_empty())
                        .map(|h| format!(" ({h})"))
                        .unwrap_or_default();
                    PlannedLeg {
                        is_walk: false,
                        label: format!("{line}{hs}"),
                        detail: format!("{board} -> {alight} ({stops} stops)"),
                        depart_hhmm: hhmm(depart_s),
                        arrive_hhmm: hhmm(arrive_s),
                        color_rgb: rgb,
                        points_lat_lon: coords.into_iter().map(|(lng, lat)| (lat, lng)).collect(),
                    }
                }
            })
            .collect();

        Ok(PlannedTransitTrip {
            from_label: from_label.to_string(),
            to_label: to_label.to_string(),
            depart_hhmm: hhmm(trip.depart_s),
            arrive_hhmm: hhmm(trip.arrive_s),
            total_minutes,
            legs,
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

fn parse_hex_rgb(hex: &str) -> Option<[u8; 3]> {
    let h = hex.trim().trim_start_matches('#');
    if h.len() != 6 {
        return None;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok()?;
    let g = u8::from_str_radix(&h[2..4], 16).ok()?;
    let b = u8::from_str_radix(&h[4..6], 16).ok()?;
    Some([r, g, b])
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

/// Download a verified GTFS `.zip` feed into `<data_dir>/gtfs/<filename>`.
pub fn download_gtfs_feed(url: &str, filename: &str) -> Result<PathBuf, TravelCraftError> {
    let dir = gtfs_feeds_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|e| TravelCraftError::Offline(format!("create gtfs dir: {e}")))?;
    let dest = dir.join(filename);
    let tmp = dir.join(format!("{filename}.part"));

    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(120))
        .user_agent("TravelCraft/0.3 (+https://github.com/sandraschi/travelcraft)")
        .build()
        .map_err(|e| TravelCraftError::Offline(format!("http client: {e}")))?;
    let resp = client
        .get(url)
        .send()
        .map_err(|e| TravelCraftError::Offline(format!("download GTFS failed: {e}")))?;
    if !resp.status().is_success() {
        return Err(TravelCraftError::Offline(format!(
            "GTFS download HTTP {}",
            resp.status().as_u16()
        )));
    }
    let bytes = resp
        .bytes()
        .map_err(|e| TravelCraftError::Offline(format!("GTFS body read: {e}")))?;
    if bytes.len() < 128 {
        return Err(TravelCraftError::Protocol(
            "Downloaded GTFS archive is unexpectedly small".into(),
        ));
    }
    std::fs::write(&tmp, &bytes)
        .map_err(|e| TravelCraftError::Offline(format!("write gtfs temp: {e}")))?;
    std::fs::rename(&tmp, &dest)
        .map_err(|e| TravelCraftError::Offline(format!("save gtfs file: {e}")))?;
    Ok(dest)
}

/// Query a connected `gtfs-mcp` server for stops matching `query` and build a
/// live stop-overlay (no local `.zip` required).
pub fn fetch_live_stops_overlay(
    fleet: &FleetBases,
    query: &str,
) -> Result<TransitOverlay, TravelCraftError> {
    let Some(base) = fleet.url("gtfs") else {
        return Err(TravelCraftError::Offline(
            "gtfs-mcp is not configured under Settings -> Connections.".into(),
        ));
    };
    let url = format!(
        "{}/api/stops?q={}&limit=80",
        base.trim_end_matches('/'),
        query
    );
    let client = reqwest::blocking::Client::builder()
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(15))
        .build()
        .map_err(|e| TravelCraftError::Offline(format!("http client: {e}")))?;
    let resp = client
        .get(&url)
        .send()
        .map_err(|e| TravelCraftError::Offline(format!("gtfs-mcp unreachable: {e}")))?;
    if !resp.status().is_success() {
        return Err(TravelCraftError::Protocol(format!(
            "gtfs-mcp HTTP {}",
            resp.status().as_u16()
        )));
    }
    let val: serde_json::Value = resp
        .json()
        .map_err(|e| TravelCraftError::Protocol(format!("gtfs-mcp json: {e}")))?;
    let arr = val
        .as_array()
        .or_else(|| val.get("stops").and_then(|v| v.as_array()))
        .or_else(|| val.get("results").and_then(|v| v.as_array()))
        .cloned()
        .unwrap_or_default();

    let mut stops = Vec::new();
    for item in arr {
        let lat = item
            .get("stop_lat")
            .or_else(|| item.get("lat"))
            .and_then(|v| v.as_f64());
        let lon = item
            .get("stop_lon")
            .or_else(|| item.get("lon"))
            .or_else(|| item.get("lng"))
            .and_then(|v| v.as_f64());
        let (Some(lat), Some(lon)) = (lat, lon) else {
            continue;
        };
        let id = item
            .get("stop_id")
            .or_else(|| item.get("id"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let name = item
            .get("stop_name")
            .or_else(|| item.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or(&id)
            .to_string();
        if name.is_empty() {
            continue;
        }
        stops.push(TransitStop {
            id: if id.is_empty() { name.clone() } else { id },
            name,
            lat,
            lon,
            route_names: Vec::new(),
            mode: TransitMode::Subway,
        });
    }
    Ok(TransitOverlay {
        feed_label: format!("Live gtfs-mcp ({query})"),
        timezone: "UTC".to_string(),
        stops,
        lines: Vec::new(),
        departures_by_stop: HashMap::new(),
        segments_by_hour: Vec::new(),
        net: None,
    })
}

/// Load any local GTFS `.zip` file or directory via `giscraft_core::transit::read_feed`
/// and build a map-ready `TransitOverlay` with stops, route polylines, departures,
/// and an offline `TransitNet` router.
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
    let mut segments_by_hour: Vec<Vec<VehicleSegment>> = vec![Vec::new(); 28];
    let mut seen_segments: std::collections::HashSet<(String, String, String, u32)> =
        std::collections::HashSet::new();

    let mut route_shape: HashMap<String, String> = HashMap::new();
    let mut route_fallback_pts: HashMap<String, Vec<(f64, f64)>> = HashMap::new();

    for trip in gtfs.trips.values() {
        let Some(route) = gtfs.routes.get(&trip.route_id) else {
            continue;
        };
        let mode = TransitMode::from_route_type(route.route_type);
        let color_rgb = route
            .color
            .as_ref()
            .map(|c| [c.r, c.g, c.b])
            .unwrap_or_else(|| mode.default_rgb());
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
        let mut prev_stop: Option<(String, String, f64, f64, u32)> = None;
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
                let sname = st
                    .stop
                    .name
                    .clone()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| sid.clone());
                if let (Some((p_id, p_name, p_lat, p_lon, p_dep)), Some(arr)) =
                    (&prev_stop, st.arrival_time.or(st.departure_time))
                {
                    if arr > *p_dep && (arr - *p_dep) <= 3600 {
                        let hour = (*p_dep as usize) / 3600;
                        if hour < segments_by_hour.len() {
                            let dedup_key =
                                (short_name.clone(), p_id.clone(), sid.clone(), *p_dep / 60);
                            if seen_segments.insert(dedup_key) {
                                segments_by_hour[hour].push(VehicleSegment {
                                    route_name: short_name.clone(),
                                    headsign: headsign.clone(),
                                    mode,
                                    color_rgb,
                                    from_name: p_name.clone(),
                                    to_name: sname.clone(),
                                    from_lat: *p_lat,
                                    from_lon: *p_lon,
                                    to_lat: lat,
                                    to_lon: lon,
                                    dep_secs: *p_dep,
                                    arr_secs: arr,
                                });
                            }
                        }
                    }
                }
                if let Some(dep) = st.departure_time.or(st.arrival_time) {
                    prev_stop = Some((sid.clone(), sname, lat, lon, dep));
                } else {
                    prev_stop = None;
                }
            } else {
                prev_stop = None;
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

    // Build offline TransitNet router for today's service date in the feed timezone.
    let net = now_in(&timezone)
        .ok()
        .and_then(|(date, _)| TransitNet::from_feed(gtfs, date).ok())
        .map(Arc::new);

    Ok(TransitOverlay {
        feed_label,
        timezone,
        stops,
        lines,
        departures_by_stop,
        segments_by_hour,
        net,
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
    fn loads_gtfs_directory_via_giscraft_and_plans_trip() {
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
                "stop_id,stop_name,stop_lat,stop_lon\nS1,Stephansplatz,48.2082,16.3738\nS2,Karlsplatz,48.2003,16.3690\nS3,Hauptbahnhof,48.1851,16.3764\n",
            ),
            (
                "routes.txt",
                "route_id,agency_id,route_short_name,route_long_name,route_type,route_color\nR1,WL,U1,Oberlaa - Leopoldau,1,E20A16\n",
            ),
            (
                "calendar.txt",
                "service_id,monday,tuesday,wednesday,thursday,friday,saturday,sunday,start_date,end_date\nSVC1,1,1,1,1,1,1,1,20200101,20351231\n",
            ),
            (
                "trips.txt",
                "route_id,service_id,trip_id,trip_headsign\nR1,SVC1,T1,Oberlaa\nR1,SVC1,T2,Oberlaa\n",
            ),
            (
                "stop_times.txt",
                "trip_id,arrival_time,departure_time,stop_id,stop_sequence\n\
                 T1,08:10:00,08:10:00,S1,1\n\
                 T1,08:13:00,08:13:00,S2,2\n\
                 T1,08:17:00,08:17:00,S3,3\n\
                 T2,08:25:00,08:25:00,S1,1\n\
                 T2,08:28:00,08:28:00,S2,2\n\
                 T2,08:32:00,08:32:00,S3,3\n",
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
            assert_eq!(ov.stops.len(), 3);
            assert_eq!(ov.lines.len(), 1);
            assert!(ov.supports_routing());

            let deps = ov.next_departures("S1", 8 * 3600 + 5 * 60, 5);
            assert_eq!(deps.len(), 2);
            assert_eq!(deps[0].departure_hhmm, "08:10");
            assert_eq!(deps[0].minutes_away, 5);

            let planned = ov.plan_trip(
                "Stephansplatz",
                48.2082,
                16.3738,
                "Hauptbahnhof",
                48.1851,
                16.3764,
                Some(8 * 3600 + 5 * 60),
            );
            assert!(planned.is_ok(), "plan_trip failed: {:?}", planned.err());
            if let Ok(trip) = planned {
                assert!(
                    trip.legs
                        .iter()
                        .any(|l| !l.is_walk
                            && (l.label.contains("U1") || l.label.contains("Oberlaa")))
                );
                assert_eq!(trip.arrive_hhmm, "08:17");
            }

            // Halfway between 08:10 (Stephansplatz) and 08:13 (Karlsplatz) -> 08:11:30
            let vehicles = ov.active_vehicles((8 * 3600 + 11 * 60 + 30) as f64, None, 20);
            assert_eq!(vehicles.len(), 1);
            assert_eq!(vehicles[0].route_name, "U1");
            assert_eq!(vehicles[0].next_stop_name, "Karlsplatz");
            assert_eq!(vehicles[0].next_arrival_hhmm, "08:13");
            assert_eq!(vehicles[0].secs_to_next_stop, 90);
            assert!((vehicles[0].lat - (48.2082 + 48.2003) / 2.0).abs() < 1e-4);
        }
    }
}
