# HANDOVER - TravelCraft

**Date:** 2026-12-15
**Repo:** `D:\Dev\repos\travelcraft` (`origin/master` at `b80e303`, tag `v0.3.0`)
**Previous Agent:** agy (Antigravity)
**Next Agent:** Claude

---

## 1. Current State

- **Release `v0.3.0` published on GitHub:** https://github.com/sandraschi/travelcraft/releases/tag/v0.3.0
  - Uploaded plain executables: `travelcraft.exe` (29.7 MB), `travelcraft-cli.exe` (11.3 MB), `travelcraft-mcp.exe` (11.4 MB), plus `travelcraft-0.3.0-windows-x64-portable.zip` and `SHA256SUMS.txt`.
- **Standalone Fresh-Clone Ready:** All 3 sibling `path` dependencies (`giscraft-core`, `lenscraft-core`, `craft-ai-core`) were replaced with pinned public GitHub `rev` dependencies (`giscraft` `818cb88`, `lenscraft` `52c19ea`, `aicraft` `2cf1d6c`). `Cargo.lock` regenerated (`icu_* 2.3.x` aligned with `craft-i18n`).
- **Safety & Governance:**
  - `[workspace.lints.rust] unsafe_code = "forbid"` enforced in `Cargo.toml`.
  - Added `NOTICE`, `ATTRIBUTION.md`, `deny.toml`, `xtask`, `.cargo/config.toml`, `scripts/craft-floor.ps1`, `.github/workflows/ci.yml`.
  - User-facing `Baedeker` trademark strings scrubbed across GUI, CLI, MCP, `README.md`, `HELP.md`, and `mcpb/manifest.json` (documented in `docs/feature-names.md`).
- **Verified Local Gates (at `b80e303`):**
  - `cargo fmt --all --check`: clean
  - `cargo clippy --workspace --all-targets --all-features -- -D warnings`: 0 warnings
  - `cargo test --workspace`: **55 passed, 0 failed**, 1 ignored (`live_vienna_bicycle_repair`, needs network)
  - `cargo xtask layers` & `cargo xtask assets`: pass
  - Release smoke (`travelcraft-cli --help`, `travelcraft-mcp` initialize): pass

---

## 2. What Was Deliberately NOT Done (Left for Claude)

1. **GitHub Actions CI Verification:** Run `49602924305` on `b80e303` was still `queued` at handoff (`ubuntu-latest`, `windows-latest`, `macos-latest`). Check `gh run list -R sandraschi/travelcraft` to confirm all 3 OS targets passed after enabling default `eframe` features (`x11`/`wayland`).
2. **Hardcoded Vienna & Fleet Companion Coupling (P0 in `docs/STORYTOLD_BETA_TODO.md`):**
   - Localhost companion ports (`gtfs-mcp :10913`, `publictransport-mcp :11170`, `speech-mcp :10909`, `japanophile-mcp`, `vienna-life-assistant`, `:14129`) are still referenced in `travelcraft-core/src/fleet.rs`, `travelcraft-app/src/main.rs`, and `travelcraft-mcp/src/main.rs`. External Storytold Beta reviewers do not run these sidecars; move behind opt-in user configuration and load bundled cities via `.tcpack.json`.
3. **Internal Crate Rename (`crates/travelcraft-baedeker`):**
   - User-facing UI/docs were scrubbed per RFC-0029, while the internal crate folder/symbol `travelcraft-baedeker` (`BaedekerCatalog`) was kept as-is to avoid a 36-file mass refactor in one batch. Decide whether to rename to `travelcraft-guides` in clean per-crate commits.
4. **Monolith Splitting & Root Cleanup (P2):**
   - `crates/travelcraft-app/src/main.rs` is 3,914 lines and `crates/travelcraft-baedeker/src/lib.rs` is 1,683 lines.
   - Untracked/stale root files (`21.md`, old `.bak` files from Nov 2026) remain at repo root.
5. **Storytold Beta Submission Polish:**
   - Capture Dark + Light desktop screenshots into `docs/images/` (or `docs/screenshots/`) and link in `README.md`.
   - Run `cargo deny check` against `deny.toml` (`xtask deny`).
   - Add `egui_kittest` headless UI tests to `travelcraft-app` (currently `0` tests in `travelcraft-app`).
   - Audit `installer/craft-installer.nsi` against `TAURI_PRODUCTION_PITFALLS.md` Phase 1 A-J before building an NSIS `.exe` installer (this release used `-SkipInstaller`).

---

## 3. Recommended Next Steps for Claude

1. Check `gh run list -R sandraschi/travelcraft -L 3` to verify Linux/macOS/Windows CI on `b80e303`.
2. Decouple hardcoded Vienna/fleet companion URLs into opt-in settings (`docs/STORYTOLD_BETA_TODO.md` P0).
3. Add `egui_kittest` tests + Dark/Light screenshots + `cargo deny check`.
4. Submit to `https://getartcraft.com/beta`.
