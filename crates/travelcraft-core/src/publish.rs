//! Looking up a sight by name and publishing its page to an Intel Hub.
//!
//! One path for the CLI and the desktop app. An unknown sight is an error: another sight is
//! never published in its place.

use crate::fleet::HttpReply;
use crate::{TravelCraftEngine, TravelCraftError};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;
use travelcraft_baedeker::{BaedekerCatalog, SightHit, SightKind};

/// Settings key for the hub address. Empty or missing means publishing is off.
pub const INTEL_HUB_SETTING: &str = "intel_hub_url";

/// Transport seam so tests never need a hub.
pub trait HubTransport {
    fn post_json(&self, url: &str, body: &Value) -> Result<HttpReply, TravelCraftError>;
}

/// Blocking HTTP to a real hub.
pub struct HttpHub {
    client: reqwest::blocking::Client,
}

impl HttpHub {
    pub fn new() -> Result<Self, TravelCraftError> {
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(15))
            .connect_timeout(Duration::from_secs(3))
            .build()
            .map_err(|e| TravelCraftError::Offline(format!("http client: {e}")))?;
        Ok(Self { client })
    }
}

impl HubTransport for HttpHub {
    fn post_json(&self, url: &str, body: &Value) -> Result<HttpReply, TravelCraftError> {
        let resp = self
            .client
            .post(url)
            .json(body)
            .send()
            .map_err(|e| TravelCraftError::Offline(format!("hub not reachable: {e}")))?;
        let status = resp.status().as_u16();
        let body = resp
            .text()
            .map_err(|e| TravelCraftError::Protocol(format!("read hub answer: {e}")))?;
        Ok(HttpReply { status, body })
    }
}

/// What the hub confirmed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublishReceipt {
    pub title: String,
    pub hub_url: String,
    pub url_path: Option<String>,
}

/// A finished page, ready to send from any thread.
#[derive(Debug, Clone)]
pub struct Publication {
    pub title: String,
    pub body: Value,
}

