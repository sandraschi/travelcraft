//! Virtual Travel ("Wander") engine: curated global presets, arbitrary address
//! teleportation (Nominatim / Photon), hybrid Street View (Google Street View +
//! keyless KartaView / Wikimedia fallback), Wikipedia descriptions, starring,
//! ranking (1-5 stars), and SQLite persistence.

use std::time::Duration;

use chrono::Utc;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use travelcraft_baedeker::builtin_presets;

use crate::{db_err, TravelCraftEngine, TravelCraftError};

const USER_AGENT: &str = "TravelCraft/0.3 (+https://github.com/sandraschi/travelcraft)";
const SETTING_GOOGLE_MAPS_KEY: &str = "google_maps_api_key";
const SETTING_WANDER_ACTIVE_ID: &str = "wander_active_place_id";

/// A destination in the Virtual Travel library (built-in preset or user jump).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VirtualPlace {
    pub id: String,
    pub name: String,
    pub query: String,
    pub country: String,
    pub category: String,
    pub lat: f64,
    pub lon: f64,
    pub heading: f64,
    pub pitch: f64,
    pub fov: f64,
    pub pano_id: Option<String>,
    pub description: String,
    pub wiki_url: Option<String>,
    pub image_url: Option<String>,
    pub starred: bool,
    pub rating: u8,
    pub visit_count: i64,
    pub notes: String,
    pub is_preset: bool,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WanderFilter {
    All,
    Presets,
    Starred,
    TopRated,
    Visited,
}

impl WanderFilter {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "presets" | "preset" => Self::Presets,
            "starred" | "star" | "favorites" => Self::Starred,
            "top_rated" | "top" | "rated" => Self::TopRated,
            "visited" | "history" => Self::Visited,
            _ => Self::All,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WanderSort {
    Rating,
    Visits,
    Name,
    Recent,
}

impl WanderSort {
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "visits" | "popular" => Self::Visits,
            "name" | "alpha" => Self::Name,
            "recent" | "updated" => Self::Recent,
            _ => Self::Rating,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeocodeHit {
    pub display_name: String,
    pub country: String,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WikiSummary {
    pub title: String,
    pub extract: String,
    pub wiki_url: Option<String>,
    pub thumbnail_url: Option<String>,
}

/// Metadata for a Street View or fallback photo frame (image bytes omitted in JSON).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreetViewFrameMeta {
    pub source: String,
    pub mime_type: String,
    pub byte_len: usize,
    pub pano_id: Option<String>,
    pub lat: f64,
    pub lon: f64,
    pub heading: f64,
    pub pitch: f64,
    pub fov: f64,
    pub attribution: String,
}

/// A rendered Street View or fallback photo frame held in memory.
#[derive(Debug, Clone)]
pub struct StreetViewFrame {
    pub bytes: Vec<u8>,
    pub meta: StreetViewFrameMeta,
}

/// Network transport abstraction so all Virtual Travel tests stay 100% offline.
pub trait WanderTransport: Send + Sync {
    fn geocode(&self, query: &str) -> Result<GeocodeHit, TravelCraftError>;
    fn geocode_google(
        &self,
        _query: &str,
        _api_key: &str,
    ) -> Result<Option<GeocodeHit>, TravelCraftError> {
        Ok(None)
    }
    fn wiki_summary(
        &self,
        title_hint: Option<&str>,
        lat: f64,
        lon: f64,
    ) -> Result<Option<WikiSummary>, TravelCraftError>;
    fn google_streetview_meta(
        &self,
        lat: f64,
        lon: f64,
        api_key: &str,
    ) -> Result<Option<(String, f64, f64)>, TravelCraftError>;
    #[allow(clippy::too_many_arguments)]
    fn google_streetview_image(
        &self,
        lat: f64,
        lon: f64,
        pano_id: Option<&str>,
        heading: f64,
        pitch: f64,
        fov: f64,
        api_key: &str,
    ) -> Result<Vec<u8>, TravelCraftError>;
    fn kartaview_nearby(
        &self,
        lat: f64,
        lon: f64,
    ) -> Result<Option<(String, f64, f64)>, TravelCraftError>;
    fn fetch_bytes(&self, url: &str) -> Result<(Vec<u8>, String), TravelCraftError>;
}

/// Live HTTP transport using `reqwest::blocking`.
pub struct LiveWanderTransport {
    client: reqwest::blocking::Client,
}

impl LiveWanderTransport {
    pub fn new() -> Result<Self, TravelCraftError> {
        let client = reqwest::blocking::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(12))
            .build()
            .map_err(|e| TravelCraftError::Offline(format!("http client init: {e}")))?;
        Ok(Self { client })
    }

