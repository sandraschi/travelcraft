# Attribution & Third-Party Licenses

TravelCraft uses exclusively permissive, non-copyleft open-source dependencies in compliance
with the Storytold `craft-contrib` SPDX allowlist (`MIT`, `Apache-2.0`, `BSD-2-Clause`,
`BSD-3-Clause`, `ISC`, `Unicode-3.0`, `Zlib`).

| Dependency | License | Purpose |
|---|---|---|
| `eframe` / `egui` | MIT / Apache-2.0 | Pure-Rust immediate-mode GPU GUI framework |
| `rusqlite` (bundled) | MIT | Local-first SQLite cartridge & notebook persistence |
| `reqwest` | MIT / Apache-2.0 | Async/blocking HTTP client for Overpass/companion queries |
| `tokio` | MIT | Async runtime |
| `serde` / `serde_json` | MIT / Apache-2.0 | JSON & `.tcpack.json` cartridge serialization |
| `clap` | MIT / Apache-2.0 | CLI argument parsing |
| `thiserror` | MIT / Apache-2.0 | Ergonomic typed error definitions |
| `chrono` | MIT / Apache-2.0 | Date & itinerary formatting |
| `giscraft-core` | MIT / Apache-2.0 | Geodesic distance, offline geocoding, and tile math |
| `lenscraft-core` | MIT / Apache-2.0 | Offline visual artwork/landmark identification |
| `craft-ai-core` | MIT / Apache-2.0 | Local/BYOK LLM provider routing |

## Data & Assets
- Map tiles & Overpass POI data: OpenStreetMap contributors (ODbL).
- `docs/brochure/travelcraft-brochure.pdf`: Author Sandra Schipal, generated project documentation, MIT OR Apache-2.0.
