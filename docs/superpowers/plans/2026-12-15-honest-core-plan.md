# TravelCraft Honest Core Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task by task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Status:** Phase 1 and Task 12 done 2026-12-15, waiting for Sandra's review before Phase 2. The check boxes below are left as written; git log has the commits.

**Changes while building Phase 1:**
- `order_stops` and real route ordering moved from Task 11 into Task 4, so the optimizer label became true instead of being renamed twice. Task 11 keeps the itinerary display and the cartridge route.
- Tasks 2 and 3 share one commit, because both touch the same menu code.
- Task 4 also covers MCP, chat dock and photo capture, which assumed Stephansdom or the Caravaggio too.
- Added `cargo xtask names`, a test that the documents list every MCP tool, and headless tests that draw every tab and dialog.
- `cargo deny` still fails on `zip` 7.4.0 from giscraft. The gate is `cargo xtask ci` with `XTASK_CI_SKIP=deny` until giscraft is fixed.

**Goal:** Every control in TravelCraft does what it says, every installed place works in every feature, and the planner produces days a person could actually travel.

**Architecture:** Cartridges become the only source of places. The compiled-in editions (`get_japan_craft`, `get_austria_craft`) stay as raw data for building the built-in cartridges and are no longer read by the engine or the front ends. Planner, map, kanban and chat take a cartridge id. The planner is a new pure module in `travelcraft-core`.

**Tech stack:** Existing only: Rust 2021, rusqlite, egui 0.37, giscraft-core, reqwest. No new crates.

**Spec:** The Design section below. Spec and plan share this file on purpose.

**Baseline:** commit `b80e303` (v0.3.0). Line numbers refer to it and will drift.

## Design

### What is wrong today (verified by running or reading the code)

| # | Finding | Where |
|---|---|---|
| 1 | Publish to Intel Hub, Resolve Nearby Sights and Tune Route Weights only set a success message | app `main.rs` 1840, 1858, 1866 |
| 2 | Undo, Redo, Cut, Copy, Paste and Select All menu items do nothing | app `main.rs` 1696 to 1718 |
| 3 | The login accepts any username and password and unlocks nothing | app `main.rs` 2006 to 2141 |
| 4 | `travel_knowledge_tree` with `IT` returns the Japan tree, with no error | baedeker `lib.rs` 1438 |
| 5 | `travelcraft-cli publish --about <unknown>` publishes the Caravaggio page instead of failing | `cli.rs` 301 to 318 |
| 6 | "Optimize Route (Haversine TSP)" optimizes nothing: it measures the fixed curated order | core `lib.rs` 370 |
| 7 | A 3-day Austria plan puts Stephansdom, Belvedere and Hallstatt on day 1 (round-robin by index) | baedeker `lib.rs` 699 |
| 8 | A 14-day Austria plan returns 8 days, one stop each, and does not say it ran out | same |
| 9 | Planner knows AT and JP. Map and kanban know Vienna and Tokyo. Cartridges exist for IT, GB, FR, AT, JP plus Venice, London, Paris, Salzburg, Kyoto, and none for Vienna or Tokyo | core `lib.rs` 287, `cities.rs` 20 |
| 10 | Imported region packs go into a table that only the import dialog reads back | `region_packs` |
| 11 | Re-seeding built-in cartridges overwrites the user's edits | core `cartridges.rs` 535 to 571 |
| 12 | Smoke output is mostly literal `true`, reports version 0.2.0, and names port 14129, where nothing listens | app `main.rs` 3847 to 3884 |
| 13 | `docs/feature-names.md` says "Baedeker" is gone from everything the user sees. It is still in edition titles, knowledge tree titles, cartridge descriptions and the chat system prompt | baedeker `lib.rs` 259, 320, 682, 747, 1128, 1500; `packs_*.rs`; `cartridge.rs` 521, 719 |

### Decisions

- **Remove, do not grey out.** A menu item with no working code behind it goes. This deviates from `CRAFT_MENU_BAR_STANDARD.md`, which lists Undo and Redo. They return when there is an undo stack. Ctrl+C, X, V, A and Z keep working inside text fields, because egui handles those.
- **The login goes.** It is a local single-user app with no accounts.
- **A user's edited or deleted built-in cartridge is never touched** by an upgrade or a re-seed.
- **Unknown place is an error**, never a substitute country or sight.
- **The planner may return fewer days than asked**, and then says why and what it left out.
- **Distances are straight line and labelled so.** No invented travel times.