    fn geocode_nominatim(&self, query: &str) -> Result<Option<GeocodeHit>, TravelCraftError> {
        let url = format!(
            "https://nominatim.openstreetmap.org/search?format=jsonv2&limit=1&addressdetails=1&q={}",
            pct_encode(query)
        );
        let resp = self
            .client
            .get(&url)
            .send()
            .map_err(|e| TravelCraftError::Offline(format!("nominatim request failed: {e}")))?;
        if !resp.status().is_success() {
            return Ok(None);
        }
        let arr: serde_json::Value = resp
            .json()
            .map_err(|e| TravelCraftError::Protocol(format!("nominatim json: {e}")))?;
        let Some(first) = arr.as_array().and_then(|a| a.first()) else {
            return Ok(None);
        };
        let lat = first
            .get("lat")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<f64>().ok())
            .ok_or_else(|| TravelCraftError::Protocol("nominatim missing lat".into()))?;
        let lon = first
            .get("lon")
            .and_then(|v| v.as_str())
            .and_then(|s| s.parse::<f64>().ok())
            .ok_or_else(|| TravelCraftError::Protocol("nominatim missing lon".into()))?;
        let display_name = first
            .get("display_name")
            .and_then(|v| v.as_str())
            .unwrap_or(query)
            .to_string();
        let country = first
            .get("address")
            .and_then(|a| a.get("country"))
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown")
            .to_string();
        Ok(Some(GeocodeHit {
            display_name,
            country,
            lat,
            lon,
        }))
    }

