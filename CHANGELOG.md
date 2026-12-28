# Changelog

## Next (after 0.3.0)

- Every installed country and city can be planned, routed and inspected, by code (IT), id (it-venice) or name (Venice, Wien). A country plan also uses the stops of its cities, so 14 days in Austria now reach Salzburg. New built-in cartridges for Vienna and Tokyo, from the places already in the catalogue. Tokyo has only Nihonbashi so far.
- The street map, trip board and country sketch follow the cartridges: every installed city is on the street map, every installed country on one place picker (the JapanCraft/AustriaCraft switches are gone), and the last country is remembered. Trip cards store a city cartridge id; a v0.3.x board is moved over on first start (vienna -> at-vienna, tokyo -> jp-tokyo) after a copy of the database is saved as `travelcraft.db.bak-v0`.
- New built-in cartridges: Germany with Berlin (13 sights in 5 districts, 8 places to eat, BER airport link, an authored 3-day plan) and China with Shenzhen (13 sights in 5 areas, 8 places to eat, airport and Hong Kong links). Every coordinate was checked against Wikipedia, Wikidata or OpenStreetMap on 2026-12-26, and the dates and figures in the text come from the same articles. Shenzhen's places to eat are chain branches, because those are what OpenStreetMap lists with a website; Cafe Einstein Stammhaus was left out of Berlin because it has closed. Tokyo, Kyoto, London and Paris are still below this content level.

- Built-in cartridges are installed on first start and upgraded only when you have not edited them. Your edits and deletions are kept; `travel_cartridge` `restore` brings a built-in back. Before, seeding overwrote your edits.

