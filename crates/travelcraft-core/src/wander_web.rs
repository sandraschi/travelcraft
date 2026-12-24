//! On-demand local HTTP server for the Virtual Travel ("Wander") Web / Pico WebXR viewer.
//!
//! No port is opened at application startup. The server starts only when the user
//! explicitly clicks "Open in Browser / Pico VR", binds to an OS-assigned ephemeral
//! port on `127.0.0.1` (or `0.0.0.0` when the user enables the LAN toggle for a Pico
//! headset), and stops cleanly when dropped or stopped.

use std::io::{BufRead, BufReader, Write};
use std::net::{IpAddr, TcpListener, TcpStream, UdpSocket};
use std::path::PathBuf;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::wander::{LiveWanderTransport, WanderFilter, WanderSort};
use crate::{TravelCraftEngine, TravelCraftError};

/// Running handle for the on-demand Virtual Travel web/WebXR server.
pub struct WanderWebServer {
    pub port: u16,
    pub local_url: String,
    pub lan_url: Option<String>,
    pub lan_enabled: bool,
    stop_tx: Option<Sender<()>>,
    join: Option<JoinHandle<()>>,
}

impl WanderWebServer {
    /// Start the server on an ephemeral port. Opens `db_path` (or in-memory if None).
    pub fn start(db_path: Option<PathBuf>, lan: bool) -> Result<Self, TravelCraftError> {
        let bind_addr = if lan { "0.0.0.0:0" } else { "127.0.0.1:0" };
        let listener = TcpListener::bind(bind_addr)
            .map_err(|e| TravelCraftError::Store(format!("wander web bind failed: {e}")))?;
        listener
            .set_nonblocking(true)
            .map_err(|e| TravelCraftError::Store(format!("wander web nonblocking: {e}")))?;
        let port = listener
            .local_addr()
            .map_err(|e| TravelCraftError::Store(format!("wander web local_addr: {e}")))?
            .port();
        let local_url = format!("http://127.0.0.1:{port}/");
        let lan_url = if lan {
            detect_lan_ip().map(|ip| format!("http://{ip}:{port}/"))
        } else {
            None
        };

        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let join = thread::spawn(move || loop {
            if stop_rx.try_recv().is_ok() {
                break;
            }
            match listener.accept() {
                Ok((stream, _)) => {
                    let db = db_path.clone();
                    thread::spawn(move || {
                        let _ = handle_connection(stream, db);
                    });
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(60));
                }
                Err(_) => break,
            }
        });

        Ok(Self {
            port,
            local_url,
            lan_url,
            lan_enabled: lan,
            stop_tx: Some(stop_tx),
            join: Some(join),
        })
    }

    pub fn stop(&mut self) {
        if let Some(tx) = self.stop_tx.take() {
            let _ = tx.send(());
        }
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }
}

impl Drop for WanderWebServer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn detect_lan_ip() -> Option<IpAddr> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    // No packet is sent on UDP connect; OS picks the outbound interface IP.
    sock.connect("192.0.2.1:80").ok()?;
    let ip = sock.local_addr().ok()?.ip();
    if ip.is_loopback() {
        None
    } else {
        Some(ip)
    }
}

fn open_engine(db_path: Option<PathBuf>) -> Result<TravelCraftEngine, TravelCraftError> {
    match db_path {
        Some(p) => TravelCraftEngine::open(p),
        None => TravelCraftEngine::new_in_memory(),
    }
}

