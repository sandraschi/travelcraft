# TravelCraft v0.3.0 (2026-12-15)

## Standalone & Beta Readiness
- Decoupled all 3 sibling `path` dependencies (`giscraft-core`, `lenscraft-core`, `craft-ai-core`) to pinned public GitHub commits for clean fresh-clone builds.
- Enforced `#![forbid(unsafe_code)]` (`[workspace.lints.rust] unsafe_code = "forbid"`) across all 5 workspace crates.
- Enabled default `eframe` platform features (`x11`/`wayland`) so cross-platform GitHub Actions CI passes on Linux, macOS, and Windows.
- Added `NOTICE`, `ATTRIBUTION.md`, `deny.toml`, `xtask`, `.cargo/config.toml`, `scripts/craft-floor.ps1`, and `docs/feature-names.md`.
- Scrubbed user-facing `Baedeker` trademark strings across GUI, CLI, MCP, `README.md`, `HELP.md`, and `mcpb/manifest.json` (RFC-0029).
- Expanded test suite to 55 passing tests (`cargo test --workspace`), including 6 new MCP JSON-RPC protocol tests in `travelcraft-mcp`.