/// Sends a prepared page. Succeeds only when the hub answers 2xx with JSON.
pub fn send_publication(
    transport: &dyn HubTransport,
    hub_url: &str,
    page: &Publication,
) -> Result<PublishReceipt, TravelCraftError> {
    let hub = hub_url.trim().trim_end_matches('/');
    if !(hub.starts_with("http://") || hub.starts_with("https://")) {
        return Err(TravelCraftError::Invalid(format!(
            "hub address must start with http:// or https://, got '{hub}'"
        )));
    }
    let reply = transport.post_json(&format!("{hub}/api/reports/publish"), &page.body)?;
    if !(200..300).contains(&reply.status) {
        return Err(TravelCraftError::Protocol(format!(
            "hub answered HTTP {}",
            reply.status
        )));
    }
    let answer: Value = serde_json::from_str(&reply.body).map_err(|_| {
        TravelCraftError::Protocol(format!("{hub} answered, but not like an Intel Hub"))
    })?;
    Ok(PublishReceipt {
        title: page.title.clone(),
        hub_url: hub.to_string(),
        url_path: answer
            .get("url_path")
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

impl TravelCraftEngine {
    /// Finds a sight by hint ("caravaggio"), waypoint id, or part of its name.
    /// Never falls back to the nearest or a default sight.
    pub fn find_sight(&self, about: &str) -> Result<SightHit, TravelCraftError> {
        let wanted = about.trim().to_lowercase();
        if wanted.chars().count() < 3 {
            return Err(TravelCraftError::NoSight);
        }
        // Null Island: no sight is within reach, so only the hint can match.
        if let Some(hit) = BaedekerCatalog::identify_sight(0.0, 0.0, &wanted) {
            return Ok(hit);
        }
        let all = BaedekerCatalog::all_waypoints();
        let found = all
            .iter()
            .find(|(_, w)| w.id.to_lowercase() == wanted)
            .map(|hit| vec![hit])
            .unwrap_or_else(|| {
                all.iter()
                    .filter(|(_, w)| w.name.to_lowercase().contains(&wanted))
                    .collect()
            });
        match found.as_slice() {
            [] => Err(TravelCraftError::NoSight),
            [(country, w)] => Ok(SightHit {
                id: w.id.clone(),
                name: w.name.clone(),
                kind: SightKind::Landmark,
                country_code: country.clone(),
                lat: w.lat,
                lon: w.lon,
                distance_m: 0.0,
                confidence: 1.0,
                headline: w.name.clone(),
                body: w.historic_narrative.clone(),
                practical: w.visitor_info.clone(),
            }),
            many => Err(TravelCraftError::Invalid(format!(
                "'{about}' matches several sights: {}",
                many.iter()
                    .map(|(_, w)| w.id.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ))),
        }
    }

    /// Builds the page for one sight. No network.
    pub fn sight_publication(&self, sight: &SightHit) -> Publication {
        let title = format!("TravelCraft - {}", sight.name);
        Publication {
            body: json!({
                "title": &title,
                "source": "travelcraft",
                "html": self.sight_page_html(sight),
                "summary": &sight.headline,
                "tags": ["travelcraft", "fleet"],
            }),
            title,
        }
    }

    pub fn publish_sight_with(
        &self,
        transport: &dyn HubTransport,
        hub_url: &str,
        sight: &SightHit,
    ) -> Result<PublishReceipt, TravelCraftError> {
        send_publication(transport, hub_url, &self.sight_publication(sight))
    }

    /// Mobile-first dossier page (large type, ultra contrast, iPad-friendly).
    pub fn sight_page_html(&self, sight: &SightHit) -> String {
        let ctx = self.sight_chat_context(sight);
        let mut itin = String::new();
        for days in [1u32, 3, 7] {
            let cc = sight.country_code.as_str();
            if let Ok(plan) = self.plan_itinerary(cc, days) {
                itin.push_str(&format!(
                    "<h3>{days}-day ({})</h3><ul>",
                    escape_html(&plan.pace_label)
                ));
                for d in &plan.days {
                    itin.push_str(&format!(
                        "<li><b>Day {}:</b> {}</li>",
                        d.day,
                        escape_html(
                            &d.waypoint_ids
                                .iter()
                                .take(4)
                                .cloned()
                                .collect::<Vec<_>>()
                                .join(", ")
                        )
                    ));
                }
                itin.push_str("</ul>");
            }
        }
        format!(
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">\
        <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
        <title>{}</title>\
        <style>body{{background:#050810;color:#fff;font-family:system-ui,sans-serif;margin:0;padding:20px;font-size:19px;line-height:1.6}}h1{{font-size:32px;color:#ffcd69}}h2{{font-size:24px;color:#82f5d2}}h3{{font-size:21px;color:#ffcd69}}.card{{background:#0e1422;border:2px solid #5a82b9;border-radius:10px;padding:16px;margin:14px 0}}.meta{{color:#d0e4fc;font-size:16px}}a{{color:#ffcd69}}</style>\
        </head><body><h1>{}</h1><p class=\"meta\">{}</p>\
        <div class=\"card\"><h2>Why it matters</h2><p>{}</p></div>\
        <div class=\"card\"><h2>Practical</h2><p>{}</p></div>\
        <div class=\"card\"><h2>Map (qgiscraft)</h2><p>{}</p></div>\
        <div class=\"card\"><h2>Transit (GTFS snapshot)</h2><p>{}</p></div>\
        <div class=\"card\"><h2>Stay itineraries</h2>{}</div>\
        <p class=\"meta\">Offline field-guide blob + giscraft map + gtfs-mcp transit snapshot. Live: chat in the TravelCraft desktop app (Sight Chat tab).</p>\
        </body></html>",
        escape_html(&sight.name),
        escape_html(&sight.name),
        escape_html(&sight.headline),
        escape_html(&ctx.info_body),
        escape_html(&sight.practical),
        escape_html(&ctx.map_blob),
        escape_html(&ctx.transit_blob),
        itin,
    )
    }
}

/// Escape for the small built-in HTML pages.
pub fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