fn handle_connection(mut stream: TcpStream, db_path: Option<PathBuf>) -> std::io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut req_line = String::new();
    if reader.read_line(&mut req_line)? == 0 {
        return Ok(());
    }
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let raw_target = parts.next().unwrap_or("/");
    let (path, query_str) = match raw_target.split_once('?') {
        Some((p, q)) => (p, q),
        None => (raw_target, ""),
    };

    // Drain headers
    let mut header_line = String::new();
    loop {
        header_line.clear();
        if reader.read_line(&mut header_line)? == 0 || header_line.trim().is_empty() {
            break;
        }
    }

    let engine = match open_engine(db_path) {
        Ok(e) => e,
        Err(e) => {
            return write_json(
                &mut stream,
                "500 Internal Server Error",
                &format!(r#"{{"error":"{}"}}"#, escape_json(&e.to_string())),
            );
        }
    };

    match (method, path) {
        ("GET", "/") => write_html(&mut stream, WANDER_HTML),
        ("GET", "/api/config") => {
            let key = engine.google_maps_api_key();
            let body = serde_json::json!({
                "has_google_key": key.is_some(),
                "google_key": key,
            })
            .to_string();
            write_json(&mut stream, "200 OK", &body)
        }
        ("GET", "/api/active") => {
            let active = engine
                .wander_active_id()
                .and_then(|id| engine.wander_get(&id).ok())
                .or_else(|| {
                    engine
                        .wander_list(WanderFilter::All, WanderSort::Rating)
                        .ok()
                        .and_then(|v| v.into_iter().next())
                });
            match active {
                Some(place) => {
                    let body = serde_json::to_string(&place).unwrap_or_else(|_| "{}".into());
                    write_json(&mut stream, "200 OK", &body)
                }
                None => write_json(&mut stream, "404 Not Found", r#"{"error":"no places"}"#),
            }
        }
        ("POST", "/api/active") | ("GET", "/api/set_active") => {
            let id = query_param(query_str, "id").unwrap_or_default();
            if id.is_empty() {
                return write_json(&mut stream, "400 Bad Request", r#"{"error":"missing id"}"#);
            }
            match engine
                .wander_set_active_id(&id)
                .and_then(|()| engine.wander_get(&id))
            {
                Ok(place) => {
                    let body = serde_json::to_string(&place).unwrap_or_else(|_| "{}".into());
                    write_json(&mut stream, "200 OK", &body)
                }
                Err(e) => write_json(
                    &mut stream,
                    "400 Bad Request",
                    &format!(r#"{{"error":"{}"}}"#, escape_json(&e.to_string())),
                ),
            }
        }
        ("GET", "/api/places") => {
            let filter =
                WanderFilter::parse(query_param(query_str, "filter").as_deref().unwrap_or("all"));
            let sort = WanderSort::parse(
                query_param(query_str, "sort")
                    .as_deref()
                    .unwrap_or("rating"),
            );
            match engine.wander_list(filter, sort) {
                Ok(list) => {
                    let body = serde_json::to_string(&list).unwrap_or_else(|_| "[]".into());
                    write_json(&mut stream, "200 OK", &body)
                }
                Err(e) => write_json(
                    &mut stream,
                    "500 Internal Server Error",
                    &format!(r#"{{"error":"{}"}}"#, escape_json(&e.to_string())),
                ),
            }
        }
        ("GET", "/api/random") => match engine.wander_random(None) {
            Ok(place) => {
                let body = serde_json::to_string(&place).unwrap_or_else(|_| "{}".into());
                write_json(&mut stream, "200 OK", &body)
            }
            Err(e) => write_json(
                &mut stream,
                "404 Not Found",
                &format!(r#"{{"error":"{}"}}"#, escape_json(&e.to_string())),
            ),
        },
        ("GET", "/api/jump") => {
            let q = query_param(query_str, "q").unwrap_or_default();
            match LiveWanderTransport::new().and_then(|t| engine.wander_jump_query_with(&q, &t)) {
                Ok(place) => {
                    let body = serde_json::to_string(&place).unwrap_or_else(|_| "{}".into());
                    write_json(&mut stream, "200 OK", &body)
                }
                Err(e) => write_json(
                    &mut stream,
                    "400 Bad Request",
                    &format!(r#"{{"error":"{}"}}"#, escape_json(&e.to_string())),
                ),
            }
        }
        ("POST", "/api/star") | ("GET", "/api/star") => {
            let id = query_param(query_str, "id").unwrap_or_default();
            let starred = query_param(query_str, "starred")
                .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
                .unwrap_or(true);
            match engine.wander_star(&id, starred) {
                Ok(place) => {
                    let body = serde_json::to_string(&place).unwrap_or_else(|_| "{}".into());
                    write_json(&mut stream, "200 OK", &body)
                }
                Err(e) => write_json(
                    &mut stream,
                    "400 Bad Request",
                    &format!(r#"{{"error":"{}"}}"#, escape_json(&e.to_string())),
                ),
            }
        }
        ("POST", "/api/rate") | ("GET", "/api/rate") => {
            let id = query_param(query_str, "id").unwrap_or_default();
            let rating = query_param(query_str, "rating")
                .and_then(|v| v.parse::<u8>().ok())
                .unwrap_or(0);
            match engine.wander_rate(&id, rating) {
                Ok(place) => {
                    let body = serde_json::to_string(&place).unwrap_or_else(|_| "{}".into());
                    write_json(&mut stream, "200 OK", &body)
                }
                Err(e) => write_json(
                    &mut stream,
                    "400 Bad Request",
                    &format!(r#"{{"error":"{}"}}"#, escape_json(&e.to_string())),
                ),
            }
        }
        ("GET", "/api/frame") => {
            let id = query_param(query_str, "id").unwrap_or_default();
            let heading = query_param(query_str, "heading")
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(0.0);
            let pitch = query_param(query_str, "pitch")
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(0.0);
            let fov = query_param(query_str, "fov")
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(90.0);
            let res = engine.wander_get(&id).and_then(|place| {
                let transport = LiveWanderTransport::new()?;
                engine.wander_fetch_view_with(&place, heading, pitch, fov, &transport)
            });
            match res {
                Ok(frame) => {
                    let head = format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nX-TravelCraft-Source: {}\r\nConnection: close\r\n\r\n",
                        frame.meta.mime_type,
                        frame.bytes.len(),
                        frame.meta.source
                    );
                    stream.write_all(head.as_bytes())?;
                    stream.write_all(&frame.bytes)
                }
                Err(e) => write_json(
                    &mut stream,
                    "404 Not Found",
                    &format!(r#"{{"error":"{}"}}"#, escape_json(&e.to_string())),
                ),
            }
        }
        _ => write_json(&mut stream, "404 Not Found", r#"{"error":"not found"}"#),
    }
}

fn write_html(stream: &mut TcpStream, body: &str) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body.as_bytes())
}

fn write_json(stream: &mut TcpStream, status: &str, body: &str) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body.as_bytes())
}

fn escape_json(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(pct_decode(v));
            }
        }
    }
    None
}

fn pct_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes.get(i) {
            Some(b'+') => {
                out.push(b' ');
                i += 1;
            }
            Some(b'%') if i + 2 < bytes.len() => {
                let hi = bytes.get(i + 1).copied().unwrap_or(b'0');
                let lo = bytes.get(i + 2).copied().unwrap_or(b'0');
                let hex = [hi, lo];
                if let Ok(s_hex) = std::str::from_utf8(&hex) {
                    if let Ok(val) = u8::from_str_radix(s_hex, 16) {
                        out.push(val);
                        i += 3;
                        continue;
                    }
                }
                out.push(b'%');
                i += 1;
            }
            Some(&b) => {
                out.push(b);
                i += 1;
            }
            None => break,
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

const WANDER_HTML: &str = r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>TravelCraft Wander (Street View + Pico WebXR)</title>
<style>
  * { box-sizing: border-box; }
  body { margin: 0; font-family: system-ui, -apple-system, sans-serif; background: #050810; color: #fff; display: flex; height: 100vh; overflow: hidden; }
  #sidebar { width: 320px; background: #0e1422; border-right: 1px solid #2b3c5e; display: flex; flex-direction: column; }
  #top { padding: 12px; border-bottom: 1px solid #2b3c5e; }
  #top h1 { margin: 0 0 8px 0; font-size: 18px; color: #ffcd69; }
  .row { display: flex; gap: 6px; margin-bottom: 6px; }
  input { flex: 1; padding: 8px; background: #050810; color: #fff; border: 1px solid #5a82b9; border-radius: 6px; }
  button { padding: 8px 10px; background: #1d2d4a; color: #fff; border: 1px solid #5a82b9; border-radius: 6px; cursor: pointer; font-weight: 600; }
  button:hover { background: #2d4470; }
  button.gold { background: #b88418; color: #050810; border-color: #ffcd69; }
  #list { flex: 1; overflow-y: auto; padding: 8px; }
  .item { padding: 10px; border: 1px solid #22304c; border-radius: 8px; margin-bottom: 8px; cursor: pointer; background: #0a101d; }
  .item.active { border-color: #ffcd69; background: #162138; }
  .item-title { font-weight: 700; color: #fff; font-size: 14px; }
  .item-meta { font-size: 12px; color: #9ec0ea; margin-top: 3px; }
  #main { flex: 1; display: flex; flex-direction: column; position: relative; }
  #viewport { flex: 1; position: relative; background: #000; display: flex; align-items: center; justify-content: center; overflow: hidden; }
  #pano { width: 100%; height: 100%; }
  #fallback-img { max-width: 100%; max-height: 100%; object-fit: contain; display: none; }
  #hud { position: absolute; top: 12px; right: 12px; display: flex; gap: 6px; z-index: 10; }
  #info { padding: 14px 18px; background: #0e1422; border-top: 1px solid #2b3c5e; display: flex; gap: 16px; align-items: flex-start; }
  #info-text { flex: 1; }
  #info-title { font-size: 18px; font-weight: 700; color: #ffcd69; margin: 0 0 4px 0; }
  #info-desc { margin: 0; font-size: 14px; color: #d0e4fc; line-height: 1.5; }
  #info-actions { display: flex; flex-direction: column; gap: 6px; min-width: 170px; }
  .stars button { padding: 4px 7px; font-size: 14px; }
  body.vr-mode #sidebar { display: none; }
  body.vr-mode #info { padding: 10px 16px; }
  body.vr-mode button { padding: 12px 16px; font-size: 16px; }
  #xr-canvas { width: 100%; height: 100%; display: none; }
  .badge { font-size: 12px; color: #82f5d2; }
</style>
</head>
<body>
<div id="sidebar">
  <div id="top">
    <h1>TravelCraft Wander</h1>
    <div class="row">
      <input id="q" placeholder="Hollabrunn Pfarrgasse 4, Machu Picchu..." />
      <button class="gold" onclick="jumpQuery()">Jump</button>
    </div>
    <div class="row">
      <button onclick="randomJump()">Surprise Me</button>
      <button onclick="setFilter('all')">All</button>
      <button onclick="setFilter('starred')">Starred</button>
      <button onclick="setFilter('presets')">Presets</button>
    </div>
  </div>
  <div id="list"></div>
</div>
<div id="main">
  <div id="viewport">
    <div id="pano"></div>
    <img id="fallback-img" alt="Destination view" />
    <canvas id="xr-canvas"></canvas>
    <div id="hud">
      <button id="mode-btn" class="gold" onclick="toggleViewerMode()">Switch to VR Layout</button>
      <button id="xr-btn" onclick="enterWebXR()">Enter Pico VR (WebXR)</button>
      <button onclick="prevPlace()">Prev</button>
      <button onclick="nextPlace()">Next</button>
      <button onclick="pan(-35)">Look Left</button>
      <button onclick="pan(35)">Look Right</button>
      <button onclick="toggleFullscreen()">Fullscreen</button>
    </div>
  </div>
  <div id="info">
    <div id="info-text">
      <h2 id="info-title">Select a destination</h2>
      <p id="info-desc">Choose a preset or enter any address in the world.</p>
      <div class="badge" id="info-meta"></div>
    </div>
    <div id="info-actions">
      <button id="star-btn" onclick="toggleStar()">Star</button>
      <div class="stars" id="stars"></div>
      <a id="wiki-link" href="#" target="_blank" style="color:#82f5d2;font-size:13px;display:none;">Open Wikipedia</a>
    </div>
  </div>
</div>
<script>
let places = [];
let current = null;
let filter = 'all';
let hasGoogle = false;
let panorama = null;
let heading = 0;
let vrMode = new URLSearchParams(window.location.search).get('mode') === 'vr';
let xrSession = null;

function applyViewerMode() {
  document.body.classList.toggle('vr-mode', vrMode);
  document.getElementById('mode-btn').textContent = vrMode ? 'Switch to Desktop Layout' : 'Switch to VR Layout';
}

function toggleViewerMode() {
  vrMode = !vrMode;
  applyViewerMode();
}

async function init() {
  applyViewerMode();
  const cfg = await (await fetch('/api/config')).json();
  hasGoogle = !!cfg.has_google_key;
  if (hasGoogle && cfg.google_key) {
    const s = document.createElement('script');
    s.src = 'https://maps.googleapis.com/maps/api/js?key=' + encodeURIComponent(cfg.google_key) + '&callback=onGoogleReady';
    s.async = true;
    document.head.appendChild(s);
  }
  await loadPlaces();
  try {
    const active = await (await fetch('/api/active')).json();
    if (active && active.id) {
      selectPlace(active, false);
    } else if (places.length > 0) {
      selectPlace(places[0], false);
    }
  } catch (_) {
    if (places.length > 0) selectPlace(places[0], false);
  }
  // Auto-follow Desktop selections when in VR mode (polls every 2.5s)
  setInterval(async () => {
    if (!vrMode) return;
    try {
      const active = await (await fetch('/api/active')).json();
      if (active && active.id && (!current || current.id !== active.id)) {
        selectPlace(active, false);
      }
    } catch (_) {}
  }, 2500);
}

window.onGoogleReady = function() {
  if (current) showView(current);
};

async function loadPlaces() {
  places = await (await fetch('/api/places?filter=' + encodeURIComponent(filter))).json();
  const list = document.getElementById('list');
  list.innerHTML = '';
  for (const p of places) {
    const div = document.createElement('div');
    div.className = 'item' + (current && current.id === p.id ? ' active' : '');
    const star = p.starred ? '[*] ' : '';
    const rating = p.rating > 0 ? ' | ' + p.rating + '/5' : '';
    div.innerHTML = '<div class="item-title">' + star + esc(p.name) + '</div>' +
      '<div class="item-meta">' + esc(p.country) + ' - ' + esc(p.category) + rating + '</div>';
    div.onclick = () => selectPlace(p);
    list.appendChild(div);
  }
}

function selectPlace(p, syncActive = true) {
  current = p;
  heading = p.heading || 0;
  if (syncActive && p && p.id) {
    fetch('/api/active?id=' + encodeURIComponent(p.id), { method: 'POST' }).catch(() => {});
  }
  document.getElementById('info-title').textContent = p.name;
  document.getElementById('info-desc').textContent = p.description;
  document.getElementById('info-meta').textContent =
    p.country + ' | ' + p.lat.toFixed(5) + ', ' + p.lon.toFixed(5) + ' | Visits: ' + p.visit_count;
  document.getElementById('star-btn').textContent = p.starred ? 'Starred (click to unstar)' : 'Star Destination';
  const wl = document.getElementById('wiki-link');
  if (p.wiki_url) { wl.href = p.wiki_url; wl.style.display = 'inline'; } else { wl.style.display = 'none'; }
  const stars = document.getElementById('stars');
  stars.innerHTML = '';
  for (let i = 1; i <= 5; i++) {
    const b = document.createElement('button');
    b.textContent = i <= p.rating ? '★' : '☆';
    b.onclick = () => ratePlace(i);
    stars.appendChild(b);
  }
  loadPlaces();
  showView(p);
}

function showView(p) {
  const panoDiv = document.getElementById('pano');
  const img = document.getElementById('fallback-img');
  if (hasGoogle && window.google && window.google.maps) {
    panoDiv.style.display = 'block';
    img.style.display = 'none';
    const pos = { lat: p.lat, lng: p.lon };
    if (!panorama) {
      panorama = new google.maps.StreetViewPanorama(panoDiv, {
        position: pos,
        pov: { heading: heading, pitch: p.pitch || 0 },
        zoom: 1,
        addressControl: true,
        linksControl: true,
      });
    } else {
      panorama.setPosition(pos);
      panorama.setPov({ heading: heading, pitch: p.pitch || 0 });
    }
  } else {
    panoDiv.style.display = 'none';
    img.style.display = 'block';
    img.src = '/api/frame?id=' + encodeURIComponent(p.id) + '&heading=' + heading + '&pitch=' + (p.pitch || 0) + '&fov=90&t=' + Date.now();
  }
}

function pan(delta) {
  heading = (heading + delta + 360) % 360;
  if (panorama) {
    const pov = panorama.getPov();
    panorama.setPov({ heading: (pov.heading + delta + 360) % 360, pitch: pov.pitch });
  } else if (current) {
    showView(current);
  }
}

async function jumpQuery() {
  const q = document.getElementById('q').value.trim();
  if (!q) return;
  const r = await fetch('/api/jump?q=' + encodeURIComponent(q));
  const data = await r.json();
  if (data.error) { alert(data.error); return; }
  selectPlace(data);
}

async function randomJump() {
  const data = await (await fetch('/api/random')).json();
  if (!data.error) selectPlace(data);
}

async function toggleStar() {
  if (!current) return;
  const next = !current.starred;
  const data = await (await fetch('/api/star?id=' + encodeURIComponent(current.id) + '&starred=' + next, { method: 'POST' })).json();
  if (!data.error) selectPlace(data);
}

async function ratePlace(r) {
  if (!current) return;
  const data = await (await fetch('/api/rate?id=' + encodeURIComponent(current.id) + '&rating=' + r, { method: 'POST' })).json();
  if (!data.error) selectPlace(data);
}

function setFilter(f) { filter = f; loadPlaces(); }
function nextPlace() {
  if (!places.length) return;
  const idx = current ? places.findIndex(p => p.id === current.id) : -1;
  selectPlace(places[(idx + 1) % places.length]);
}
function prevPlace() {
  if (!places.length) return;
  const idx = current ? places.findIndex(p => p.id === current.id) : 0;
  selectPlace(places[(idx - 1 + places.length) % places.length]);
}
async function enterWebXR() {
  if (!navigator.xr) {
    vrMode = true;
    applyViewerMode();
    toggleFullscreen();
    document.getElementById('info-meta').textContent = 'WebXR API not present in this browser - switched to VR Theater Fullscreen.';
    return;
  }
  const supported = await navigator.xr.isSessionSupported('immersive-vr').catch(() => false);
  if (!supported) {
    vrMode = true;
    applyViewerMode();
    toggleFullscreen();
    document.getElementById('info-meta').textContent = 'No VR headset detected - switched to VR Theater Fullscreen.';
    return;
  }
  try {
    if (xrSession) { await xrSession.end(); xrSession = null; return; }
    const canvas = document.getElementById('xr-canvas');
    canvas.style.display = 'block';
    const gl = canvas.getContext('webgl2', { xrCompatible: true }) || canvas.getContext('webgl', { xrCompatible: true });
    if (!gl) { toggleFullscreen(); return; }
    xrSession = await navigator.xr.requestSession('immersive-vr');
    xrSession.addEventListener('end', () => { xrSession = null; canvas.style.display = 'none'; });
    xrSession.addEventListener('select', () => { nextPlace(); });
    await xrSession.updateRenderState({ baseLayer: new XRWebGLLayer(xrSession, gl) });
    const refSpace = await xrSession.requestReferenceSpace('local');
    const onFrame = (t, frame) => {
      if (!xrSession) return;
      xrSession.requestAnimationFrame(onFrame);
      const pose = frame.getViewerPose(refSpace);
      if (!pose) return;
      const layer = xrSession.renderState.baseLayer;
      gl.bindFramebuffer(gl.FRAMEBUFFER, layer.framebuffer);
      gl.clearColor(0.02, 0.03, 0.06, 1.0);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
    };
    xrSession.requestAnimationFrame(onFrame);
  } catch (e) {
    document.getElementById('info-meta').textContent = 'WebXR start failed (' + e.message + ') - use Pico Browser Curved Theater Fullscreen.';
    toggleFullscreen();
  }
}
function toggleFullscreen() {
  const el = document.getElementById('viewport');
  if (!document.fullscreenElement) el.requestFullscreen().catch(() => {});
  else document.exitFullscreen().catch(() => {});
}
function esc(s) {
  return String(s || '').replace(/[&<>"]/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
}
document.getElementById('q').addEventListener('keydown', e => { if (e.key === 'Enter') jumpQuery(); });
init();
</script>
</body>
</html>
"##;
