# Feature & Naming Audit (RFC-0029)

**Date:** 2026-12-15
**Standard:** `storytold/craft-contrib/standards/naming.md` (RFC-0029)

## Summary

All user-facing UI labels, window titles, tooltips, CLI `--help` descriptions, MCP tool descriptions, `README.md`, `HELP.md`, and `mcpb/manifest.json` have been scrubbed of third-party publishing trademarks (`Baedeker`, Karl Baedeker Verlag / MairDumont).

## Replacements

| Previous Term | Neutral Replacement | Scope |
|---|---|---|
| `Baedeker 2030 Studio` | `Chrono-Cartography Studio` / `Field Guide Studio` | Window title, headings, CLI, About |
| `Baedeker HTML dossier` | `HTML field dossier` | Menu items, tooltips, status bar |
| `Baedeker day-plans / packs` | `curated itinerary plans / offline field-guide packs` | README, HELP, MCP tool descriptions |

## Residual Internal Crate Note

The internal Rust library crate `crates/travelcraft-baedeker` (`BaedekerCatalog`) remains an internal symbol only and is never surfaced in the GUI, CLI, MCP tool names, or release artifacts.

## Factual Interoperability Statements

- OpenStreetMap / Overpass API (`ODbL`)
- GPX / JSON / `.tcpack.json` cartridge interchange formats
