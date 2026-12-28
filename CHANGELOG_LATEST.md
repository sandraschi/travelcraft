# TravelCraft v0.4.0 (2026-12-28)

## Virtual Travel, 500 Places Atlas & Auto-Loading Photos
- **Virtual Travel ("Wander")**: curated global presets, arbitrary address teleportation (Nominatim/Photon + Google Geocoding fallback), hybrid Street View (Google Street View via optional API key + keyless KartaView/Wikimedia fallback), starring, 1-5 ranking, notes, `travel_wander` MCP tool, CLI `wander` subcommand, and 3-way viewer mode switcher (`Desktop (egui)` / `Browser (60fps)` / `Pico VR (LAN)` with live `/api/active` Desktop-to-Pico sync).
- **500 Places You Must See Before You Transmigrate**: complete 500/500 curated atlas across 10 thematic wings (50 per wing), synced with SQLite starring/ranking/seen state and one-click Street View / VR teleport.
- **Auto-Loading `PhotoVault`**: shared background photo loader with instant SQLite `media_cache` offline lookup and Wikimedia + geosearch + KartaView fallback across the 500 Places Atlas, Cartridge Studio (country/city hero + waypoint thumbnails), Waypoint Dossier, Stay-Length Itineraries, and Virtual Travel.

## Offline GTFS Mapping, A-to-B Routing & Near-Real-Time Vehicles
- **Street Map GTFS Overlay**: load any local GTFS `.zip` or folder via `giscraft-core` (or one-click download of verified Vienna Wiener Linien OGD GTFS into `<data_dir>/gtfs`), rendering colored route polylines and clickable transit stops directly on OSM tiles.
- **A-to-B Offline Transit Routing**: real multi-leg public transport routing (`giscraft_core::transit::TransitNet`) between city places with highlighted map legs and step-by-step departure/arrival cards.
- **Near-Real-Time Interpolated GTFS Vehicles**: directional line-colored vehicle badges glide along routes based on GTFS stop-to-stop departure and next-station arrival times, with hover ETA tooltips (`Next: <station> in Xm Ys (HH:MM)`).
- **Click-a-Stop Departure Board**: instant offline GTFS scheduled departures plus live companion departures when `publictransport-mcp` or `gtfs-mcp` is connected under Settings -> Connections.

## Cartridges, Maps, Editorial Dossier & Itineraries
- **16 Built-In Cartridges (7 Countries + 9 Cities)**: added Germany (`de`) + Berlin (`de-berlin`), China (`cn`) + Shenzhen (`cn-shenzhen`), Vienna (`at-vienna`), and Tokyo (`jp-tokyo`), with non-destructive first-start install and `restore`.
- **Unified Street Map, Trip Board & Chrono-Map**: real OpenStreetMap slippy tiles on the Chrono-Map (`chrono_map.rs`) and full editorial Waypoint Dossier (`waypoint_view.rs`).
- **Fixed Geographic Itineraries**: 25 km complete-linkage daily clustering, leg-by-leg travel times, opt-in live Google Routes API v2 transit/walk enrichment, and cached waypoint photos.

## Craft UI Standards, 11 Skins & Full 7-Locale i18n
- **Craft Welcome Screen** (3-3-1 pattern) with live readiness pills, startup toggle, and in-app Google Maps API Key setup guide.
- **11 WCAG 4.5:1 AA Skins** (`skins.rs`), persisted `View -> Show Sidebar` / `Show Top Tab Bar` toggles, and collapsible sidebar sections.
- **Full 7-Locale i18n** (`En`, `De`, `Fr`, `Es`, `Ja`, `Ko`, `Zh`): translated menus, tabs, sidebar, all UI text pages (`i18n_pages.rs`), and pre-baked offline static translation bundles (`packs_i18n/*.json`) covering both Country Editions, all 17 Chrono-Waypoints, all 10 Knowledge Tree branches, and all 16 built-in Cartridges.