- Removed controls that only claimed to work: Undo, Redo, Cut, Copy, Paste, Select All, Tune Route Weights, Use current sight, Add Waypoint, Add Custom Sight, Edit Waypoint Notes, and a login that accepted anything. `cargo xtask fake-ui` keeps new ones out.
- Publishing a sight is real in the app, and the CLI no longer sends the Caravaggio page for an unknown sight.
- New Nearby tab with OpenStreetMap places around the selected stop.
- Unknown countries and missing positions are errors. Before, they became Japan, Stephansdom or the Caravaggio, and a photo without GPS was logged at Stephansdom.
- The iPad page opens the place you tapped. Before, every place link showed Stephansdom.
- The route optimizer really finds a shorter order (Japan 1491 km to 1070 km).
- Removed the remaining third-party trademark from shown text.
- Companion servers (transit, speech and others) are off until you save their address under LLM & Settings, Connections. If you used live transit before, press "Fill in local defaults" and save once.
- Transit requests no longer freeze the window.
- The trip board shows all four columns. Before, the first one filled the window.
- Added Virtual Travel ("Wander") mode: curated global presets, arbitrary address teleportation (Nominatim/Photon + Wikipedia), hybrid Street View (Google Street View via optional API key + keyless KartaView/Wikimedia fallback), starring, 1-5 ranking, notes, `travel_wander` MCP tool, CLI `wander` subcommand, native egui viewport, and on-demand local Web/Pico WebXR viewer.
- Added "500 Places You Must See Before You Transmigrate" tab and curatorial plan (`docs/500_PLACES_PLAN.md`), fully stocked through Wave 5 (**500/500** verified, richly annotated places: exact 50/50 across all 10 thematic wings).
- Added 3-way Virtual Travel viewer mode switcher (`Desktop (egui)` / `Browser (60fps)` / `Pico VR (LAN)`) with `/api/active` live Desktop-to-Pico sync and `?mode=vr` WebXR/Theater layout toggle.
- Added Craft Welcome Screen (`welcome.rs`, 3-3-1 pattern per `CRAFT_WELCOME_SCREEN_STANDARD.md`) with live readiness pills, `welcome_hide.flag` startup toggle, `Help -> Welcome Screen...`, and an in-app step-by-step Google Maps API key setup guide under Connections.
- Added opt-in **Live Transit/Walk Times (Google Routes API v2)** button on the Itineraries tab (in-memory only, keeping offline estimates as the default) and Google Geocoding fallback when Nominatim/Photon misses an arbitrary address.
- Replaced the stick-figure Chrono-Map outlines with real OpenStreetMap slippy map tiles (`chrono_map.rs`), era-colored waypoint pins, clean route casing, click-to-select, and one-click Virtual Travel teleport.
- Rebuilt the Chrono-Waypoint detail view as a full editorial Dossier page (`waypoint_view.rs`) with Wikimedia hero photo + Wikipedia essay loader (SQLite-cached), era/GPS pills, 2x2 Sensory Atmosphere / Transit & Nearest Waypoints / Visitor Practicals / Culinary Heritage cards, and one-click Virtual Travel / Map / Sight Chat / Nearby actions.
- Added 11-skin Craft theming system (`skins.rs` with WCAG 4.5:1 AA contrast tests across Obsidian, Daylight, Starship, Battle, Parchment, Forest, Nord, Solarized Dark/Light, Rose Pine, High Contrast), migrated all views to `SkinPalette` (fixing black-on-black / white-on-white text), added persisted `View -> Show Sidebar (Ctrl+Shift+B)` and `View -> Show Top Tab Bar (Ctrl+B)` switches, made all sidebar sections collapsible, and wired full 7-locale i18n across menus, tabs, and sidebar.
- Translated all UI text pages across all 7 locales (`En`, `De`, `Fr`, `Es`, `Ja`, `Ko`, `Zh`) via `travelcraft_core::i18n_pages` (Welcome screen, 500 Places Atlas + all 10 wing names, Virtual Travel, Itineraries, Waypoint Dossier, Chrono-Map, Route, Sensory Atmosphere, SightLens, Sight Chat, Travel Journal, and Nearby).
- Added pre-baked offline static translations (`crates/travelcraft-baedeker/data/packs_i18n/{de,fr,es,ja,ko,zh}.json` + `pack_i18n.rs`) covering both Country Editions (`AT`, `JP`), all 17 Chrono-Waypoints (narratives, 4-axis sensory profiles, visitor practicals), all 10 Knowledge Tree branches, practical survival kits, and all 10 built-in Cartridges (`it`, `it-venice`, `at`, `at-salzburg`, `gb`, `gb-london`, `fr`, `fr-paris`, `jp`, `jp-kyoto`).
- Added shared background `PhotoVault` (`photo_vault.rs`) with synchronous SQLite `media_cache` lookup, Wikimedia + geosearch + KartaView fallback, and automatic non-blocking photo loading across the 500 Places Atlas, Cartridge Studio (country/city hero + waypoint thumbnails), Waypoint Dossier, Stay-Length Itineraries, and Virtual Travel.
- Added offline GTFS & live public transport mapping on the Street Map (`transit_map.rs` via `giscraft_core::transit` + `transit_overlay.rs`): load any local GTFS `.zip` or folder (or auto-discover from `<data_dir>/gtfs`), render colored route polylines and clickable transit stops on OSM tiles, inspect instant offline scheduled departures, and query live departures from connected `publictransport-mcp` / `gtfs-mcp` servers on click.
- Added A-to-B offline public transport routing on the Street Map (`giscraft_core::transit::TransitNet`), one-click verified Vienna (Wiener Linien OGD) GTFS download into `<data_dir>/gtfs`, and a `Live Stops (gtfs-mcp)` overlay button when `gtfs-mcp` is connected.
- Added near-real-time interpolated GTFS vehicle display on the Street Map (`active_vehicles` in `transit_map.rs`, rendered in `transit_overlay.rs`): directional line-colored vehicle pills glide along routes based on stop-to-stop departure and next-station arrival times, with hover ETA tooltips (`Next: <station> in Xm Ys (HH:MM)`).
- Fixed itinerary planner: complete-linkage 25 km geographic day clustering, mode-aware leg-by-leg travel time and distance estimates, inter-day transfer notes, honest coverage reporting, Wikimedia waypoint thumbnails, and one-click "Visit in Virtual Travel" links.

## 0.3.0 (2026-12-15)

- Decoupled all 3 sibling `path` dependencies (`giscraft-core`, `lenscraft-core`, `craft-ai-core`) to pinned public GitHub commits for standalone fresh-clone builds.
- Enforced `#![forbid(unsafe_code)]` (`[workspace.lints.rust] unsafe_code = "forbid"`) across all 5 workspace crates.
- Enabled default `eframe` platform features (`x11`/`wayland`) so cross-platform GitHub Actions CI passes on Linux, macOS, and Windows.
- Added `NOTICE`, `ATTRIBUTION.md`, `deny.toml`, `xtask`, `.cargo/config.toml`, `scripts/craft-floor.ps1`, and `docs/feature-names.md`.
- Scrubbed user-facing `Baedeker` trademark strings across GUI, CLI, MCP, `README.md`, `HELP.md`, and `mcpb/manifest.json` (RFC-0029).
- Expanded test suite to 55 passing tests (`cargo test --workspace`), including 6 new MCP JSON-RPC protocol tests in `travelcraft-mcp`.

