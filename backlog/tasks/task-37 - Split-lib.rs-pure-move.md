---
id: TASK-37
title: Split lib.rs (pure move)
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels: []
milestone: m-1
dependencies: []
type: chore
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
`apps/desktop/src-tauri/src/lib.rs` (~1.2k lines after Phase 0) becomes:

```
src-tauri/src/
├── lib.rs            run(): builder, Tauri plugins, state, handler registration only
├── state.rs          AppState
├── paths.rs          the one app data dir resolver (moved from lib.rs; see below)
├── error.rs          AppError { code, message } → serialised to the frontend (replaces Result<_, String>)
├── commands/
│   ├── library.rs    folders, scan, song load
│   ├── mics.rs       devices, mic streams
│   ├── playback.rs   media playback
│   └── debug.rs      debug-only commands (cfg(debug_assertions))
└── library/
    └── scan.rs       folder walking, file resolution (resolve_*_file, resolve_path_case_insensitive)
```

No behaviour change, no command renamed. `AppError` gets introduced with codes for the errors that exist today (`not_found`, `io`, `parse`, `device`, `internal`).

`paths.rs` holds `resolve_app_data_dir` (Phase 0 cleanup): one folder, `<OS data dir>/<identifier>` like Tauri's `app_data_dir()`, `AURA_DATA_DIR` override in debug builds only. Everything that writes to disk (store, UI sound overrides, debug captures) takes its path from here; nothing calls `dirs::data_dir()` or `app.path().app_data_dir()` on its own.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 build, tests and the smoke walk pass; `lib.rs` < 150 lines.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Split `apps/desktop/src-tauri/src/lib.rs` from ~1.1k lines down to 111 lines (< 150 lines target).
- Extracted:
  - `state.rs`: `AppState` definition.
  - `paths.rs`: `resolve_app_data_dir`, `init_app_data_dir`, `app_data_dir`, `get_default_user_library_dir`, and `get_config_file_path`.
  - `error.rs`: `AppError { code, message }` with error codes (`not_found`, `io`, `parse`, `device`, `internal`) replacing `Result<_, String>` across Tauri command signatures.
  - `commands/`:
    - `library.rs`: `scan_library`, `open_folder_dialog`, `get_library_folders`, `add_library_folder`, `remove_library_folder`, `get_media_base64`, `load_song_file`, `parse_ultrastar_raw`.
    - `mics.rs`: `get_audio_devices`, `start_mic_stream`, `stop_mic_stream`, `start_microphone`, `stop_microphone`, `start_player_mic`, `stop_player_mic`, `stop_all_mics`.
    - `playback.rs`: `start_media_playback`, `pause_media_playback`, `resume_media_playback`, `seek_media_playback`, `stop_media_playback`, `get_runtime_flags`, `set_media_master_volume`, `set_media_vocal_volume`, `get_media_playback_state`, `preview_play`, `preview_stop`, `ui_sound`, `ui_sound_config`.
    - `debug.rs`: debug-only commands gated by `cfg(debug_assertions)` (`record_voice_debug_sample`, `save_pitch_debug_trace`, `debug_console`, `debug_state`, `debug_inject_pitch`).
  - `library/scan.rs`: `scan_folder_recursive`, `resolve_path_case_insensitive`, and media resolution helpers.
- All checks pass cleanly: workspace cargo tests (including pitch golden test), release checks (`pnpm check-release`), dev harness smoke walk (`pnpm harness:smokewalk`), and full verification (`pnpm verify`).
<!-- SECTION:FINAL_SUMMARY:END -->