    fn geocode_photon(&self, query: &str) -> Result<Option<GeocodeHit>, TravelCraftError> {
        let url = format!(
            "https://photon.komoot.io/api/?limit=1&q={}",
            pct_encode(query)
        );
        let resp = self
            .client
            .get(&url)
            .send()
            .map_err(|e| TravelCraftError::Offline(format!("photon request failed: {e}")))?;
        if !resp.status().is_success() {
            return Ok(None);
        }
        let body: serde_json::Value = resp
            .json()
            .map_err(|e| TravelCraftError::Protocol(format!("photon json: {e}")))?;
        let Some(feat) = body
            .get("features")
            .and_then(|v| v.as_array())
            .and_then(|a| a.first())
        else {
            return Ok(None);
        };
        let coords = feat
            .get("geometry")
            .and_then(|g| g.get("coordinates"))
            .and_then(|c| c.as_array());
        let (Some(lon), Some(lat)) = (
            coords.and_then(|a| a.first()).and_then(|v| v.as_f64()),
            coords.and_then(|a| a.get(1)).and_then(|v| v.as_f64()),
        ) else {
            return Ok(None);
        };
        let props = feat.get("properties");
        let name = props
            .and_then(|p| p.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or(query);
        let city = props
            .and_then(|p| p.get("city"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let country = props
            .and_then(|p| p.get("country"))
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown");
        let display_name = if city.is_empty() || city.eq_ignore_ascii_case(name) {
            format!("{name}, {country}")
        } else {
            format!("{name}, {city}, {country}")
        };
        Ok(Some(GeocodeHit {
            display_name,
            country: country.to_string(),
            lat,
            lon,
        }))
    }

    fn fetch_wiki_page(&self, title: &str) -> Result<Option<WikiSummary>, TravelCraftError> {
        let slug = title.trim().replace(' ', "_");
        if slug.is_empty() {
            return Ok(None);
        }
        let url = format!(
            "https://en.wikipedia.org/api/rest_v1/page/summary/{}",
            pct_encode_path(&slug)
        );
        let resp = match self.client.get(&url).send() {
            Ok(r) => r,
            Err(_) => return Ok(None),
        };
        if !resp.status().is_success() {
            return Ok(None);
        }
        let v: serde_json::Value = match resp.json() {
            Ok(j) => j,
            Err(_) => return Ok(None),
        };
        let extract = v
            .get("extract")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if extract.is_empty() {
            return Ok(None);
        }
        let page_title = v
            .get("title")
            .and_then(|x| x.as_str())
            .unwrap_or(title)
            .to_string();
        let wiki_url = v
            .get("content_urls")
            .and_then(|c| c.get("desktop"))
            .and_then(|d| d.get("page"))
            .and_then(|p| p.as_str())
            .map(ToString::to_string);
        let thumbnail_url = v
            .get("originalimage")
            .or_else(|| v.get("thumbnail"))
            .and_then(|t| t.get("source"))
            .and_then(|s| s.as_str())
            .map(ToString::to_string);
        Ok(Some(WikiSummary {
            title: page_title,
            extract,
            wiki_url,
            thumbnail_url,
        }))
    }

    fn wiki_geosearch_title(&self, lat: f64, lon: f64) -> Option<String> {
        let url = format!(
            "https://en.wikipedia.org/w/api.php?action=query&list=geosearch&gscoord={lat:.5}|{lon:.5}&gsradius=1500&gslimit=1&format=json"
        );
        let resp = self.client.get(&url).send().ok()?;
        if !resp.status().is_success() {
            return None;
        }
        let v: serde_json::Value = resp.json().ok()?;
        v.get("query")
            .and_then(|q| q.get("geosearch"))
            .and_then(|g| g.as_array())
            .and_then(|a| a.first())
            .and_then(|item| item.get("title"))
            .and_then(|t| t.as_str())
            .map(ToString::to_string)
    }
}

impl WanderTransport for LiveWanderTransport {
    fn geocode(&self, query: &str) -> Result<GeocodeHit, TravelCraftError> {
        if let Ok(Some(hit)) = self.geocode_nominatim(query) {
            return Ok(hit);
        }
        if let Ok(Some(hit)) = self.geocode_photon(query) {
            return Ok(hit);
        }
        Err(TravelCraftError::NotFound(format!(
            "no geocoder match for '{query}'"
        )))
    }

    fn geocode_google(
        &self,
        query: &str,
        api_key: &str,
    ) -> Result<Option<GeocodeHit>, TravelCraftError> {
        let url = format!(
            "https://maps.googleapis.com/maps/api/geocode/json?address={}&key={}",
            pct_encode(query),
            pct_encode(api_key)
        );
        let resp = self
            .client
            .get(&url)
            .send()
            .map_err(|_| TravelCraftError::Offline("Google Geocoding unreachable".into()))?;
        if !resp.status().is_success() {
            return Ok(None);
        }
        let body: serde_json::Value = resp
            .json()
            .map_err(|e| TravelCraftError::Protocol(format!("google geocode json: {e}")))?;
        if body.get("status").and_then(|s| s.as_str()) != Some("OK") {
            return Ok(None);
        }
        let Some(first) = body
            .get("results")
            .and_then(|r| r.as_array())
            .and_then(|a| a.first())
        else {
            return Ok(None);
        };
        let loc = first.get("geometry").and_then(|g| g.get("location"));
        let (Some(lat), Some(lon)) = (
            loc.and_then(|l| l.get("lat")).and_then(|v| v.as_f64()),
            loc.and_then(|l| l.get("lng")).and_then(|v| v.as_f64()),
        ) else {
            return Ok(None);
        };
        let display_name = first
            .get("formatted_address")
            .and_then(|s| s.as_str())
            .unwrap_or(query)
            .to_string();
        let country = first
            .get("address_components")
            .and_then(|c| c.as_array())
            .and_then(|arr| {
                arr.iter().find(|comp| {
                    comp.get("types")
                        .and_then(|t| t.as_array())
                        .is_some_and(|ts| ts.iter().any(|x| x.as_str() == Some("country")))
                })
            })
            .and_then(|c| c.get("long_name"))
            .and_then(|s| s.as_str())
            .unwrap_or("Unknown")
            .to_string();
        Ok(Some(GeocodeHit {
            display_name,
            country,
            lat,
            lon,
        }))
    }

    fn wiki_summary(
        &self,
        title_hint: Option<&str>,
        lat: f64,
        lon: f64,
    ) -> Result<Option<WikiSummary>, TravelCraftError> {
        let mut fallback_without_thumb: Option<WikiSummary> = None;
        if let Some(hint) = title_hint {
            if let Some(summary) = self.fetch_wiki_page(hint)? {
                if summary.thumbnail_url.is_some() {
                    return Ok(Some(summary));
                }
                fallback_without_thumb = Some(summary);
            }
        }
        if let Some(geo_title) = self.wiki_geosearch_title(lat, lon) {
            if let Some(geo_summary) = self.fetch_wiki_page(&geo_title)? {
                if geo_summary.thumbnail_url.is_some() || fallback_without_thumb.is_none() {
                    return Ok(Some(geo_summary));
                }
            }
        }
        Ok(fallback_without_thumb)
    }

    fn google_streetview_meta(
        &self,
        lat: f64,
        lon: f64,
        api_key: &str,
    ) -> Result<Option<(String, f64, f64)>, TravelCraftError> {
        let url = format!(
            "https://maps.googleapis.com/maps/api/streetview/metadata?location={lat:.6},{lon:.6}&radius=120&source=default&key={}",
            pct_encode(api_key)
        );
        let resp = self.client.get(&url).send().map_err(|_| {
            TravelCraftError::Offline("Google Street View metadata unreachable".into())
        })?;
        if !resp.status().is_success() {
            return Err(TravelCraftError::Offline(format!(
                "Google Street View metadata HTTP {}",
                resp.status().as_u16()
            )));
        }
        let v: serde_json::Value = resp
            .json()
            .map_err(|e| TravelCraftError::Protocol(format!("streetview metadata json: {e}")))?;
        let status = v.get("status").and_then(|s| s.as_str()).unwrap_or("");
        if status != "OK" {
            return Ok(None);
        }
        let pano_id = v
            .get("pano_id")
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .to_string();
        let loc = v.get("location");
        let plat = loc
            .and_then(|l| l.get("lat"))
            .and_then(|n| n.as_f64())
            .unwrap_or(lat);
        let plon = loc
            .and_then(|l| l.get("lng"))
            .and_then(|n| n.as_f64())
            .unwrap_or(lon);
        Ok(Some((pano_id, plat, plon)))
    }

    fn google_streetview_image(
        &self,
        lat: f64,
        lon: f64,
        pano_id: Option<&str>,
        heading: f64,
        pitch: f64,
        fov: f64,
        api_key: &str,
    ) -> Result<Vec<u8>, TravelCraftError> {
        let target = match pano_id.filter(|p| !p.trim().is_empty()) {
            Some(pid) => format!("pano={}", pct_encode(pid)),
            None => format!("location={lat:.6},{lon:.6}"),
        };
        let h = heading.rem_euclid(360.0);
        let p = pitch.clamp(-85.0, 85.0);
        let f = fov.clamp(20.0, 120.0);
        let url = format!(
            "https://maps.googleapis.com/maps/api/streetview?size=640x400&scale=2&{target}&heading={h:.1}&pitch={p:.1}&fov={f:.1}&return_error_code=true&key={}",
            pct_encode(api_key)
        );
        let resp = self.client.get(&url).send().map_err(|_| {
            TravelCraftError::Offline("Google Street View image unreachable".into())
        })?;
        if !resp.status().is_success() {
            return Err(TravelCraftError::Offline(format!(
                "Google Street View image HTTP {}",
                resp.status().as_u16()
            )));
        }
        let bytes = resp
            .bytes()
            .map_err(|e| TravelCraftError::Offline(format!("streetview body read: {e}")))?;
        Ok(bytes.to_vec())
    }

    fn kartaview_nearby(
        &self,
        lat: f64,
        lon: f64,
    ) -> Result<Option<(String, f64, f64)>, TravelCraftError> {
        let url = format!(
            "https://api.openstreetcam.org/2.0/photo/?lat={lat:.6}&lng={lon:.6}&radius=400&ipp=5"
        );
        let resp = match self.client.get(&url).send() {
            Ok(r) => r,
            Err(_) => return Ok(None),
        };
        if !resp.status().is_success() {
            return Ok(None);
        }
        let v: serde_json::Value = match resp.json() {
            Ok(j) => j,
            Err(_) => return Ok(None),
        };
        let Some(first) = v
            .get("result")
            .and_then(|r| r.get("data"))
            .and_then(|d| d.as_array())
            .and_then(|a| a.first())
        else {
            return Ok(None);
        };
        let img_url = first
            .get("fileurlLTh")
            .or_else(|| first.get("fileurlProc"))
            .or_else(|| first.get("fileurl"))
            .and_then(|u| u.as_str())
            .filter(|s| s.starts_with("http"))
            .map(ToString::to_string);
        let Some(img_url) = img_url else {
            return Ok(None);
        };
        let plat = first
            .get("lat")
            .and_then(|x| {
                x.as_str()
                    .and_then(|s| s.parse::<f64>().ok())
                    .or_else(|| x.as_f64())
            })
            .unwrap_or(lat);
        let plon = first
            .get("lng")
            .and_then(|x| {
                x.as_str()
                    .and_then(|s| s.parse::<f64>().ok())
                    .or_else(|| x.as_f64())
            })
            .unwrap_or(lon);
        Ok(Some((img_url, plat, plon)))
    }

    fn fetch_bytes(&self, url: &str) -> Result<(Vec<u8>, String), TravelCraftError> {
        let resp = self
            .client
            .get(url)
            .send()
            .map_err(|e| TravelCraftError::Offline(format!("image fetch failed: {e}")))?;
        if !resp.status().is_success() {
            return Err(TravelCraftError::Offline(format!(
                "image HTTP {}",
                resp.status().as_u16()
            )));
        }
        let mime = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("image/jpeg")
            .split(';')
            .next()
            .unwrap_or("image/jpeg")
            .trim()
            .to_string();
        let bytes = resp
            .bytes()
            .map_err(|e| TravelCraftError::Offline(format!("image body read: {e}")))?;
        Ok((bytes.to_vec(), mime))
    }
}

/// Move `(lat, lon)` by `meters` along compass `heading_deg` (0 = North, 90 = East).
pub fn step_coords(lat: f64, lon: f64, heading_deg: f64, meters: f64) -> (f64, f64) {
    let rad = heading_deg.to_radians();
    let dlat = (meters * rad.cos()) / 111_320.0;
    let cos_lat = lat.to_radians().cos().abs().max(0.01);
    let dlon = (meters * rad.sin()) / (111_320.0 * cos_lat);
    (
        (lat + dlat).clamp(-85.0, 85.0),
        (lon + dlon).clamp(-180.0, 180.0),
    )
}

fn pct_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*b as char);
            }
            _ => {
                out.push_str(&format!("%{:02X}", b));
            }
        }
    }
    out
}

