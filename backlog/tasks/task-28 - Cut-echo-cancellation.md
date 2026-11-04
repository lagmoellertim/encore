---
id: TASK-28
title: Cut echo cancellation
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - audio
milestone: m-0
dependencies:
  - TASK-27
type: chore
ordinal: 12000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Echo cancellation defaults to **off**, but the canceller object still sits in the mic path whenever a speaker reference exists (always, today), and the F9 debug capture lives inside that branch.

| Layer | Remove / change |
| --- | --- |
| `karaoke-audio` | `echo_canceller.rs` (`AcousticEchoCanceller`, `SpeakerReferenceBuffer`, `measure_acoustic_delay`, configs). |
| Input | `start_mic_pitch_tracking_with_aec`, the canceller branch; the F9 debug capture moves into `MicProcessor` (one path for all mics). |
| Playback | `reference_buffer` and the reference push in the output callback; `new_with_reference` / `start_with_reference` collapse into the plain constructors. |
| Tauri | `AppState.speaker_reference`, `echo_config`; commands `get_echo_cancellation_settings`, `set_echo_cancellation_settings`, `run_room_echo_calibration`. |
| Frontend | Settings category `echo` in `ConsoleSettingsDeck`; `EchoCancellerConfig`, `EchoCalibrationResult` and the api functions. |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 pitch golden test unchanged (proves the disabled canceller was a pass-through), F9 recording still produces a WAV, smoke walk passes.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Deleted `crates/karaoke-audio/src/echo_canceller.rs` (`AcousticEchoCanceller`, `SpeakerReferenceBuffer`, `measure_acoustic_delay`, `calibrate_room_acoustics`, and configs).
- Removed `echo_canceller` module and re-export from `crates/karaoke-audio/src/lib.rs`.
- Removed echo canceller and speaker reference from `crates/karaoke-audio/src/input.rs` (`MicProcessor`, `MicPitchStream`, `start_mic_pitch_tracking_full`). The F9 debug voice capture remains unified inside `MicProcessor` (capturing all mics).
- Added unit test `test_voice_debug_recording_produces_wav` in `crates/karaoke-audio/src/input.rs` verifying that `start_voice_debug_recording` + `MicProcessor::process_samples` produces a valid WAV file.
- Cleaned `crates/karaoke-audio/src/playback.rs`: removed `reference_buffer`, `ref_mono_batch`, and the reference push from `AudioPlaybackEngine`, `render_output_samples`, and `MediaPlaybackManager`.
- Removed `speaker_reference` and `echo_config` from `AppState` and commands `get_echo_cancellation_settings`, `set_echo_cancellation_settings`, and `run_room_echo_calibration` from `apps/desktop/src-tauri/src/lib.rs`.
- Removed `EchoCancellerConfig`, `EchoCalibrationResult`, and related API functions from `apps/desktop/src/types.ts` and `apps/desktop/src/services/api.ts`.
- Removed `'echo'` category, its settings card, calibration trigger, and `ShieldCheck` icon from `apps/desktop/src/components/settings/ConsoleSettingsDeck.tsx`.
- Updated `AGENTS.md` repo map removing echo canceller.
- Verified pitch detection invariants: 10-run `pitch_golden` test in `karaoke-audio` passed bit-identically (700 frames, 0 diffs).
- Full verification passed (`cargo test --workspace` [22 tests passed], frontend build [0 errors], dev harness `selftest.ts` [all 8 steps passed], dev harness `smokewalk.ts` with fake mic [0 errors], and native Tauri UI test `./scripts/test-tauri-ui.sh`).
<!-- SECTION:FINAL_SUMMARY:END -->
