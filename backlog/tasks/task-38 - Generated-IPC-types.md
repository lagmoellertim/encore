---
id: TASK-38
title: Generated IPC types
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - tooling
milestone: m-1
dependencies:
  - TASK-37
type: feature
ordinal: 2000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
| Change | Detail |
| --- | --- |
| Tool | **Spike first** (half a day): `tauri-specta` v2 (typed commands *and* events, generates `bindings.ts`). Fallback if its Tauri 2 support is too unstable: `ts-rs` for types + a hand-written thin `invoke` wrapper per command. |
| Output | `apps/desktop/src/ipc/bindings.ts` (generated, committed). `services/api.ts` re-exports or wraps it; hand-written duplicates in `types.ts` are deleted as their Rust source gets `#[derive(Type)]`. |
| Staleness check | Debug builds regenerate on startup; `pnpm verify` (`scripts/verify.ts`) gains a step that regenerates and fails on `git diff --exit-code apps/desktop/src/ipc/bindings.ts`. |
| Events | Every emitted event (`mic_pitch_detected`, `player_pitch_detected`, playback tick, scan progress, …) becomes a typed event. |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 no command is called through a raw string `invoke('…')` outside `ipc/`, and `types.ts` only holds frontend-only types.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Successfully spiked and integrated `tauri-specta` v2.0.0-rc.26 (`specta` v2.0.0-rc.26, `specta-typescript` v0.0.13) across workspace crates (`karaoke-core`, `karaoke-audio`, `aura-karaoke`).
- Derived `specta::Type` on domain structs and enums across the workspace (`Song`, `SongHeader`, `SongLine`, `Note`, `NoteType`, `PitchResult`, `AudioDeviceInfo`, `ChannelRoute`, `PlaybackState`, `UiSoundKind`, `PlayerPitchEvent`, `AudioEngineState`, `SongSummary`, `AppError`).
- Configured `tauri_specta::Builder` with `disable_serde_phases()`, `dangerously_cast_bigints_to_number()`, and `semantic_types(enable_lossless_floats)`.
- Implemented typed events via `tauri_specta::Event`:
  - `MicPitchEvent` (`mic_pitch_detected`)
  - `PlayerPitchEvent` (`player_pitch_detected`)
  - `PlaybackState` (`playback-tick`)
- Generated and committed `apps/desktop/src/ipc/bindings.ts` and `apps/desktop/src/ipc/debug_bindings.ts`.
- Rewrote `apps/desktop/src/services/api.ts` and `main.tsx` to use typed `commands` and `events` from `../ipc`; eliminated all raw string `invoke('…')` calls in frontend app code.
- Cleaned `apps/desktop/src/types.ts` to re-export IPC types and hold only frontend-only UI types (`MicConfig`, `PlayerConfig`, `ActiveSinger`, `ScoreStats`, etc.).
- Added `export_bindings` binary (`pnpm bindings`) and staleness check step to `scripts/verify.ts` (`git diff --exit-code apps/desktop/src/ipc/bindings.ts apps/desktop/src/ipc/debug_bindings.ts`).
- Verification passed: `cargo test --workspace`, `pnpm check-release` (confirmed 0 leak of debug tools into production bundle), `pnpm harness:smokewalk`, and `pnpm verify`.
<!-- SECTION:FINAL_SUMMARY:END -->
