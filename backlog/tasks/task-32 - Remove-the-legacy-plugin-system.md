---
id: TASK-32
title: Remove the legacy plugin system
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - plugins
milestone: m-0
dependencies:
  - TASK-31
type: chore
ordinal: 16000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The current plugin system (JSON-RPC host plus a Python USDB/YouTube downloader) was built without a plan and doesn't match the contract in the concept (§8). It goes now; Phase 3 builds plugin contract v2 from scratch.

| Layer | Remove |
| --- | --- |
| Workspace | `crates/karaoke-plugin-host` (manifest, protocol, runner, `tests/test_plugin.rs`) and its entry in `Cargo.toml` members and the app's dependencies. |
| Plugins | `plugins/` entirely (`usdb-downloader` with its Python/yt-dlp dependency, plus `example-downloader` if TASK-25 hasn't removed it yet). |
| Tauri | Commands `list_available_plugins`, `search_plugin`, `download_with_plugin`; `AppState.plugin_host`; `get_default_plugins_dir`; the plugin list in `debug_state`. |
| Frontend | `PluginDownloader.tsx`; the `downloader` tab in `App.tsx` and its hint-bar entries; `fetchPlugins`, `searchPluginSongs`, `downloadSongWithPlugin` and the plugin types in `api.ts` / `types.ts`. (`Navbar.tsx` also references it; it's deleted in TASK-25.) |
| Harness | `app_state` no longer reports plugins. |
| Docs | Plugin mentions in `AGENTS.md` and `README.md` (repo map, stack). |

Getting new songs is unavailable from this point until Phase 3; songs are added by folder.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 a search for `plugin_host`, `PluginDownloader`, `search_plugin` and `plugins/` finds nothing outside docs and history; `verify.sh` and the smoke walk pass; the legacy app has two tabs (library, settings).
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Removed `crates/karaoke-plugin-host` crate (manifest, protocol, runner, unit tests) and removed it from workspace `Cargo.toml`, `Cargo.lock`, and `apps/desktop/src-tauri/Cargo.toml`.
- Deleted legacy `plugins/` directory completely (including `plugins/usdb-downloader/`).
- Removed backend plugin commands and state from `apps/desktop/src-tauri/src/lib.rs`:
  - Removed `list_available_plugins`, `search_plugin`, and `download_with_plugin` Tauri commands and registrations.
  - Removed `AppState.plugin_host` and `get_default_plugins_dir()`.
  - Removed `plugins` field from `DebugState` and `debug_state` command handler.
- Removed frontend plugin UI and API bindings:
  - Deleted `apps/desktop/src/components/PluginDownloader.tsx`.
  - Removed `downloader` tab from `apps/desktop/src/App.tsx` (simplified `activeTab` to `'library' | 'settings'`) and removed contextual hints fallback.
  - Removed `fetchPlugins`, `searchPluginSongs`, and `downloadSongWithPlugin` from `apps/desktop/src/services/api.ts`.
  - Removed `PluginManifest` and `SongSearchResult` from `apps/desktop/src/types.ts`.
- Updated Dev Harness:
  - `tools/dev-harness/selftest.ts` verifies `app_state` snapshot without plugins.
  - `tools/dev-harness/main.ts` and `AGENTS.md` reflect `app_state` querying mics, playback, and library paths.
- Updated documentation:
  - Removed `karaoke-plugin-host` and `plugins/` from `AGENTS.md` repository map and `README.md` project structure.
  - Removed plugin references and "Creating Custom Plugins" section from `README.md`.
  - Annotated legacy spec `backlog/docs/screens/legacy/`modals_and_overlays.md` with historical note for `PluginDownloader.tsx`.
- Confirmed search for `plugin_host`, `PluginDownloader`, `search_plugin`, and `plugins/` yields zero matches outside documentation and historical notes.
- Verification passed across all 4 stages of `./scripts/verify.sh` (workspace tests [20 passed], frontend build + bundle leak check, dev harness self-test, and native desktop E2E test) and dev harness smokewalk with fake mic.
<!-- SECTION:FINAL_SUMMARY:END -->
