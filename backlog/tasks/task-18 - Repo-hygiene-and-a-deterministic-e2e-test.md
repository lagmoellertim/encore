---
id: TASK-18
title: Repo hygiene and a deterministic e2e test
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - tooling
milestone: m-0
dependencies:
  - TASK-17
type: chore
ordinal: 2000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
| Change | Detail |
| --- | --- |
| Untrack debug output | `git rm --cached debug_pitch_trace.json`; add `debug_pitch_trace.json`, `debug_singing.wav`, `library_folders.json`, `/target/dev-harness/` to `.gitignore`. |
| Test library override | New env var `AURA_LIBRARY_DIR` (debug builds only): when set, the app scans only that folder and ignores `library_folders.json`. |
| Fix `tests/e2e/app.spec.ts` | Run against `AURA_LIBRARY_DIR=./songs` (4 songs) instead of whatever the developer's library is; drop the hard-coded `"73 TRACKS"`; save the screenshot to `target/e2e/` instead of a machine-specific temp path. |
| `wdio.conf.ts` | Pass `AURA_LIBRARY_DIR`, `AURA_MUTE=1` to the app. |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 the e2e suite passes on any machine with a fresh checkout.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Untracked `debug_pitch_trace.json` and added debug artifacts (`debug_pitch_trace.json`, `debug_singing.wav`, `library_folders.json`, `/target/dev-harness/`) to `.gitignore`.
- Added `AURA_LIBRARY_DIR` support in `apps/desktop/src-tauri/src/lib.rs` (debug builds) to isolate song directory during testing and ignore/protect `library_folders.json`.
- Updated `wdio.conf.ts` and `scripts/test-tauri-ui.sh` to configure `AURA_LIBRARY_DIR=./songs` and `AURA_MUTE=1`.
- Updated `tests/e2e/app.spec.ts` to assert on 4 sample tracks and save screenshot to `target/e2e/aurakaraoke_native_wdio.png`.
- `./scripts/verify.sh` PASSED across all 3 stages (Rust tests: 35 passed, Frontend build: passed in 1.67s, E2E test: 1 passed in 4.4s).
<!-- SECTION:FINAL_SUMMARY:END -->
