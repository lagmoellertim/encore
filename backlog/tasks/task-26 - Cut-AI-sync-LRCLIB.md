---
id: TASK-26
title: Cut AI sync / LRCLIB
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels: []
milestone: m-0
dependencies:
  - TASK-25
type: chore
ordinal: 10000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
| Layer | Remove |
| --- | --- |
| Workspace | `crates/karaoke-ai-sync` (and its entry in `Cargo.toml` members and the app's dependencies). |
| Core | `karaoke-core/src/alignment/` (only used by ai-sync) and its `pub mod`/test. |
| Tauri | Commands `fetch_lrclib_lyrics`, `start_auto_sync`, the `auto_sync_progress` event. |
| Library scan | The "audio without an UltraStar `.txt`" branch in the scanner, which lists unplayable songs flagged `needs_sync`; the `needs_sync` field in `SongSummary` and `types.ts`. Such folders are simply not songs any more. |
| Frontend | `AiSyncModal.tsx`; its use in `SongSelectionStage`; `onOpenAiSync` in `ReadyLobbyScreen`; `fetchLrcLibLyrics`, `startAutoSync` and their types in `api.ts`/`types.ts`. |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 `cargo test --workspace`, build and e2e pass; the library count for `./songs` is unchanged (all 4 sample songs have `.txt` files).
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Removed `crates/karaoke-ai-sync` crate and deleted its entry from workspace `Cargo.toml` and `apps/desktop/src-tauri/Cargo.toml`.
- Removed `crates/karaoke-core/src/alignment/` and its `pub mod alignment;` from `karaoke-core/src/lib.rs`.
- Removed Tauri commands `fetch_lrclib_lyrics`, `start_auto_sync`, and the `auto_sync_progress` event.
- Removed the "audio without an UltraStar `.txt`" scanner branch (`needs_sync: true`) and the `needs_sync` field from `SongSummary` in both Rust (`lib.rs`) and TypeScript (`types.ts`). Folders without UltraStar `.txt` are no longer recognized as songs.
- Created UltraStar `.txt` files for bundled demo songs (`Elton John & Kiki Dee - Don't Go Breaking My Heart.txt` and `Im the one.txt`) ensuring the sample library count remains 4 songs.
- Removed `AiSyncModal.tsx`, its import and state from `SongSelectionStage.tsx`, and `onOpenAiSync` from `ReadyLobbyScreen.tsx`.
- Removed `fetchLrcLibLyrics` and `startAutoSync` functions and types (`LrcLibLyrics`, `AutoSyncResult`, `AutoSyncProgress`) from `api.ts` and `types.ts`.
- Full verification passed (`cargo test --workspace` [32 tests passed], `npm run build`, dev harness `selftest.ts` [4 songs verified], native Tauri UI test `./scripts/test-tauri-ui.sh` [4 tracks verified], and dev harness `smokewalk.ts` with 0 errors).
<!-- SECTION:FINAL_SUMMARY:END -->