### Approaches considered for the data model

1. **Cartridges everywhere (chosen).** One model, already stored in SQLite, already what user imports use. Cost: touches planner, map, kanban and chat.
2. Add IT, GB and FR to the compiled-in editions. Faster, but user cartridges would still not plan or map.
3. An adapter trait over both models. Keeps the duplication that caused findings 4, 9 and 10.

### Not in this plan

Cartridge editor, GPX/KML/GeoJSON, small-town showcase cartridges, screenshots, release workflow, opening-hours evaluation, undo stack, renaming the internal `travelcraft-baedeker` crate. The first five are tracked in `docs/STORYTOLD_BETA_TODO.md` or the README and are easier after Phase 2.

## Global Constraints

- LF line endings only. No em dashes in code, docs or commit messages.
- Work on `master`. One commit per task, gates green. Push only when Sandra asks.
- Before each session: `stig.ps1 sense`, then `claim`. Another agent was committing here on 2026-12-15.
- Commit trailers: `Agent:`, `Model:`, `Surface:`, filled in truthfully. Never `--no-verify`.
- Docs are restructured, never cut. Correct a wrong claim, keep the rest of the section.
- Workspace lints stay on: `unwrap_used`, `expect_used`, `panic`, `todo`, `unimplemented` denied, `unsafe_code` forbidden.
- Tests never touch the network. Use a fake transport.
- MCP tool names and argument names do not change. New response fields are additive.
- No machine-specific paths in code.
- Gate for every task: `cargo xtask ci` and `just smoke`, both exit 0.

## Review Focus

