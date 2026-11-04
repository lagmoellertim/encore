---
id: TASK-27
title: Cut vocal FX and mic monitoring
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - audio
milestone: m-0
dependencies:
  - TASK-26
type: chore
ordinal: 11000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
These two go together: the monitor hub runs the vocal FX chain.

| Layer | Remove / change |
| --- | --- |
| `karaoke-audio` | `vocal_fx.rs`, `mic_monitor.rs`; their `pub use`. Move `soft_clip` (still used for mic gain limiting in `input.rs` and the output limiter in `playback.rs`) into a small `dsp.rs`. |
| Input | The `monitor_hub` parameter and the "feed monitor hub" branches in `input.rs`; `start_standalone_monitor_stream`. |
| Playback | The mic mix in the output callback (`mic_mono_batch`, `mic_gain`, the "mic plays while paused" branch). Output = music only, through the limiter and the master gain from TASK-24. |
| Tauri | `AppState.mic_monitor`, `mic_playback_volume`, `test_monitor_stream`; commands `get_vocal_fx_settings`, `set_vocal_fx_settings`, `get_mic_playback_volume`, `set_mic_playback_volume`, `set_media_mic_volume`; the monitor stream started when a player mic starts. |
| Frontend | Settings categories `vocalfx` and the mic volume slider in `ConsoleSettingsDeck`; the mic volume control and `aura_mic_playback_volume` key in `GameplayView`; related `api.ts` functions and types (`VocalFxConfig`, `DEFAULT_VOCAL_FX`, `VOCAL_FX_PRESETS`). |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 pitch golden test unchanged, smoke walk with a fake mic shows notes being hit, nothing from the mic is audible.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Deleted `crates/karaoke-audio/src/vocal_fx.rs` and `crates/karaoke-audio/src/mic_monitor.rs`.
- Extracted `soft_clip` into a clean `crates/karaoke-audio/src/dsp.rs` with continuous derivative and monotonicity unit tests.
- Removed monitor hub dispatch from `crates/karaoke-audio/src/input.rs` and the mic mix from `crates/karaoke-audio/src/playback.rs` (output audio = accompaniment music only through limiter and master gain).
- Removed `AppState.mic_monitor`, `mic_playback_volume`, and `test_monitor_stream` from `apps/desktop/src-tauri/src/lib.rs`.
- Removed Tauri commands `get_vocal_fx_settings`, `set_vocal_fx_settings`, `get_mic_playback_volume`, `set_mic_playback_volume`, and `set_media_mic_volume` from `lib.rs` and `apps/desktop/src/services/api.ts`.
- Removed `vocalfx` category and mic volume slider from `ConsoleSettingsDeck.tsx`.
- Removed mic mix slider from `GameplayView.tsx`.
- Verified pitch detection invariants: 10-run `pitch_golden` test in `karaoke-audio` passed bit-identically (700 frames, 0 diffs).
- Full verification passed (`cargo test --workspace` [24 tests passed], frontend build [0 errors], dev harness `selftest.ts`, dev harness `smokewalk.ts` with fake mic [0 errors], and native Tauri UI test `./scripts/test-tauri-ui.sh`).
<!-- SECTION:FINAL_SUMMARY:END -->
