---
id: TASK-20
title: 'Dev harness: spike'
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - tooling
milestone: m-0
dependencies:
  - TASK-19
type: spike
ordinal: 4000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Prove the risky parts before building the whole thing. Throwaway script in `tools/dev-harness/spike.ts`, not committed if it fails.

Must show:

1. Spawn `target/debug/aura-karaoke` with `TAURI_WEBDRIVER_PORT=<free port>` (port chosen by binding `:0` first).
2. Attach WebdriverIO `remote()` to the embedded driver (`tauri-plugin-wdio-webdriver`) and open a session.
3. `executeScript` **returns values** (the current `eval_js` can't).
4. `browser.keys(...)` reaches the app's `keydown` handlers (real key events, not synthetic `dispatchEvent`).
5. A screenshot works while the window is **hidden** (`AURA_HEADLESS=1`).
6. `window.__TAURI_INTERNALS__.invoke('get_audio_devices')` via `executeScript` returns data.

Fallbacks, decided in the spike:

- (2) fails → drive the app through `@wdio/tauri-service` programmatically.
- (5) fails → headless means "window moved off-screen and not focused" instead of hidden.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 each point is confirmed or its fallback chosen; results go into "Findings".
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

Spike execution in `tools/dev-harness/spike.ts` confirmed all 6 items without needing fallbacks:

| # | Question / Capability | Result | Notes |
| :--- | :--- | :--- | :--- |
| 1 | Free port allocation and spawn | **CONFIRMED** | Bound `:0` to get port (e.g. 64486); app spawned with `TAURI_WEBDRIVER_PORT` and became ready in < 1s. |
| 2 | Attach WebdriverIO `remote()` | **CONFIRMED** | Direct connection to `127.0.0.1:<port>` opened session cleanly. Fallback to programmatic `@wdio/tauri-service` not needed. |
| 3 | `executeScript` return values | **CONFIRMED** | Returned primitive values (`40 + 2 = 42`) and DOM state (`document.title = "AuraKaraoke"`). |
| 4 | `browser.keys(...)` input delivery | **CONFIRMED** | `browser.keys(['ArrowDown', 'Enter'])` triggered native keydown event listeners in the webview. |
| 5 | Screenshots of hidden window | **CONFIRMED** | `browser.takeScreenshot()` successfully captured 3.8 MB Retina PNG with `AURA_HEADLESS=1` (`window.hide()`). Off-screen window fallback not needed. |
| 6 | Tauri IPC via `__TAURI_INTERNALS__.invoke` | **CONFIRMED** | Async invocation returned device array from `get_audio_devices` without error. |
<!-- SECTION:FINAL_SUMMARY:END -->