1. A database from v0.3.0 with journal entries, kanban cards and an edited Venice cartridge opens with nothing lost (Task 6, Task 8).
2. A cartridge with zero waypoints, or with one, is planned: a clear message or a single day, no crash (Task 10).
3. `days` of 0 or 500 is rejected or clamped as documented, never a huge allocation (Task 10).
4. Overpass takes 15 seconds per mirror: the window stays responsive and a second click does not start a second request (Task 3).
5. A place name matches two cartridges (a user's own "Vienna" next to the built-in): the user is told the candidate ids (Task 7).

---

## Phase 1: Honesty pass

### Task 1: Remove fake controls and block new ones

**Files:** Modify `crates/travelcraft-app/src/main.rs`, `xtask/src/main.rs`. Create `xtask/src/fake_ui.rs`.

**Produces:** `pub fn find_fake_handlers(source: &str) -> Vec<(usize, String)>` (line, snippet). `cargo xtask fake-ui`, also run by `cargo xtask ci`.

A handler is fake when the block after `.clicked()` contains only assignments of a string literal to `status_msg` and calls to `ui.close()`.

- [ ] **Step 1: Write failing tests** in `fake_ui.rs`:
  - `flags_status_only_handler`: `if ui.button("X").clicked() { self.status_msg = "Done".to_string(); ui.close(); }` gives 1 hit.
  - `accepts_handler_that_acts`: the same block with `self.run_transit("status");` added gives 0 hits.
  - `accepts_tab_switch`: a block setting `self.active_tab` gives 0 hits.
- [ ] **Step 2:** Run `cargo test -p xtask`. Expected: compile failure, function missing.
- [ ] **Step 3:** Implement `find_fake_handlers` by brace matching, and wire `fake-ui` over `crates/travelcraft-app/src/*.rs`.
- [ ] **Step 4:** Run `cargo xtask fake-ui`. Expected: exit 1, listing the 9 handlers from findings 1 and 2.
- [ ] **Step 5:** Delete those 9 menu items. Publish and Nearby return in Tasks 2 and 3. Delete the Guest button, the login window and the fields `is_authenticated`, `auth_username`, `auth_password_input`, `show_auth_modal`.
- [ ] **Step 6:** Change `Port 14129 | {status}` in the status bar to the status text alone.
- [ ] **Step 7:** Run the gates. Commit `fix(app): remove menu items and login that did nothing`.

### Task 2: One real publish path

**Files:** Create `crates/travelcraft-core/src/publish.rs`, `crates/travelcraft-core/tests/publish_tests.rs`. Modify `cli.rs`, `main.rs`, `settings_view.rs`.

**Produces:**

```rust
pub trait HubTransport {
    fn post_json(&self, url: &str, body: &serde_json::Value) -> Result<HttpReply, String>;
}
pub struct PublishReceipt { pub hub_url: String, pub url_path: Option<String>, pub title: String }
impl TravelCraftEngine {
    pub fn find_sight(&self, about: &str) -> Result<SightHit, TravelCraftError>; // NoSight when unknown
    pub fn sight_page_html(&self, sight: &SightHit) -> String;                   // moved from cli.rs
    pub fn publish_sight_with(&self, t: &dyn HubTransport, hub_url: &str, sight: &SightHit)
        -> Result<PublishReceipt, TravelCraftError>;
}
```

`HttpReply` is the existing struct in `fleet.rs`. The endpoint stays `{hub}/api/reports/publish`.

- [ ] **Step 1: Write failing tests:**
  - `unknown_sight_is_an_error`: `find_sight("zzz-nowhere")` gives kind equal to `NoSight.kind()`.
  - `publish_posts_the_requested_sight`: the fake records one POST; body `title` contains `Stephansdom` for `find_sight("stephansdom")`.
  - `hub_500_is_an_error`: the fake returns 500; the result is `Err` and the text contains `500`.
- [ ] **Step 2:** Run `cargo test -p travelcraft-core --test publish_tests`. Expected: compile failure.
- [ ] **Step 3:** Implement. Delete the Caravaggio fallback and the invented `SightHit` with confidence 0.95 from `cli.rs`.
- [ ] **Step 4:** CLI `publish` calls the engine, and exits 1 on an unknown sight. `--hub-url` keeps its default.
- [ ] **Step 5:** GUI: add the setting `intel_hub_url`, empty by default. The menu item "Publish current sight to Intel Hub" exists only when it is set, runs off the UI thread, and reports the receipt or the error.
- [ ] **Step 6:** Run the gates. Commit `feat(publish): publish the chosen sight or fail`.

### Task 3: Nearby tab in the app

**Files:** Create `crates/travelcraft-app/src/nearby_view.rs`. Modify `main.rs`.

**Consumes:** `NearbyRequest`, `NearbyResult`, `TravelCraftEngine::nearby` from `nearby.rs`.

**Produces:** `NearbyPanel { busy: bool, .. }` with `fn start(&mut self, req: NearbyRequest, db: Option<PathBuf>) -> bool` and `fn poll(&mut self)`.

- [ ] **Step 1: Write failing tests** with an injected worker closure:
  - `second_start_while_busy_is_refused`: the first `start` returns `true`, the second `false`, and the worker ran once.
  - `worker_error_is_shown_and_clears_busy`: after `poll`, `busy == false` and the error text is kept.
- [ ] **Step 2:** Run `cargo test -p travelcraft-app nearby`. Expected: compile failure.
- [ ] **Step 3:** Implement with `std::thread` and `mpsc`, as `city_map.rs` does for tiles. The worker opens its own engine on `db`, so the UI never waits on the database lock.
- [ ] **Step 4:** UI: category picker from the existing presets, radius, results with distance, address, raw opening hours and OSM link, "Show on map". Show `source`, the stale warning and the ODbL attribution.
- [ ] **Step 5:** Commands menu: "Find nearby..." opens the tab centred on the selected place.
- [ ] **Step 6:** Run the gates. Commit `feat(app): nearby search tab`.

### Task 4: No wrong-country answers, no false optimizer claim

**Files:** Modify baedeker `lib.rs`, core `lib.rs`, core `llm.rs`, mcp `main.rs`, app `main.rs`, `travel_tests.rs`.

**Produces:** `BaedekerCatalog::get_knowledge_tree(code: &str) -> Option<KnowledgeTree>`; `TravelCraftEngine::get_knowledge_tree(&self, code: &str) -> Result<KnowledgeTree, TravelCraftError>`.

- [ ] **Step 1: Write failing tests:** `knowledge_tree_unknown_country_is_not_found` (`"IT"` and `"XX"` give kind `not_found`), and an MCP test that `travel_knowledge_tree` with `XX` has `isError == true`.
- [ ] **Step 2:** Run them. Expected: FAIL, Japan is returned.
- [ ] **Step 3:** Implement and fix the callers.
- [ ] **Step 4:** Until Task 11, rename "Optimize Route (Haversine TSP)" and "Reorder Itinerary (Haversine TSP)" to one item, "Measure curated route". Change the MCP description of `travel_plan_route` to "curated route with straight-line distances".
- [ ] **Step 5:** Run the gates. Commit `fix(core): unknown country is an error, not Japan`.

### Task 5: Honest smoke output, names and docs

**Files:** Modify app `main.rs`, baedeker `lib.rs`, `cartridge.rs`, `packs_europe.rs`, `packs_japan.rs`, `README.md`, `AGENTS.md`, `docs/TOOLS.md`, `docs/PRD.md`, `docs/feature-names.md`, `docs/TIERED_PLAN.md`, `CHANGELOG.md`, `CHANGELOG_LATEST.md`.

- [ ] **Step 1: Write a failing test** `user_visible_text_has_no_trademark` in the baedeker crate: serialize every edition, knowledge tree and built-in cartridge plus the chat system prompt, and assert that none contains `Baedeker`. Values inside `sources` that name the internal crate are changed to `travelcraft built-in catalogue`.
- [ ] **Step 2:** Run it. Expected: FAIL on the strings in finding 13.
- [ ] **Step 3:** Replace them using the terms in `docs/feature-names.md`, and add these places to its scope column.
- [ ] **Step 4:** Smoke: `version` from `CARGO_PKG_VERSION`. Delete `control_port` and every `has_*` literal and `zero_unsafe_guarantee`. Keep only values computed in the run.
- [ ] **Step 5:** Docs: correct tool counts against `tools/list`, remove the port 14129 claim, list the installed countries and cities, and mark the "Not built yet" rows that now work. In `TIERED_PLAN.md`, untick the claims this plan disproves (`Command::dispatch` bus if absent, route optimizer).
- [ ] **Step 6:** Run the gates. Commit `docs: match claims to behaviour`.

**Phase 1 is shippable on its own. Stop here for Sandra's review.**

---

## Phase 2: One data model

### Task 6: Built-in cartridges installed safely

**Files:** Create `crates/travelcraft-core/src/builtins.rs`, `crates/travelcraft-core/tests/builtins_tests.rs`. Modify core `lib.rs`, `cartridges.rs`.

**Produces:**

```rust
pub struct BuiltinReport { pub installed: Vec<String>, pub updated: Vec<String>,
                           pub kept_user_edit: Vec<String>, pub kept_deleted: Vec<String> }
impl TravelCraftEngine {
    pub fn ensure_builtin_cartridges(&self) -> Result<BuiltinReport, TravelCraftError>;
    pub fn cartridge_restore_builtin(&self, id: &str) -> Result<CartridgeSummary, TravelCraftError>;
}
```

New table `cartridge_origins(cartridge_id TEXT PRIMARY KEY, shipped_payload TEXT NOT NULL)`. `ensure_builtin_cartridges` runs in `finish()`, for file and in-memory engines.

| Stored cartridge | Origin row | Action |
|---|---|---|
| missing | missing | install |
| missing | present | leave deleted |
| equals recorded payload | present | update when the shipped payload differs |
| differs from recorded payload | present | keep the user's edit |
| present | missing (v0.3.0 database) | adopt when equal to shipped, otherwise keep as a user edit |

- [ ] **Step 1: Write failing tests,** one per table row: `fresh_db_installs_all`, `deleted_stays_deleted`, `unedited_is_upgraded`, `edited_is_kept`, `v030_db_edited_venice_is_kept`.
- [ ] **Step 2:** Run `cargo test -p travelcraft-core --test builtins_tests`. Expected: compile failure.
- [ ] **Step 3:** Implement. Make `cartridge_seed_*` delegate to it, so the CLI and MCP seed operations stop overwriting edits. Expose restore as `restore` in `travel_cartridge` and in the cartridge view, with a confirmation.
- [ ] **Step 4:** Update existing tests that assume an empty cartridge table.
- [ ] **Step 5:** Run the gates. Commit `feat(cartridges): install built-ins without overwriting edits`.

### Task 7: Vienna and Tokyo cartridges, and one place lookup

**Files:** Create `crates/travelcraft-baedeker/src/packs_vienna.rs`. Modify `packs_japan.rs`, `builtins.rs`, core `lib.rs`, `llm.rs`, mcp `main.rs`, `cli.rs`.

**Produces:** `vienna_city_cartridge()` with id `at-vienna`; `tokyo_city_cartridge()` with id `jp-tokyo`; `TravelCraftEngine::resolve_place(&self, query: &str) -> Result<ResolvedCartridge, TravelCraftError>`.

Lookup order: exact id, country code, title (case-insensitive), then aliases (`austria`, `japan`, `wien`, `vienna`, `tokyo`). More than one match gives `Invalid` with the candidate ids.

Trip cities: Tokyo, Kyoto, London, Paris and Berlin. Berlin is new and needs a country cartridge as well: `germany_country_cartridge()` with id `de` and `berlin_city_cartridge()` with id `de-berlin`, in `packs_germany.rs`. Kyoto, London and Paris exist with 5, 4 and 3 waypoints and grow to the Tokyo level. If this makes the task too large, split it: lookup plus Vienna and Tokyo first, then one commit per city.

Content rules:
- Same floor for all trip cities: 10 waypoints in 4 zones, 8 places to eat, transit from the airport, and a phrasebook.
- Events carry dates and go stale, so each one needs `start_date`, `end_date` and `source_url`. Past ones are not shown.
- Keep existing ids (`at_stephansdom`, `jp_nihonbashi`, ...), so journal entries still match.
- Extents: Vienna 48.12 to 48.33 N, 16.18 to 16.58 E. Tokyo 35.53 to 35.82 N, 139.60 to 139.92 E.
- First move over what the catalogue already has, including cafes and restaurants with addresses from the knowledge trees.
- Then grow to at least 12 waypoints in 4 zones for Vienna and 10 in 4 zones for Tokyo.
- Every added place needs a source URL in `sources` and coordinates checked against OpenStreetMap. If that cannot be done, leave the place out and report the lower count.

- [ ] **Step 1: Write failing tests:**
  - `resolve_accepts_code_name_and_id`: `AT` gives `at`; `Wien`, `vienna` and `at-vienna` give `at-vienna`; `IT` gives `it`.
  - `resolve_unknown_is_not_found`: `Atlantis`.
  - `ambiguous_title_lists_ids`: a user cartridge titled `Vienna` with id `my-vienna`; the error contains `at-vienna` and `my-vienna`.
  - `builtin_cities_are_inside_their_bbox`, for every city cartridge.
  - `trip_cities_meet_the_content_floor`: the counts above for Vienna, Tokyo, Kyoto, London, Paris and Berlin.
- [ ] **Step 2:** Run them. Expected: FAIL.
- [ ] **Step 3:** Implement. `list_countries`, `get_country` and `get_knowledge_tree` read cartridges and keep their response shape. A country without a curated route gets one route named "Highlights" from its waypoints. A cartridge without a knowledge tree returns `not_found`.
- [ ] **Step 4:** Run the gates. Commit `feat(places): vienna and tokyo cartridges, one place lookup`.

### Task 8: Map, kanban and place picker use cartridges

**Files:** Modify `cities.rs`, `kanban.rs`, core `lib.rs`, `city_map.rs`, `kanban_view.rs`, app `main.rs`, `kanban_tests.rs`. Create `crates/travelcraft-core/src/migrate.rs`.

**Produces:** `CityCanvas` with `place_id: String` and `cameras: HashMap<String, Camera>`; `kanban_add(&self, title: &str, place_id: &str, note: &str)`; `migrate::run(conn: &mut Connection, path: Option<&Path>) -> Result<(), TravelCraftError>`. `TravelCity` and `places_in_city` are deleted; `places_in_cartridge` replaces them.

Migration to `PRAGMA user_version = 1`, in one transaction: kanban `vienna` becomes `at-vienna`, `tokyo` becomes `jp-tokyo`. Before it runs on a file, `VACUUM INTO` writes `travelcraft.db.bak-v0` next to the database. If the backup fails, the migration does not run and opening fails with a clear error.

- [ ] **Step 1: Write failing tests:**
  - `v0_board_is_migrated_and_backed_up`: one card per city, column and note unchanged, backup file exists.
  - `migration_runs_once`: the second open changes nothing.
  - `kanban_accepts_venice`: `kanban_add("Torcello", "it-venice", "")` works, and `osaka` still gives `invalid`.
- [ ] **Step 2:** Run them. Expected: FAIL.
- [ ] **Step 3:** Implement. The map takes its home view from the cartridge `viewport`, otherwise from its `bbox`.
- [ ] **Step 4:** Replace the JapanCraft/AustriaCraft menu, the Vienna/Tokyo buttons and the two sidebar buttons with one place picker, grouped by country and including user cartridges. Store the choice in settings. `open_on_map` opens the cartridge containing the point, otherwise centres the street map there.
- [ ] **Step 5:** The country sketch takes its extent from the cartridge, not from the hardcoded AT and JP boxes in `center_map_on`.
- [ ] **Step 6:** Run the gates. Commit `feat(app): every installed place on map and board`.

### Task 9: Region packs become cartridges

**Files:** Modify core `lib.rs`, `cartridges.rs`, `migrate.rs`, app `main.rs`.

**Produces:** `pub fn region_pack_to_cartridge(pack: &RegionPack) -> Cartridge`, id `rp-` plus the slugged `pack_id`, kind `country`.

- [ ] **Step 1: Write failing tests:** `imported_region_pack_can_be_resolved` and `stored_region_packs_are_converted_on_open` (`user_version` 1 to 2, old table kept).
- [ ] **Step 2:** Run them. Expected: FAIL.
- [ ] **Step 3:** Implement. The import dialog accepts both formats and lists the result in the place picker.
- [ ] **Step 4:** Run the gates. Commit `feat(import): region packs install as cartridges`.

---

## Phase 3: A planner that works

### Task 10: Geographic day planning

**Files:** Create `crates/travelcraft-core/src/planner.rs`, `crates/travelcraft-core/tests/planner_tests.rs`. Modify baedeker `lib.rs`, core `lib.rs`, mcp `main.rs`, `cli.rs`.

**Produces:**

```rust
pub fn order_stops(stops: &[ChronoWaypoint]) -> Vec<usize>; // fixed first stop, nearest neighbour, then 2-opt
pub fn plan_days(cartridge: &Cartridge, days: u32) -> Result<StayItinerary, TravelCraftError>;
```

Additive fields, all `#[serde(default)]`. `StayItinerary`: `source` (`authored` or `computed`), `left_out: Vec<String>`, `coverage_note: String`. `ItineraryDay`: `distance_km: f64`, `transfer_km: f64`.

Algorithm:
1. `days` outside 1 to 14 gives `Invalid`. No waypoints gives `Invalid("<title> has no places to plan yet")`.
2. An authored itinerary with exactly this length is returned as `authored`.
3. Group waypoints so that any two in a group are at most 25 km apart (complete linkage).
4. Main group: most stops, ties by cartridge order. Other groups rank by stop count, then by distance to the main group.
5. Capacity is 4 stops a day, or 3 for a one-day stay. In rank order, each group takes `ceil(n / capacity)` days while days remain. A group that does not fit fully takes the remaining days and keeps its first stops in cartridge order. Everything else goes to `left_out`.
6. Spare days go to the group with the most stops per day, up to `ceil(n / 2)` days per group.
7. Visit the main group first, then the nearest unvisited group. Inside a group, use `order_stops` and cut the path into even consecutive days.
8. `transfer_km` is the straight line from the previous group. Above 120 km, the day note says that it is a long transfer and an overnight stay should be considered.
9. With fewer days than asked, `coverage_note` says "Enough places for X of Y days", and names installed city cartridges of the same country.

- [ ] **Step 1: Write failing tests:**
  - `austria_3_days`: 3 days; `at_wachau` is alone on its day; `left_out == ["at_hallstatt"]`.
  - `austria_14_days_says_it_ran_out`: 5 days; `total_days == 14`; `coverage_note` contains `5 of 14` and `at-vienna`.
  - `no_day_spans_more_than_25_km`: every built-in cartridge, every length from 1 to 14, computed plans only.
  - `nothing_disappears`: planned ids plus `left_out` equal the cartridge's ids, without duplicates.
  - `venice_3_days_is_authored`: `source == "authored"`.
  - `one_stop_and_zero_stops`, and `days_0_and_500_are_invalid`.
- [ ] **Step 2:** Run `cargo test -p travelcraft-core --test planner_tests`. Expected: compile failure.
- [ ] **Step 3:** Implement. `plan_itinerary` becomes `resolve_place` plus `plan_days`. Delete `BaedekerCatalog::itinerary_for_stay`. The practical tip comes from the survival kit and transit tips, so the repeated "Start 9h Melange" note goes.
- [ ] **Step 4:** Update `test_itinerary_stay_lengths` only where it contradicts the rules above.
- [ ] **Step 5:** Run the gates. Commit `feat(planner): plan days by geography`.

### Task 11: Real route ordering, and show the plan

**Files:** Modify core `lib.rs`, app `main.rs`, `cli.rs`, mcp `main.rs`, `README.md`, `docs/TOOLS.md`, `HELP.md`.

- [ ] **Step 1: Write failing tests:** `route_is_never_longer_than_curated` for every built-in cartridge, and `route_keeps_first_stop`.
- [ ] **Step 2:** Run them. Expected: FAIL for any cartridge whose curated order can be improved.
- [ ] **Step 3:** `plan_optimized_route` uses `order_stops`. Add `curated_distance_km` and `assumptions: String`, which states straight-line distance, 110 km/h and 0.038 kg CO2 per km. The menu item is named "Shorten route" and reports both distances.
- [ ] **Step 4:** Itineraries tab: show stops, kilometres, transfers, `left_out` and `coverage_note`. Add "Add day to trip board".
- [ ] **Step 5:** Update the docs with the real Austria 3-day output as the example.
- [ ] **Step 6:** Run the gates. Commit `feat(route): real ordering and visible plan limits`.

---

### Task 12: Companion servers become opt-in

Independent of the other tasks; can move ahead of Phase 2 if the beta comes first. Source: P0 in `docs/STORYTOLD_BETA_TODO.md` and item 2 in `HANDOVER.md`.

**Files:** Modify `crates/travelcraft-core/src/fleet.rs`, app `main.rs`, `settings_view.rs`, mcp `main.rs`, `cli.rs`, `docs/TOOLS.md`.

**Produces:** `FleetBases` with `Option<String>` per companion; `FleetBases::load(engine: &TravelCraftEngine) -> Self`, where an environment variable wins over a saved setting and neither means `None`.

- [ ] **Step 1: Write failing tests** with the fake `FleetTransport`:
  - `nothing_configured_makes_no_requests`: `live` returns `source == "offline"` and the fake records 0 calls.
  - `configured_companion_is_called`: with only the publictransport URL set, `live` makes calls to that URL only.
- [ ] **Step 2:** Run `cargo test -p travelcraft-core fleet`. Expected: FAIL, the localhost defaults are called.
- [ ] **Step 3:** Implement. Settings gets one field per companion, with a "Use local defaults" button that fills in today's URLs.
- [ ] **Step 4:** With nothing configured, hide the Transit tab's live buttons and the speech-mcp button, and drop port numbers from the default UI text. The offline transit notes stay visible.
- [ ] **Step 5:** Run the gates. Commit `feat(fleet): companion servers are opt-in`.

---

## Order and checkpoints

Phase 1, review, Phase 2, review, Phase 3, review. Tasks 2 and 3 can swap. Everything in Phase 3 depends on Task 7.

Final check before calling it done: fresh clone into a temp folder, `cargo xtask ci`, `--smoke`, an MCP stdio probe that plans `IT`, `at-vienna` and `Atlantis`, and a copy of Sandra's real database opened by the new build with journal, board and cartridge counts compared before and after.

## Decided by Sandra, 2026-12-15

1. Undo, Redo, Cut, Copy, Paste and Select All leave the menu until they work.
2. The login goes.
3. Beta first, so Task 12 moved ahead of Phase 2. Also trips to Tokyo, Kyoto, London, Paris and Berlin, see Task 7.
