---
id: TASK-36
title: Phase 0 review and cleanup
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
labels: []
milestone: m-0
dependencies:
  - TASK-35
type: chore
ordinal: 20000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Review of the whole phase against its exit criteria before moving on.
<!-- SECTION:DESCRIPTION:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

A review against the exit criteria found these leftovers; fixed in one cleanup commit:

- `debug_pitch_trace.json` was still tracked (TASK-18 had only added it to `.gitignore`); now untracked.
- Two app data folders: `AudioEngine` (UI sound overrides) and `library_folders.json` used `<data dir>/AuraKaraoke`, the debug commands used Tauri's `<data dir>/com.aurakaraoke.app`. `lib.rs` now resolves one folder at startup (`resolve_app_data_dir`, same path as Tauri's `app_data_dir()`), used by all three. `AURA_DATA_DIR` is now debug-only, as planned. The CWD-relative `library_folders.json` lookup is gone.
- Dead `AudioPlaybackEngine` in `playback.rs` (opened its own output stream, own `AURA_MUTE` check) deleted, with its test; mute is covered by the engine test. Two tests that silently did nothing since `songs/` was removed now run against the checked-in fixture WAV.
- UI sounds were resampled once at startup; after the engine reopened on a device with another sample rate they played at the wrong pitch and speed. The engine now rebuilds them on a rate change (test `test_ui_sounds_follow_output_rate_change`).
- TASK-34's duet check wasn't enforced: the smoke walk logged only `mic-2` active in gameplay. Cause: the lobby's unmount cleanup called `stop_mic_stream` for the same mic ids after gameplay had started them. `start_mic_stream` now returns a token and `stop_mic_stream` with a token only stops that stream. The smoke walk now fails unless `mic-1` and `mic-2` are both open in gameplay.
- `opencode.json` and [UI/UX Guidelines](../docs/design/doc-5%20-%20UI-UX-Guidelines.md) §9 pointed at the deleted `.sh` scripts and the old `aurakaraoke_*` tools.

Still open (not measured, carried into Phase 1 Findings):

- TASK-35 "done when": song position vs wall time over 60 s, switching the output device during a song, key press → UI sound latency (< 30 ms target). The smoke walk only checks that position passes 3 s.
- The harness self-test writes debug captures into the developer's real app data folder; fixed by the harness `data_dir` option in TASK-40.
- `wdio` logs `tauri-service before() failed … reading 'bind'` on every e2e run although the spec passes.
<!-- SECTION:FINAL_SUMMARY:END -->
