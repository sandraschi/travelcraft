# travelcraft MCP tools

Server: `travelcraft-mcp` (MCP 2026-07-28, line-delimited JSON-RPC on stdio).
stdout carries protocol only, logs go to stderr. Notifications get no reply.
Errors: `{success:false, error, error_type}` with `isError: true`.
State is durable: journal, chat history and settings live in a SQLite file (WAL, synchronous=FULL),
`%LOCALAPPDATA%\travelcraft\travelcraft.db` or `$TRAVELCRAFT_DATA\travelcraft.db`. A crash loses nothing
that was acknowledged. If the database cannot be opened the server exits with an error; it does not
fall back to memory.

| Tool | Arguments | Returns |
|---|---|---|
| `travel_status` | none | editions, persistence flag, db path, journal count, vendored source list |
| `travel_countries` | none | all country editions (large, about 14 KB) |
| `travel_inspect` | `country` (AT, JP) | one edition: waypoints, atmosphere, curated routes |
| `travel_knowledge_tree` | `country` (AT, JP; others are `not_found`) | primer topic tree (large, about 18 KB for JP) |
| `travel_plan_route` | `country` | the stops in a shorter order starting at the first, `total_distance_km`, `curated_distance_km` (guide order), hours, carbon, `assumptions` |
| `travel_itinerary` | `country`, `days` (1, 2, 3, 5, 7, 14; default 3) | day-by-day plan |
| `travel_identify_sight` | `lat` and `lon`, or `hint`, or all three; none is an `invalid` error | sight or artwork from the offline catalogue |
| `travel_sight_chat` | `question`, and `about` (hint, sight id or name) or `lat` and `lon` | offline answer plus system prompt, map blob, transit blob |
| `travel_sightlens_capture` | `photo`, and `hint` or `lat` and `lon`; optional `gps_source` | identification plus a durable journal entry; no position is recorded when none was given |
| `travel_journal_add` | `reflection`; optional `sensory_notes`, `waypoint_id`, `photo`, `lat`, `lon`, `gps_source` | new entry id; text capped at 16000 chars |
| `travel_journal_list` | optional `limit` (1 to 1000, default 20) | entries, newest first |
| `travel_geocode` | `query` | offline demo geocoder hit (giscraft-core); echoes the query at a fixed Wien point, not a place index |
| `travel_nearby` | `category` or `key`+`value`; `lat`+`lon` or `place` (major AT/JP city); optional `radius_m` (50 to 5000, default 1500), `limit` (1 to 50, default 15), `refresh` | **online, opt-in.** Places from OpenStreetMap via Overpass, nearest first, with OSM and edit links, raw opening_hours, `missing_tags`, ODbL attribution, and `source` (overpass, cache, stale_cache) |
| `travel_transit` | `operation` (`status`, `stops`, `departures`, `live`, `disruptions`); optional `query`, `stop_id`, `rbl`, `feed_id` (default `default`), `limit` (1 to 20, default 8), `sight_id` | **online, opt-in, localhost only.** `stops` and `departures` call gtfs-mcp `:10913`. `live` and `disruptions` call publictransport-mcp `:11170` (Vienna). `status` also probes japanophile-mcp `:11193`, vienna-life-assistant `:10922`, speech-mcp `:10909`, and giscraft `:11254`. If the needed companion is down or not connected, `source` is `offline` and `offline_blob` is the curated transit note. |
| `travel_cartridge` | `operation` (`list`, `get`, `resolve`, `create`, `update`, `delete`, `import`, `export`, `seed_venice`, `seed_japan`, `seed_all`, `restore`, `tile_plan`, `item_upsert`, `item_remove`) plus the fields each one needs | offline country and city guides; a city inherits from its country. Built-ins are installed on first start and upgraded only while you have not edited them; a deleted built-in stays deleted until `restore` with its `id` |
| `travel_trip` | `operation` (`list`, `get`, `create`, `update`, `delete`, `export_markdown`) | trips and a Markdown travelogue |
| `travel_notebook` | `operation` (`add`, `get`, `update`, `delete`, `query`) | notes, filtered by trip, city or country |
| `travel_lens` | `operation` (`status`, `identify`); `photo_path` for `identify` | what a photo shows, from a local Ollama vision model, matched against a cartridge |
| `travel_translate` | `operation` (`phrases`, `translate`) | offline phrasebook entries, or a translation by a local Ollama model |
| `travel_wander` | `operation` (`list`, `get`, `jump`, `random`, `star`, `rate`, `note`) | Virtual Travel presets, arbitrary address jump (online Nominatim/Photon + Wikipedia), starring, 1-5 ranking, notes |
| `travelcraft_skill_read` | `name` | one bundled skill text |

Network: `travel_nearby` calls public Overpass mirrors. `travel_transit` calls only companions whose address is saved in the app settings or given in the environment, and none otherwise. The ports above are the usual ones. Variables: `TRAVELCRAFT_GTFS_URL`, `TRAVELCRAFT_PT_URL`, `TRAVELCRAFT_JAPANOPHILE_URL`, `TRAVELCRAFT_VIENNA_LIFE_URL`, `TRAVELCRAFT_SPEECH_URL`, `TRAVELCRAFT_GISCRAFT_URL`. Categories: bicycle_repair, bicycle_rental, pharmacy, doctors, hospital, atm, cafe, restaurant, bakery, supermarket, toilets, drinking_water, ev_charging, post_office, museum, viewpoint, hotel, train_station; or any fenced OSM key and value. No raw Overpass QL is accepted. OSM text is untrusted data: control characters are stripped and fields capped at 200 chars. Answers are cached 24 h in the database; if the live query fails, the last cached answer comes back with `stale: true` and a warning, and with no cache the call fails with `error_type: offline`. Public mirrors are tried in order (overpass.openstreetmap.fr, overpass-api.de, kumi.systems, private.coffee); `TRAVELCRAFT_OVERPASS_URL` pins one endpoint. `truncated: true` means Overpass hit the 300-element fetch cap, so shrink the radius. Opening hours are returned raw and never evaluated.

Limits today: the catalogue is small (Stephansdom, KHM Caravaggio, Klimt Kiss
and the edition waypoints). `travel_sight_chat` does not call an LLM; it returns
the grounding for the caller's own model. Live map tiles are not fetched by the
MCP server. Live transit is `travel_transit`, and only when the local companion
is running.

Wire it in a host (Claude Desktop shape):

```json
{ "mcpServers": { "travelcraft": { "command": "D:\\Dev\\repos\\travelcraft\\target\\release\\travelcraft-mcp.exe" } } }
```