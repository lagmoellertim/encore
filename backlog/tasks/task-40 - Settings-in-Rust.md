---
id: TASK-40
title: Settings in Rust
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - store
milestone: m-1
dependencies:
  - TASK-39
type: feature
ordinal: 4000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
| Change | Detail |
| --- | --- |
| Model | A typed `Settings` struct in `karaoke-store` with defaults: `default_latency_ms` (for devices not measured yet; per-device latency comes in TASK-41), `default_difficulty`, `video_default`, `reduce_motion`, `confirm_button` (`auto` / `bottom` / `right`), `ui_sfx_volume`, `ui_sfx_muted`, `line_ratings`, `count_in_beats`, `music_volume`, `guide_vocal_volume`. Unknown keys ignored, missing keys default. |
| Commands / events | `settings_get`, `settings_update(patch)` (validates ranges), event `settings_changed`. |
| Frontend | `useSettings()` hook (one subscription, cached); legacy screens switch to it. |
| `localStorage` removed | `aura_latency_offset` + `aurakaraoke_mic_latency` (two competing latency keys → `default_latency_ms`), `aura_pitch_difficulty`, `aura_octave_tolerance` (dropped; octave handling is per difficulty from Phase 2), `aura_ui_sfx_volume`, `aura_ui_sfx_muted` (Rust applies them directly to the `sfx` bus; `ui_sound_config` from TASK-35 goes away), `aura_mics`, `aura_players` (→ TASK-41). |
| `localStorage` kept | Per-screen UI conveniences only: `aurakaraoke_highway_layout` (legacy, deleted with `GameplayView` in Phase 2). A short list in `AGENTS.md` names what may stay in `localStorage`. |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 grep for `localStorage` finds only the kept keys; the default latency changed in Settings applies in gameplay after a restart.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Implemented typed `Settings` model in `crates/karaoke-store`:
  - Fields: `default_latency_ms` (default 45), `default_difficulty` (`Difficulty::Normal`), `video_default` (`true`), `reduce_motion` (`false`), `confirm_button` (`ConfirmButton::Auto`), `ui_sfx_volume` (`0.8`), `ui_sfx_muted` (`false`), `line_ratings` (`true`), `count_in_beats` (`4`), `music_volume` (`1.0`), and `guide_vocal_volume` (`0.5`).
  - `#[serde(default)]` and `#[derive(specta::Type, tauri_specta::Event)]` with `event_name = "settings_changed"`: missing keys take defaults, unknown keys are preserved in SQLite and ignored by deserialization.
  - `SettingsPatch` with range validation (`default_latency_ms` in -500..=1000, volumes in 0.0..=1.0, count-in beats ≤ 16).
- Tauri commands and events:
  - Added `settings_get` and `settings_update(patch)` commands with validation error handling via `AppError::invalid_argument`.
  - Replaced temporary TASK-35 `ui_sound_config` command with direct audio engine adjustments on `set_ui_sound_config` and `set_music_gain` during app startup and settings updates.
  - Emitted `settings_changed` event with typed payload to notify frontend subscribers.
- Frontend integration:
  - Created cached `useSettings()` hook using React 19's `useSyncExternalStore` with single `events.settingsChanged` listener.
  - Eliminated competing `aura_latency_offset` and `aurakaraoke_mic_latency` keys in favor of `settings.default_latency_ms`. Latency changed in Settings or Telemetry HUD persists in SQLite and applies across restarts.
  - Eliminated `aura_pitch_difficulty` in favor of `settings.default_difficulty`.
  - Dropped `aura_octave_tolerance` and removed legacy octave tolerance toggle from `ConsoleSettingsDeck`.
  - Eliminated `aura_ui_sfx_volume` and `aura_ui_sfx_muted` from `localStorage` in `gameAudio.ts`.
  - Added `localStorage` allow-list rule to `AGENTS.md` §6.3: verified grep finds only allow-listed keys (`aurakaraoke_highway_layout`, plus `aura_mics`/`aura_players` pending TASK-41).
- All checks pass cleanly: `cargo test --workspace` (54 tests), `pnpm harness:selftest`, `pnpm harness:smokewalk`, `pnpm verify`, and `pnpm check-release`.
<!-- SECTION:FINAL_SUMMARY:END -->