fn pct_encode_path(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'%' | b',' => {
                out.push(*b as char);
            }
            _ => {
                out.push_str(&format!("%{:02X}", b));
            }
        }
    }
    out
}

fn slugify_id(text: &str) -> String {
    let mut s = String::new();
    let mut prev_dash = false;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            s.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash && !s.is_empty() {
            s.push('-');
            prev_dash = true;
        }
        if s.len() >= 40 {
            break;
        }
    }
    let trimmed = s.trim_end_matches('-');
    if trimmed.is_empty() {
        "place".to_string()
    } else {
        trimmed.to_string()
    }
}

fn row_to_virtual_place(row: &rusqlite::Row<'_>) -> rusqlite::Result<VirtualPlace> {
    let starred_i: i64 = row.get(14)?;
    let rating_i: i64 = row.get(15)?;
    let preset_i: i64 = row.get(18)?;
    Ok(VirtualPlace {
        id: row.get(0)?,
        name: row.get(1)?,
        query: row.get(2)?,
        country: row.get(3)?,
        category: row.get(4)?,
        lat: row.get(5)?,
        lon: row.get(6)?,
        heading: row.get(7)?,
        pitch: row.get(8)?,
        fov: row.get(9)?,
        pano_id: row.get(10)?,
        description: row.get(11)?,
        wiki_url: row.get(12)?,
        image_url: row.get(13)?,
        starred: starred_i != 0,
        rating: u8::try_from(rating_i.clamp(0, 5)).unwrap_or(0),
        visit_count: row.get(16)?,
        notes: row.get(17)?,
        is_preset: preset_i != 0,
        created_at: row.get(19)?,
        updated_at: row.get(20)?,
    })
}