## Unreleased

- 2026-11-20: Country/City Cartridge CRUD (`it`/`it-venice`, `jp`/`jp-kyoto`, `at`/`at-salzburg`, `gb`/`gb-london`, `fr`/`fr-paris`), Universal Travel Notebook (Trips + scoped queries + Markdown export), `lenscraft-core` real-photo identification, `giscraft-core` cartridge tile planning, offline phrasebook + Ollama translation (`travel_translate`), 5 new MCP portmanteau tools (20 total), CLI subcommands, and egui Cartridges/Notebook tabs. 49 workspace tests passing.
- 2026-11-17: Trip kanban (Backlog, This trip, Booked, Done) stored in SQLite and seeded from the Vienna and Tokyo catalogue. The opening view is an OpenStreetMap street map of those two cities. The old country chrono sketch stays in the View menu.
- 2026-11-13: `travel_transit` (MCP tool 14) and `travelcraft-cli transit`, plus a Transit tab. Local companions only: gtfs-mcp schedules (`:10913`), publictransport-mcp Vienna live departures and disruptions (`:11170`), and status probes for japanophile-mcp, vienna-life-assistant, speech-mcp, and giscraft. Down companions return the offline transit blob with `source: offline`. Tests use a fake transport and do not open a socket.
- 2026-11-11: Implemented Tier 4 Craft Menu Bar Standard and Help Suite in `travelcraft-app`. 8-menu top bar (`File`, `Edit`, `View`, `Insert`, `Modify`, `Commands`, `Window`, `Help`), mandatory 5-dialog Help suite (`Command Palette`, `Keyboard Shortcuts`, `Project Files & Docs`, `Licenses & Notices`, `About TravelCraft`), Preferences dialog, and hotkey accelerators (`Ctrl+K`, `F1`, `Ctrl+N`, `Ctrl+O`, `Ctrl+S`, `Ctrl+E`, `Ctrl+F`, `Ctrl+,`).
- 2026-11-11: Enabled workspace deny-lints (`unwrap_used`, `expect_used`, `panic`, `unimplemented`, `todo`) across `travelcraft-app`. Cleaned up dead map tile fields and dead code debt; wired `focus_selected`, `section_heading`, and `epoch_color` for chrono layer visualization.
- 2026-11-11: Added dynamic `RegionPack` format and SQLite loader for offline guide expansion (`import_region_pack`, `list_region_packs`, `load_region_packs_from_dir`). Expanded catalogue with masterworks (Hokusai Great Wave, Sesshu Toyo Sansui, Egon Schiele Wally, Vermeer Art of Painting) with bound-checked lookups.
- 2026-11-11: Added production NSIS current-user installer (`installer/installer.nsi`) and MCPB bundle manifest (`mcpb/manifest.json`). Headless `--smoke` verified with zero unsafe guarantee and command bus parity.

## 0.2.0 (2026-11-08, alpha)

- 2026-11-08: `travel_nearby` (MCP tool 13) and `travelcraft-cli nearby`: real places from OpenStreetMap via Overpass. Curated categories or a fenced key and value, no raw QL. Nearest first, OSM and edit links, `missing_tags`, ODbL attribution. Online and opt-in; 24 h SQLite cache with a stale fallback, mirror list (overpass.openstreetmap.fr first) with 15 s timeouts. OSM text is sanitised as untrusted. Typed error kinds (`error_type`: invalid, offline, protocol, store, ...) replace the generic `engine`. Not done: opening-hours evaluation, GUI panel. Verified live in Claude Desktop for Wien, Graz and Tokyo, with cache hit and refresh. overpass-api.de, kumi.systems and private.coffee were unreachable or returning 502 from the dev machine; cause not yet diagnosed.

- 2026-11-08: real MCP 2026-07-28 stdio server in `travelcraft-mcp` (12 tools); durable SQLite state (journal, chat history, settings) with parameterised SQL and unique entry ids, crash-tested; GUI no longer claims "persisted" for an in-memory DB and no longer seeds a fake journal entry, replacing the banner-only binary. Dependency moved from `qgiscraft-core` to `giscraft-core` after the repo rename. Added AGENTS.md, justfile, .gitattributes (LF), docs/PRD.md, docs/TOOLS.md, workspace clippy deny-lints for the non-GUI crates.

## 0.1.0

- Baedeker editions (Austria, Japan), stay itineraries, SightLens identify, Sight Chat, egui app, CLI.