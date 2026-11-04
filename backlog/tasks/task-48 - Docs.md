---
id: TASK-48
title: Docs
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
labels:
  - docs
milestone: m-1
dependencies:
  - TASK-47
type: docs
ordinal: 12000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
| File | Change |
| --- | --- |
| `AGENTS.md` | Store and data dir, `AURA_DATA_DIR`, generated bindings (never edit `bindings.ts`), input router / focus manager usage, shell routes, the `localStorage` allow-list, the mic registry. |
| [Design System](../docs/design/doc-6%20-%20Design-System.md) | `InputDeviceProvider` moved to `input/`. |
| [Architecture and Learnings](../docs/engineering/doc-10%20-%20Architecture-and-Learnings.md) | Data layer section (store, song key, library index). |
<!-- SECTION:DESCRIPTION:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-03.

- **`AGENTS.md` (Handbook update)**:
  - Updated repository map reflecting Phase 1 structure: `crates/karaoke-store`, backend modules in `src-tauri/src/` (`state.rs`, `paths.rs`, `error.rs`, `gamepad.rs`, `mics/`, `commands/`, `library/`), and frontend core modules (`shell/`, `input/`, `focus/`, `ipc/`).
  - §6.3: Documented SQLite store (`<app_data_dir>/aura.db`), single data directory resolution with `AURA_DATA_DIR` debug override, and tightened the `localStorage` allow-list to `aurakaraoke_highway_layout` and `aura_players` (strictly forbidding new keys).
  - §6.4: Documented Rust-side mic registry, 4-rule matching, and listen lease lifecycle (zero open streams outside singing).
  - §6.5: Documented generated Specta bindings (`apps/desktop/src/ipc/bindings.ts` and `debug_bindings.ts`), freshness enforcement via `pnpm verify`, and ban on hand edits or raw `invoke('...')`.
  - §6.6: Documented unified input router (`apps/desktop/src/input/`), `useAction`, `useScope` stack, `useInputDevice`, and spatial navigation focus manager (`apps/desktop/src/focus/`).
  - §6.7: Documented shell state machine (`apps/desktop/src/shell/`), typed routes, LIFO overlay stack, Back navigation rules, Stage router vs legacy screen router, and minimal `App.tsx` (< 80 lines).
- **[Design System](../docs/design/doc-6%20-%20Design-System.md)**:
  - Documented migration of `InputDeviceProvider`, `useInputDevice()`, and `useDevice()` from design-system to `apps/desktop/src/input/` as part of the unified input router (re-exported from design-system for backward compatibility).
- **[Architecture and Learnings](../docs/engineering/doc-10%20-%20Architecture-and-Learnings.md)**:
  - Added Section 11 ("Data Layer: SQLite Store, Song Identity & High-Performance Library Index"):
    - Actor thread architecture & SQLite WAL mode with busy timeout.
    - Schema v1 tables: `settings`, `library_folders`, `songs`, `songs_fts`, `songs_trigram`, `mics`, `device_latencies`, `favorites`, `song_prefs`, `scores`.
    - Song identity: `notes_fingerprint` (SHA-256 over normalized musical content), `meta_key` fallback, 6 rescan matching precedence rules, and 30-day missing song retention.
    - `library_query` API, search indexing, and measured benchmarks (< 2.5 s cold scan of 10k songs, < 550 ms rescan, < 8 ms query latency).
- **Phase 1 Closed**:
  - All 7 exit criteria satisfied across 12 changesets (TASK-37 through TASK-48).
<!-- SECTION:FINAL_SUMMARY:END -->
