---
id: TASK-17
title: Baseline
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - tooling
milestone: m-0
dependencies: []
type: chore
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Record where we stand so later steps can be compared.

- Run `./scripts/verify.sh`; write the result (pass/fail per stage, durations) into "Findings".
- Note known failures; don't fix them here.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 the baseline is written down.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

Initial `./scripts/verify.sh` execution results:

| Stage | Command | Status | Duration | Notes |
| :--- | :--- | :--- | :--- | :--- |
| **1. Rust Workspace Tests** | `cargo test --workspace` | **PASS** | ~18.5s (12.3s compile + 6.2s tests) | 35 passed, 0 failed across all crates (`karaoke-core`: 10, `karaoke-audio`: 20, `karaoke-ai-sync`: 4, `karaoke-plugin-host`: 1, `aura-karaoke`: 0). |
| **2. Desktop App Build** | `npm --prefix apps/desktop run build` | **PASS** | 3.84s | `tsc && vite build` succeeded with 0 errors, 2086 modules transformed. |
| **3. Full Application UI** | `./scripts/test-tauri-ui.sh` | **FAIL** | ~20s (17.7s compile + 2s wdio) | Binary compiled cleanly (`aura-karaoke`). Failed at test assertion in `tests/e2e/app.spec.ts:18:22`. |

#### Known Failures & Observations:
1. **Hard-coded track count mismatch in E2E test (`tests/e2e/app.spec.ts:18`):**
   `expect(bodyText).toContain('73 TRACKS')` failed because the host environment has 76 tracks loaded from the default music library (`Recommended• 76 TRACKS`). This confirms the necessity of Step TASK-18 (`AURA_LIBRARY_DIR` isolation and removing the hardcoded track count).
2. **WebDriver Port Binding in Sandboxed Environments:**
   When running inside restricted sandbox environments without network/port permissions, the embedded WebDriver server on port 4445 timed out during `onPrepare`. Running outside sandbox successfully launched Tauri and connected WebdriverIO to WebKit.
<!-- SECTION:FINAL_SUMMARY:END -->
