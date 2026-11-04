---
id: TASK-50
title: Silent tests and faster verify
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
labels:
  - tooling
milestone: m-1
dependencies: []
type: enhancement
ordinal: 14000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Test runs stole focus and verification was slow enough to discourage running it.
<!-- SECTION:DESCRIPTION:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-03.

- **Tests no longer show the window or take focus.** The window was visible in `tauri.conf.json` and hidden only in `setup()`, so every launch flashed it and macOS activated the app; the native e2e never set `AURA_HEADLESS` at all. Now the window starts hidden (`"visible": false`) and `window.rs` shows it only on a normal launch. Headless runs on macOS also skip launch activation (`activate_ignoring_other_apps(false)`) and use `ActivationPolicy::Accessory` (no Dock icon). `scripts/test-tauri-ui.ts` and `wdio.conf.ts` default to `AURA_HEADLESS=1`; `AURA_HEADLESS=0` shows the window. `is_headless()` now lives once in `window.rs` (it was duplicated in `lib.rs`, `gamepad.rs` and `commands/playback.rs`). Checked by sampling the frontmost app every 0.25 s through a full parallel `pnpm verify`: it stayed on the developer's app in all 197 samples, and the headless app ran as a UI element (no Dock icon). Harness screenshots of the never-shown window render fully. Windows and Linux need nothing extra (a never-shown window doesn't take focus); not checked on those machines yet.
- **`pnpm verify` 160 s → 55 s warm** (macOS, M-series, everything compiled):
  - `karaoke-core`, `karaoke-store`, `libsqlite3-sys` and `sha2` build with `opt-level = 3` in the dev profile, like `karaoke-audio` already did. Pitch golden test 42 s → 6.3 s (still bit-identical to the baseline), library perf test 12 s → 8.5 s, `cargo test --workspace` 58 s → 31 s. Debug builds of the app get the same speed-up in pitch detection and scanning.
  - The harness suites and the native e2e run in parallel after the self-test (each has its own port and data dir); output is buffered and printed for failures, or for all with `VERIFY_VERBOSE=1`. The slowest suite (~21 s under parallel load) sets that stage's time.
  - `tools.waitFor` replaces fixed sleeps where a state can be checked: the smoke walk waits for the song list, `get-ready`, `sing` with mics 1 and 2 open, and leaving `sing`; the mic registry test waits for the watcher to mark mic 2 missing. Smoke walk 22 s → 17 s, mic registry 6 s → 3 s when run alone. The 2 s fake-mic soak and the pause step keep their sleeps (nothing to wait on).
  - `test-library.ts` writes song files only when their content differs, so parallel runs never rescan a file mid-rewrite.
- Follow-ups: the input-router, focus and shell suites still have short fixed sleeps (1.5–4 s each); each suite's own app start (~3–5 s) is now most of its time.
<!-- SECTION:FINAL_SUMMARY:END -->
