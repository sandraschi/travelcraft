# Storytold Beta Readiness TODO - TravelCraft (BYOC Edition)

**Target:** Submit to https://getartcraft.com/beta (Tier A Candidate #7 - Offline Travel Studio & BYOC Guidebook Platform)
**Audited:** 2026-11-21 (20.5k LOC, 50 tests)
**Reference:** `docs/CARTRIDGE_AND_NOTEBOOK_SPEC.md` | `mcp-central-docs/integrations/storytold-artcraft/BETA_CANDIDATES.md`

---

## Core Positioning Shift for Storytold Beta: BYOC ("Bring Your Own Cartridge")

TravelCraft already has the right architectural bone (`CARTRIDGE_AND_NOTEBOOK_SPEC.md`: layered `.tcpack.json` cartridges + separate Universal Travel Notebook). To clear Storytold's editorial bar, pitch and ship it as an **open-source, offline-first Travel Studio & Community Guidebook Platform** where **any user in any small town** (Hollabrunn, Dunny-on-the-Wold, a rural hiking valley, or a world capital) can create, import, and share local cartridges with lore, spots, seasonal events, and routes - while keeping personal trips and journals completely private in SQLite.

---

## P0 - Hard Submission Blockers (Must Complete Before Beta Form)

- [ ] **Remove all 3 external sibling `path` dependencies (S15)**
  - Currently referenced:
    - `travelcraft-app/Cargo.toml -> ../../../aicraft/crates/craft-ai-core`
    - `travelcraft/Cargo.toml -> ../giscraft/crates/giscraft-core`
    - `travelcraft/Cargo.toml -> ../lenscraft/crates/lenscraft-core`
  - Replace with self-contained modules or pinned git dependencies so `git clone` + `cargo build` succeeds on a clean machine with zero sibling repos.
- [ ] **RFC-0029 trademark & naming hygiene (`docs/feature-names.md`)**
  - **CRITICAL:** "Baedeker" is a live registered trademark (Karl Baedeker Verlag / MairDumont). Remove "Baedeker" from the app subtitle, UI labels, crate user-facing text, and README pitch (e.g. use "Offline Field Guide & Travel Studio" / "Chrono-Cartography Travel Studio").
  - Create `docs/feature-names.md` documenting the naming audit.
- [ ] **Decouple personal Vienna/fleet companions**
  - Move Austria, Japan, and Venice out of hardcoded `TravelCity::{Vienna, Tokyo}` into standard bundled `.tcpack.json` reference cartridges (loaded through the exact same BYOC pipeline as user cartridges).
  - Remove hardcoded localhost fleet companion status (`gtfs-mcp :10913`, `publictransport-mcp :11170`, `speech-mcp :10909`, `japanophile-mcp`, `vienna-life-assistant`, `FastMCP :14129`) from the default UI; keep MCP on stdio only and optional external integrations behind user-configured settings.
- [ ] **Legal & governance files**
  - [x] `LICENSE-MIT` and `LICENSE-APACHE` present.
  - [ ] Add `NOTICE` (explicit non-affiliation disclaimer + OpenStreetMap ODbL attribution notice).
  - [ ] Add `ATTRIBUTION.md` (all Rust crate licenses + reference cartridge content licenses).
  - [ ] Verify `Cargo.lock` against Storytold `standards/licences.md` SPDX allowlist.

## P1 - Make BYOC First-Class (The Differentiator)

- [ ] **Extend `.tcpack.json` Cartridge schema for small towns & local communities**
  - Expand `kind`: `country | region | town | neighborhood | trail` (not just `country | city`, so small burgs like Hollabrunn or Dunny-on-the-Wold fit naturally).
  - Add **`events` (`Vec<LocalEvent>`)**: seasonal fairs, weekly markets, *Ausg'steckt* / *Heuriger* calendars, local festivals, opening-season windows (`id`, `title`, `recurrence` or `start_date`/`end_date`, `venue`, `coords`, `tags`, `notes`).
  - Add **`lore` (`Vec<LoreEntry>`)** (or first-class `lore` kind on waypoints): local legends, historical plaques, dialect/customs notes, walking audio/text stories.
  - Add **sharing metadata**: `author`, `license` (e.g. `CC-BY-SA-4.0`, `CC0-1.0`), `homepage`, `checksum_sha256` for safe community sharing.
- [ ] **In-app BYOC Authoring & Import UX (zero CLI required)**
  - **"New Local Cartridge" wizard**: pick any town/bbox on the map, optionally seed initial POIs from OpenStreetMap Overpass in one click, edit spots/lore/events/gotchas in the GUI, export `.tcpack.json`.
  - **Drag-and-drop / File -> Import `.tcpack.json`** + validation preview (shows author, license, item counts, parent cartridge link before installing).
  - **Community Cartridge Index (optional URL)**: load a plain JSON catalog of community `.tcpack.json` URLs (e.g. from GitHub) for one-click install.
- [ ] **GPX / KML / GeoJSON route export & import**
  - Let users export cartridge routes/waypoints to GPX for phones/Garmin/OsmAnd and import recorded GPS tracks into their Universal Travel Notebook.
- [ ] **Ship 1-2 small-town showcase cartridges** alongside Venice (e.g. a compact Austrian wine-region / small-burg demo cartridge) to prove the BYOC format works for both major cities and tiny villages.

## P2 - Storytold Engineering, CI & Evidence

- [ ] **Add `xtask` (`cargo xtask ci`)**: `fmt --check`, `clippy --all-targets -- -D warnings` (`#![forbid(unsafe_code)]`, `unwrap_used`, `expect_used`, `panic`), `cargo test`, layering check, and SPDX license check.
- [ ] **Add GitHub Actions CI & Release workflows (`.github/workflows/ci.yml`, `release.yml`)**
  - Matrix build + test on `ubuntu-latest`, `macos-latest`, `windows-latest`.
  - Release workflow publishes cross-platform native binaries + `SHA256SUMS.txt`.
- [ ] **Add `packaging/env.sh`**, `docs/target-app-parity.md`, and `docs/gaps.md`.
- [ ] **Sync `AGENTS.md`** with `storytold/craft-contrib/standards/app-agents.md` (RFC-0072).
- [ ] **Real desktop UI screenshots (dark + light modes)** in `docs/images/` linked from `README.md` (currently 0 images committed; show Cartridge Library + Map/Lore view + Universal Travel Notebook).
- [ ] **Accessibility check (RFC-0014)**: keyboard navigation across map/cartridge/notebook views, high-contrast light mode.
- [ ] **Clean fresh-clone verification**: clone to a temp directory, run `cargo xtask ci` and `--smoke`, confirm zero warnings.
- [ ] **Submit** 4-field form at https://getartcraft.com/beta (App name, Email, Repo URL, Description).
