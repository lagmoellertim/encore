---
id: TASK-42
title: Library index and query API
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - library
milestone: m-1
dependencies:
  - TASK-39
type: feature
ordinal: 6000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
| Topic | Detail |
| --- | --- |
| Index | Scan writes into `songs`/`songs_fts`; incremental by `txt_mtime` (only changed/new/removed `.txt` files are parsed). Startup scan runs in the background; `library_scan_progress { found, total? , done }` events. Unplayable songs are kept with `broken_reason` (missing audio, parse error) instead of being dropped. |
| Query | `library_query { shelf, sort, text?, offset, limit } → { songs: SongSummary[], total }`. Shelves: `all`, `favorites`, `recent` (last 30 played), `new` (added in the last 14 days), `duets`, `never_sung`, `decade:<1980>`, `genre:<g>`, `language:<l>`. Sorts: `title`, `artist`, `year`, `added`, `most_sung`. |
| Search | `text` matches title/artist by word prefix and substring (diacritics-insensitive) and lyrics by word; each hit says where it matched (`title` / `artist` / `lyrics` + snippet). No typo tolerance in v1. Ranking and matching sit behind one `SearchIndex` trait, so typo-tolerant search (wanted later) can replace it without touching the API. |
| Helpers | `library_shelves() → [{ id, label, count }]`, `library_letters(shelf, sort) → letters with songs` (A–Z rail), `library_song(id)` (detail incl. best score + holder), `favorite_set(song_id, on)`. |
| Media URLs | `SongSummary` carries file paths; the frontend turns them into URLs with Tauri's asset protocol (`convertFileSrc`). `get_media_base64` (media over IPC as base64) is removed. The asset protocol scope today is the whole disk (`"scope": ["**"]`, `csp: null` in `tauri.conf.json`): it becomes empty in the config and Rust allows each library folder at runtime (`asset_protocol_scope().allow_directory(path, true)` on startup and on `add_library_folder`, `forbid` on removal). |
| Song model | Format-agnostic core (see [Song File Format](../docs/engineering/doc-11%20-%20Song-File-Format.md), option B): `Song` has indexed parts with names instead of `player: u8`; `karaoke-core::ultrastar` becomes the only importer behind `import(path) → (Song, warnings)`, implementing the official UltraStar 1.x spec (incl. `#VERSION`) plus lenient legacy parsing. Parse warnings are stored per song. User files are never rewritten in v1 (later header writes by plugins go through one `SongWriter`, see [Song File Format](../docs/engineering/doc-11%20-%20Song-File-Format.md)). |
| Legacy | Legacy song select calls `library_query` (shelf `all`, large page) and drops its own filtering code. |
| Perf test | The synthetic library generator (`tools/dev-harness/test-library.ts`, already used by the harness and e2e) gains a size parameter and writes N minimal UltraStar songs to a temp dir; a Rust bench/test asserts: full scan of 10k songs < 10 s cold, incremental rescan with no changes < 1 s, any `library_query` page < 50 ms. |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 the perf targets hold, the harness `library` tool uses `library_query`, and the legacy song select works on it.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- **Song Model & Importer (`karaoke-core`)**:
  - Format-agnostic core ([Song File Format](../docs/engineering/doc-11%20-%20Song-File-Format.md), option B): removed `player: u8` from `Note` and `Line`, introduced `SongPart { name, lines }` with `parts: Vec<SongPart>` on `Song`.
  - `SongHeader` gains `version`, `instrumental`, `preview`, `medley_*`.
  - Implemented `karaoke_core::ultrastar::import(path) -> Result<(Song, Vec<String>), ...>` supporting the official UltraStar 1.x spec (`#VERSION:1.x`, `#DUETARTISTP1/P2`, `#INSTRUMENTAL`, etc.), lenient legacy fallback parsing, and per-song parse warning accumulation.
  - Backwards-compatible `parse_from_str` and `parse_ultrastar_txt` retained. Updated `serializer.rs` and `scoring/mod.rs` to operate on `song.lines()`.
- **Database & Query API (`karaoke-store`)**:
  - Implemented `library_query { shelf, sort, text?, offset, limit } -> { songs: SongSummary[], total }`.
  - Shelves implemented: `all`, `favorites`, `recent` (last 30 played), `new` (added in last 14 days), `duets`, `never_sung`, `decade:<1980>`, `genre:<g>`, `language:<l>`.
  - Sort modes: `title`, `artist`, `year`, `added`, `most_sung`.
  - `SearchIndex` trait & `SqliteSearchIndex`: matches title/artist by word prefix and substring (diacritics-insensitive) and lyrics by word using SQLite FTS5 (`songs_fts`), returning matched field (`title`, `artist`, `lyrics`) and match snippet.
  - Query helpers: `library_shelves() -> [{ id, label, count }]`, `library_letters(shelf, sort) -> String[]` (A–Z rail), `library_song(id) -> SongDetail` (including best score & holder), `favorite_set(song_id, on)`.
  - High-performance rescan engine: atomic `apply_rescan_batch` using cached prepared statements; `FolderEntries` directory probe caching reducing filesystem calls by ~50x during full library scan.
- **Media URLs & Asset Protocol**:
  - Removed `get_media_base64` IPC command. `SongSummary` carries relative and absolute filesystem paths; frontend resolves URLs via `convertFileSrc`.
  - Configured `tauri.conf.json` asset protocol scope to `[]`; Rust runtime dynamically grants folder access via `asset_protocol_scope().allow_directory(path, true)` on startup and in `add_library_folder`, forbidding on `remove_library_folder`.
  - Persistent library folders stored directly in SQLite `library_folders` table; removed `library_folders.json`.
- **Background Scan & Events**:
  - Incremental rescan by `txt_mtime`; emits typed `LibraryScanProgressEvent` (`library_scan_progress { found, total?, done }`).
  - Fixed event mounting via `specta_builder.mount_events(app)` in Tauri setup.
  - Frontend listens to `events.libraryScanProgress` in `App.tsx` and reloads library on completion.
  - Unplayable songs preserved in store with `broken_reason` (e.g. missing audio file or parse error).
- **Frontend & Dev Harness**:
  - Dev harness `library` tool delegates to `library_query`.
  - Synthetic library generator `tools/dev-harness/test-library.ts` gains `size` parameter and fast minimal audio generation.
  - Legacy `SongSelectionStage.tsx` uses `fetchSongLibrary` via `library_query` and format-agnostic parts.
  - `GameplayView.tsx` and `PlaybackProgressBar.tsx` adapted to `song.parts`.
- **Performance Benchmarks (`crates/karaoke-store/tests/library_perf.rs`)**:
  - Full cold scan of 10,000 synthetic songs: **2.50 s** (requirement: < 10 s).
  - Incremental rescan with no changes: **549 ms** (requirement: < 1 s).
  - Any `library_query` page: **3.09 ms – 7.07 ms** (requirement: < 50 ms).
- **Verification**:
  - `cargo test --workspace` passed (51 tests).
  - `pnpm bindings` and freshness check passed.
  - `pnpm --filter aura-desktop build` passed with 0 errors.
  - `pnpm harness:selftest` passed (8/8 steps).
  - `pnpm harness:smokewalk` passed with fake mic input and live pitch tracking.
  - `pnpm test:e2e` passed (Tauri native WebDriver UI test).
  - `pnpm check-release` passed (0 leak of debug tooling in release binary / bundle).
<!-- SECTION:FINAL_SUMMARY:END -->