const SELECT_PLACE_COLS: &str =
    "id, name, query, country, category, lat, lon, heading, pitch, fov, \
    pano_id, description, wiki_url, image_url, starred, rating, visit_count, notes, is_preset, \
    created_at, updated_at";

impl TravelCraftEngine {
    /// Seed built-in curated presets without overwriting user stars, ratings, or notes.
    pub(crate) fn seed_virtual_presets(&self) -> Result<(), TravelCraftError> {
        let conn = self.lock();
        let now = Utc::now().timestamp();
        for p in builtin_presets() {
            let wiki_url = format!("https://en.wikipedia.org/wiki/{}", p.wiki_title);
            conn.execute(
                "INSERT OR IGNORE INTO virtual_places (
                    id, name, query, country, category, lat, lon, heading, pitch, fov,
                    pano_id, description, wiki_url, image_url, starred, rating, visit_count,
                    notes, is_preset, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, NULL, ?11, ?12, NULL, 0, 0, 0, '', 1, ?13, ?13)",
                params![
                    p.id,
                    p.name,
                    p.name,
                    p.country,
                    p.category,
                    p.lat,
                    p.lon,
                    p.heading,
                    p.pitch,
                    p.fov,
                    p.description,
                    wiki_url,
                    now,
                ],
            )
            .map_err(db_err)?;
        }
        Ok(())
    }

    /// Return the configured Google Maps API key (env `TRAVELCRAFT_GOOGLE_MAPS_KEY` wins over SQLite setting).
    pub fn google_maps_api_key(&self) -> Option<String> {
        if let Ok(v) = std::env::var("TRAVELCRAFT_GOOGLE_MAPS_KEY") {
            let trimmed = v.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
        self.setting_get(SETTING_GOOGLE_MAPS_KEY)
            .ok()
            .flatten()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    /// Save or clear the local Google Maps API key in SQLite settings.
    pub fn set_google_maps_api_key(&self, key: &str) -> Result<(), TravelCraftError> {
        self.setting_set(SETTING_GOOGLE_MAPS_KEY, key.trim())
    }

    /// True if a Google Maps API key is available from env or settings.
    pub fn has_google_maps_api_key(&self) -> bool {
        self.google_maps_api_key().is_some()
    }

    /// Return the currently active Virtual Travel destination id (shared between Desktop and Pico VR).
    pub fn wander_active_id(&self) -> Option<String> {
        self.setting_get(SETTING_WANDER_ACTIVE_ID)
            .ok()
            .flatten()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    }

    /// Persist the currently active Virtual Travel destination id so Desktop and Pico VR stay synced.
    pub fn wander_set_active_id(&self, id: &str) -> Result<(), TravelCraftError> {
        self.setting_set(SETTING_WANDER_ACTIVE_ID, id.trim())
    }

    pub fn wander_list(
        &self,
        filter: WanderFilter,
        sort: WanderSort,
    ) -> Result<Vec<VirtualPlace>, TravelCraftError> {
        let where_clause = match filter {
            WanderFilter::All => "1 = 1",
            WanderFilter::Presets => "is_preset = 1",
            WanderFilter::Starred => "starred = 1",
            WanderFilter::TopRated => "rating > 0",
            WanderFilter::Visited => "visit_count > 0",
        };
        let order_clause = match sort {
            WanderSort::Rating => "starred DESC, rating DESC, visit_count DESC, name ASC",
            WanderSort::Visits => "visit_count DESC, rating DESC, name ASC",
            WanderSort::Name => "name ASC",
            WanderSort::Recent => "updated_at DESC, name ASC",
        };
        let sql = format!(
            "SELECT {SELECT_PLACE_COLS} FROM virtual_places WHERE {where_clause} ORDER BY {order_clause}"
        );
        let conn = self.lock();
        let mut stmt = conn.prepare(&sql).map_err(db_err)?;
        let rows = stmt.query_map([], row_to_virtual_place).map_err(db_err)?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(db_err)?);
        }
        Ok(out)
    }

    pub fn wander_get(&self, id: &str) -> Result<VirtualPlace, TravelCraftError> {
        let conn = self.lock();
        let sql = format!("SELECT {SELECT_PLACE_COLS} FROM virtual_places WHERE id = ?1");
        conn.query_row(&sql, params![id], row_to_virtual_place)
            .optional()
            .map_err(db_err)?
            .ok_or_else(|| TravelCraftError::NotFound(format!("virtual place '{id}'")))
    }

    fn wander_find_existing(&self, query: &str) -> Result<Option<VirtualPlace>, TravelCraftError> {
        let q = query.trim();
        let conn = self.lock();
        let sql = format!(
            "SELECT {SELECT_PLACE_COLS} FROM virtual_places
             WHERE lower(id) = lower(?1) OR lower(name) = lower(?1) OR lower(query) = lower(?1)
             LIMIT 1"
        );
        conn.query_row(&sql, params![q], row_to_virtual_place)
            .optional()
            .map_err(db_err)
    }

    pub fn wander_star(&self, id: &str, starred: bool) -> Result<VirtualPlace, TravelCraftError> {
        let now = Utc::now().timestamp();
        {
            let conn = self.lock();
            let changed = conn
                .execute(
                    "UPDATE virtual_places SET starred = ?1, updated_at = ?2 WHERE id = ?3",
                    params![i64::from(starred), now, id],
                )
                .map_err(db_err)?;
            if changed == 0 {
                return Err(TravelCraftError::NotFound(format!("virtual place '{id}'")));
            }
        }
        self.wander_get(id)
    }

    pub fn wander_rate(&self, id: &str, rating: u8) -> Result<VirtualPlace, TravelCraftError> {
        if rating > 5 {
            return Err(TravelCraftError::Invalid(
                "rating must be between 0 and 5".into(),
            ));
        }
        let now = Utc::now().timestamp();
        {
            let conn = self.lock();
            let changed = conn
                .execute(
                    "UPDATE virtual_places SET rating = ?1, updated_at = ?2 WHERE id = ?3",
                    params![i64::from(rating), now, id],
                )
                .map_err(db_err)?;
            if changed == 0 {
                return Err(TravelCraftError::NotFound(format!("virtual place '{id}'")));
            }
        }
        self.wander_get(id)
    }

    pub fn wander_note(&self, id: &str, notes: &str) -> Result<VirtualPlace, TravelCraftError> {
        let now = Utc::now().timestamp();
        let trimmed: String = notes.chars().take(4_096).collect();
        {
            let conn = self.lock();
            let changed = conn
                .execute(
                    "UPDATE virtual_places SET notes = ?1, updated_at = ?2 WHERE id = ?3",
                    params![trimmed, now, id],
                )
                .map_err(db_err)?;
            if changed == 0 {
                return Err(TravelCraftError::NotFound(format!("virtual place '{id}'")));
            }
        }
        self.wander_get(id)
    }

    pub fn wander_record_visit(&self, id: &str) -> Result<VirtualPlace, TravelCraftError> {
        let now = Utc::now().timestamp();
        {
            let conn = self.lock();
            let changed = conn
                .execute(
                    "UPDATE virtual_places SET visit_count = visit_count + 1, updated_at = ?1 WHERE id = ?2",
                    params![now, id],
                )
                .map_err(db_err)?;
            if changed == 0 {
                return Err(TravelCraftError::NotFound(format!("virtual place '{id}'")));
            }
        }
        self.wander_get(id)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn wander_update_camera(
        &self,
        id: &str,
        lat: f64,
        lon: f64,
        heading: f64,
        pitch: f64,
        fov: f64,
        pano_id: Option<&str>,
    ) -> Result<VirtualPlace, TravelCraftError> {
        let now = Utc::now().timestamp();
        {
            let conn = self.lock();
            let changed = conn
                .execute(
                    "UPDATE virtual_places
                     SET lat = ?1, lon = ?2, heading = ?3, pitch = ?4, fov = ?5,
                         pano_id = COALESCE(?6, pano_id), updated_at = ?7
                     WHERE id = ?8",
                    params![
                        lat.clamp(-85.0, 85.0),
                        lon.clamp(-180.0, 180.0),
                        heading.rem_euclid(360.0),
                        pitch.clamp(-85.0, 85.0),
                        fov.clamp(20.0, 120.0),
                        pano_id,
                        now,
                        id,
                    ],
                )
                .map_err(db_err)?;
            if changed == 0 {
                return Err(TravelCraftError::NotFound(format!("virtual place '{id}'")));
            }
        }
        self.wander_get(id)
    }

    /// Pick a random destination from the library (deterministic when `seed` is provided).
    pub fn wander_random(&self, seed: Option<u64>) -> Result<VirtualPlace, TravelCraftError> {
        let all = self.wander_list(WanderFilter::All, WanderSort::Name)?;
        if all.is_empty() {
            return Err(TravelCraftError::NotFound(
                "no virtual travel destinations available".into(),
            ));
        }
        let n = seed.unwrap_or_else(|| {
            let ns = Utc::now().timestamp_nanos_opt().unwrap_or(0);
            ns.unsigned_abs()
        });
        let idx = usize::try_from(n % u64::try_from(all.len()).unwrap_or(1)).unwrap_or(0);
        let picked = all
            .get(idx)
            .ok_or_else(|| TravelCraftError::NotFound("random destination out of range".into()))?;
        self.wander_record_visit(&picked.id)
    }

    /// Jump to an existing preset/saved place or geocode an arbitrary address (e.g. "Hollabrunn Pfarrgasse 4").
    pub fn wander_jump_query_with(
        &self,
        query: &str,
        transport: &dyn WanderTransport,
    ) -> Result<VirtualPlace, TravelCraftError> {
        let q = query.trim();
        if q.is_empty() {
            return Err(TravelCraftError::Invalid("query must not be empty".into()));
        }
        if let Some(existing) = self.wander_find_existing(q)? {
            return self.wander_record_visit(&existing.id);
        }

        let hit = match transport.geocode(q) {
            Ok(h) => h,
            Err(free_err) => {
                if let Some(api_key) = self.google_maps_api_key() {
                    if let Ok(Some(gh)) = transport.geocode_google(q, &api_key) {
                        gh
                    } else {
                        return Err(free_err);
                    }
                } else {
                    return Err(free_err);
                }
            }
        };
        let wiki = transport
            .wiki_summary(Some(q), hit.lat, hit.lon)
            .ok()
            .flatten();
        let now = Utc::now().timestamp();
        let id = format!("user-{}-{:x}", slugify_id(q), now & 0xFFFF);
        let description = wiki
            .as_ref()
            .map(|w| w.extract.clone())
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| format!("Custom destination: {}", hit.display_name));
        let wiki_url = wiki.as_ref().and_then(|w| w.wiki_url.clone());
        let image_url = wiki.as_ref().and_then(|w| w.thumbnail_url.clone());
        {
            let conn = self.lock();
            conn.execute(
                "INSERT INTO virtual_places (
                    id, name, query, country, category, lat, lon, heading, pitch, fov,
                    pano_id, description, wiki_url, image_url, starred, rating, visit_count,
                    notes, is_preset, created_at, updated_at
                ) VALUES (?1, ?2, ?3, ?4, 'Custom', ?5, ?6, 0.0, 0.0, 90.0, NULL, ?7, ?8, ?9, 0, 0, 1, '', 0, ?10, ?10)",
                params![
                    id,
                    hit.display_name,
                    q,
                    hit.country,
                    hit.lat,
                    hit.lon,
                    description,
                    wiki_url,
                    image_url,
                    now,
                ],
            )
            .map_err(db_err)?;
        }
        self.wander_get(&id)
    }

    /// Jump directly to arbitrary coordinates (e.g. clicking the minimap or an itinerary waypoint).
    pub fn wander_jump_coords_with(
        &self,
        lat: f64,
        lon: f64,
        label: Option<&str>,
        transport: Option<&dyn WanderTransport>,
    ) -> Result<VirtualPlace, TravelCraftError> {
        if !(-85.0..=85.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
            return Err(TravelCraftError::Invalid(
                "coordinates out of valid WGS84 range".into(),
            ));
        }
        let wiki = transport
            .and_then(|t| t.wiki_summary(label, lat, lon).ok())
            .flatten();
        let name = label
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .or_else(|| wiki.as_ref().map(|w| w.title.clone()))
            .unwrap_or_else(|| format!("Spot ({lat:.4}, {lon:.4})"));
        let description = wiki
            .as_ref()
            .map(|w| w.extract.clone())
            .unwrap_or_else(|| format!("Custom coordinates at {lat:.5}, {lon:.5}."));
        let wiki_url = wiki.as_ref().and_then(|w| w.wiki_url.clone());
        let image_url = wiki.as_ref().and_then(|w| w.thumbnail_url.clone());
        let now = Utc::now().timestamp();
        let id = format!(
            "spot-{}-{:x}",
            slugify_id(&name),
            (now as u64 ^ self.seq.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) & 0xFFFF
        );
        {
            let conn = self.lock();
            conn.execute(
                "INSERT INTO virtual_places (
                    id, name, query, country, category, lat, lon, heading, pitch, fov,
                    pano_id, description, wiki_url, image_url, starred, rating, visit_count,
                    notes, is_preset, created_at, updated_at
                ) VALUES (?1, ?2, ?3, 'Custom', 'Spot', ?4, ?5, 0.0, 0.0, 90.0, NULL, ?6, ?7, ?8, 0, 0, 1, '', 0, ?9, ?9)",
                params![id, name, name, lat, lon, description, wiki_url, image_url, now],
            )
            .map_err(db_err)?;
        }
        self.wander_get(&id)
    }

    /// Fetch a Street View frame (Google Street View if key is set, else KartaView, else Wikimedia).
    pub fn wander_fetch_view_with(
        &self,
        place: &VirtualPlace,
        heading: f64,
        pitch: f64,
        fov: f64,
        transport: &dyn WanderTransport,
    ) -> Result<StreetViewFrame, TravelCraftError> {
        let h = heading.rem_euclid(360.0);
        let p = pitch.clamp(-85.0, 85.0);
        let f = fov.clamp(20.0, 120.0);

        if let Some(api_key) = self.google_maps_api_key() {
            if let Ok(Some((pano_id, plat, plon))) =
                transport.google_streetview_meta(place.lat, place.lon, &api_key)
            {
                let pid = if pano_id.is_empty() {
                    place.pano_id.as_deref()
                } else {
                    Some(pano_id.as_str())
                };
                if let Ok(bytes) =
                    transport.google_streetview_image(plat, plon, pid, h, p, f, &api_key)
                {
                    return Ok(StreetViewFrame {
                        meta: StreetViewFrameMeta {
                            source: "google-streetview".into(),
                            mime_type: "image/jpeg".into(),
                            byte_len: bytes.len(),
                            pano_id: pid.map(ToString::to_string),
                            lat: plat,
                            lon: plon,
                            heading: h,
                            pitch: p,
                            fov: f,
                            attribution: "Google Street View (live, not cached)".into(),
                        },
                        bytes,
                    });
                }
            }
        }

        if let Ok(Some((kv_url, klat, klon))) = transport.kartaview_nearby(place.lat, place.lon) {
            let cache_key = format!("kv:{kv_url}");
            if let Ok((bytes, mime)) =
                self.fetch_cached_media_with(&cache_key, &kv_url, "kartaview", transport)
            {
                return Ok(StreetViewFrame {
                    meta: StreetViewFrameMeta {
                        source: "kartaview".into(),
                        mime_type: mime,
                        byte_len: bytes.len(),
                        pano_id: None,
                        lat: klat,
                        lon: klon,
                        heading: h,
                        pitch: p,
                        fov: f,
                        attribution: "KartaView (CC-BY-SA, cached)".into(),
                    },
                    bytes,
                });
            }
        }

        // Wikimedia / Wikipedia thumbnail fallback
        let mut img_url = place.image_url.clone();
        if img_url.is_none() {
            let hint = place
                .wiki_url
                .as_deref()
                .and_then(|u| u.rsplit('/').next())
                .or(Some(place.name.as_str()));
            if let Ok(Some(summary)) = transport.wiki_summary(hint, place.lat, place.lon) {
                img_url = summary.thumbnail_url.clone();
                if let Some(ref url) = img_url {
                    let _ = self.lock().execute(
                        "UPDATE virtual_places SET image_url = ?1 WHERE id = ?2",
                        params![url, place.id],
                    );
                }
            }
        }

        if let Some(url) = img_url {
            let cache_key = format!("wiki:{url}");
            let (bytes, mime) =
                self.fetch_cached_media_with(&cache_key, &url, "wikimedia", transport)?;
            return Ok(StreetViewFrame {
                meta: StreetViewFrameMeta {
                    source: "wikimedia".into(),
                    mime_type: mime,
                    byte_len: bytes.len(),
                    pano_id: None,
                    lat: place.lat,
                    lon: place.lon,
                    heading: h,
                    pitch: p,
                    fov: f,
                    attribution: "Wikimedia Commons / Wikipedia (cached)".into(),
                },
                bytes,
            });
        }

        Err(TravelCraftError::Offline(
            "No street-level or Wikimedia imagery available at this location. Configure a Google Maps API key in Settings for full Street View coverage.".into(),
        ))
    }

    /// Fetch non-Google media (Wikimedia / KartaView) with durable SQLite caching.
    pub fn fetch_cached_media_with(
        &self,
        cache_key: &str,
        url: &str,
        source: &str,
        transport: &dyn WanderTransport,
    ) -> Result<(Vec<u8>, String), TravelCraftError> {
        {
            let conn = self.lock();
            if let Some((bytes, mime)) = conn
                .query_row(
                    "SELECT bytes, mime_type FROM media_cache WHERE cache_key = ?1",
                    params![cache_key],
                    |row| Ok((row.get::<_, Vec<u8>>(0)?, row.get::<_, String>(1)?)),
                )
                .optional()
                .map_err(db_err)?
            {
                return Ok((bytes, mime));
            }
        }

        let (bytes, mime) = transport.fetch_bytes(url)?;
        let now = Utc::now().timestamp();
        {
            let conn = self.lock();
            let _ = conn.execute(
                "INSERT OR REPLACE INTO media_cache (cache_key, mime_type, bytes, source, fetched_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![cache_key, mime, bytes, source, now],
            );
        }
        Ok((bytes, mime))
    }

    /// Synchronous offline lookup for a previously cached place photo in SQLite.
    pub fn cached_place_photo(
        &self,
        place_id: &str,
    ) -> Result<Option<(Vec<u8>, String, String)>, TravelCraftError> {
        let cache_key = format!("place-photo:{place_id}");
        let conn = self.lock();
        conn.query_row(
            "SELECT bytes, mime_type, source FROM media_cache WHERE cache_key = ?1",
            params![cache_key],
            |row| {
                Ok((
                    row.get::<_, Vec<u8>>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            },
        )
        .optional()
        .map_err(db_err)
    }

    /// Fetch and cache a Wikimedia (or KartaView fallback) thumbnail for an arbitrary named landmark.
    pub fn fetch_place_photo_with(
        &self,
        place_id: &str,
        title_hint: &str,
        lat: f64,
        lon: f64,
        transport: &dyn WanderTransport,
    ) -> Result<Option<(Vec<u8>, String, String)>, TravelCraftError> {
        if let Some(hit) = self.cached_place_photo(place_id)? {
            return Ok(Some(hit));
        }
        let cache_key = format!("place-photo:{place_id}");
        let summary = transport.wiki_summary(Some(title_hint), lat, lon)?;
        let extract = summary
            .as_ref()
            .map(|s| s.extract.clone())
            .unwrap_or_default();
        let img_url = summary.and_then(|s| s.thumbnail_url).or_else(|| {
            transport
                .kartaview_nearby(lat, lon)
                .ok()
                .flatten()
                .map(|(u, _, _)| u)
        });
        let Some(url) = img_url else {
            return Ok(None);
        };
        let (bytes, mime) = transport.fetch_bytes(&url)?;
        let now = Utc::now().timestamp();
        {
            let conn = self.lock();
            let _ = conn.execute(
                "INSERT OR REPLACE INTO media_cache (cache_key, mime_type, bytes, source, fetched_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![cache_key, mime, bytes, extract, now],
            );
        }
        Ok(Some((bytes, mime, extract)))
    }
}
