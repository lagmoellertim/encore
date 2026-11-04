---
id: TASK-29
title: Debug tooling only in debug builds
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - tooling
milestone: m-0
dependencies:
  - TASK-28
type: chore
ordinal: 13000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
| Tool | Change |
| --- | --- |
| Telemetry HUD (D) + glitch recorder | Rendered and keyed only when `import.meta.env.DEV`; the glitch detection logic stays where it is (AGENTS.md §6.6 still applies) but only runs in debug builds. |
| F9 recorder, pitch trace | Key handler only in debug builds; commands are already debug-only (TASK-22). Files go to `<app data dir>/debug/` with a timestamp instead of the working directory; the command returns the path. |
| Release check | `cargo build --release` + `npm run build` must not contain `debug_inject_pitch`, `debug_state` or the HUD (grep the bundle). |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 a release build has none of the debug tools, a debug build has all of them.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Guarded Telemetry HUD (D), live oscilloscope rendering effect, and in-flight glitch flight recorder in `GameplayView.tsx` with `import.meta.env.DEV`.
- The flight recorder glitch detection logic and telemetry point push only run in dev builds (`import.meta.env.DEV`), preserving AGENTS.md §6.6 invariant. In production builds, dead-code elimination strips the HUD, oscilloscope, and flight recorder completely from the bundle.
- Guarded F9 debug recorder key handler and top-bar debug buttons with `import.meta.env.DEV`.
- Updated Rust commands `record_voice_debug_sample` and `save_pitch_debug_trace` to write to `<app data dir>/debug/` with timestamps (`debug_singing_<timestamp>.wav`, `debug_pitch_trace_<timestamp>.json`) and return the saved path instead of writing to the working directory. Supports `AURA_DATA_DIR` override.
- Added automated release check script `scripts/check-release.sh` verifying that:
  - Frontend production build bundle does not contain `debug_inject_pitch`, `debug_state`, or HUD strings.
  - Release binary (`target/release/aura-karaoke`) does not contain `debug_inject_pitch` or `debug_state`.
  - Debug binary retains debug commands.
- Integrated bundle leak verification into `scripts/verify.sh`.
- Extended dev harness `selftest.ts` to test `record_voice_sample` and `save_pitch_debug_trace` writing to `<app data dir>/debug/`.
- Full verification passed (`./scripts/verify.sh` [Rust tests, frontend build + bundle check, dev harness self-test, native desktop UI test] and `./scripts/check-release.sh`).
<!-- SECTION:FINAL_SUMMARY:END -->
