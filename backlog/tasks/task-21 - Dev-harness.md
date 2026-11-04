---
id: TASK-21
title: Dev harness
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - tooling
milestone: m-0
dependencies:
  - TASK-20
type: feature
ordinal: 5000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A standalone MCP server that owns the app's lifecycle. It never runs inside the app.

**Location and runtime:** `tools/dev-harness/`, TypeScript run directly by Node ≥ 23 (native type stripping, no build step). Dependencies: `@modelcontextprotocol/sdk`, `webdriverio`. State per worktree in `target/dev-harness/` (pid file, logs, screenshots).

**Lifecycle**

- `app_start` builds before launching, so code is never stale:
  1. `npm --prefix apps/desktop run build` if any file under `apps/desktop/src`, `index.html` or the Vite/Tailwind config is newer than `apps/desktop/dist/index.html`. The debug binary embeds `dist/`, so a stale frontend build means a stale app.
  2. `cargo build --bin aura-karaoke` (incremental; build output goes to the log, errors are returned to the caller).
- Kills a leftover app from a previous harness run (pid file) before launching.
- Lifecycle calls are serialised (one at a time); concurrent UI calls wait for a running start.
- UI and app tools start the app with default options if it isn't running, and say so in their result.
- The app is killed when the harness exits.

**Tools**

| Tool | Parameters | Returns |
| --- | --- | --- |
| `app_start` | `headless` (default true), `muted` (default true), `library_dir` (default `./songs`), `fake_mics` (list of WAV paths, see TASK-22), `rebuild` (default true) | pid, WebDriver port, build summary, startup time |
| `app_restart` | same as `app_start`; omitted options reuse the last ones | same as `app_start` |
| `app_stop` | — | exit code |
| `app_status` | — | running?, pid, uptime, options, last exit code and the last 20 log lines if it crashed |
| `logs` | `since` (cursor from the previous call), `level` (min), `source` (`rust` / `webview` / `build`), `grep`, `limit` (default 200) | log lines + next cursor |
| `screenshot` | `save_to` (optional) | PNG image, saved path |
| `press` | `keys` (list, e.g. `["ArrowDown","Enter"]`), `repeat`, `delay_ms` | ok |
| `click` | `selector` or `text` or `x`/`y` | ok / not found |
| `read_screen` | `include_text` (default true) | window title, current screen (`data-screen` attribute on the root), focused element (tag, text, `data-testid`), visible text (trimmed), viewport size |
| `eval_js` | `code` (may be async; last expression or `return` value) | JSON value or the thrown error with stack |
| `app_state` | — | output of debug command `debug_state`: active mics, playback state, library size, plugins |
| `library` | `query`, `limit` | songs (via `scan_library`) |
| `audio_devices` | — | input devices (via `get_audio_devices`) |
| `inject_pitch` | `mic_id`, `midi`, `clarity` (default 0.9), `rms` (default 0.1), `duration_ms` (default 0 = one packet), `interval_ms` (default 10) | packets sent |
| `record_voice_sample` | `seconds` (default 5) | paths of the WAV and pitch trace |

Gamepad input is out of scope here (WebDriver can't emulate it); it gets a debug hook when the new input model lands in Phase 1.

**Self-test:** `node tools/dev-harness/selftest.ts` runs `app_start` → `read_screen` → `press` → `screenshot` → `eval_js` (`return 1+1`) → `logs` → `app_restart` → `app_stop` against the sample library. It's added to `verify.sh` as its own stage.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 the self-test passes twice in a row and from a second worktree at the same time.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Built standalone Dev Harness in `tools/dev-harness/` with `@modelcontextprotocol/sdk` and `webdriverio`:
  - `app-controller.ts`: Process lifecycle management, automatic stale-build detection (incremental Vite + Cargo), dynamic port binding via `:0`, PID file tracking in `target/dev-harness/app.pid`, unified log ring buffer (10,000 entries), and lifecycle serialization.
  - `tools.ts`: Implemented all 15 harness tools (`app_start`, `app_restart`, `app_stop`, `app_status`, `logs`, `screenshot`, `press`, `click`, `read_screen`, `eval_js`, `app_state`, `library`, `audio_devices`, `inject_pitch`, `record_voice_sample`).
  - `main.ts`: Standalone MCP stdio server with schema validation via Zod.
  - `selftest.ts`: Automated self-test executing full lifecycle sequence (`app_start` → `read_screen` → `press` → `screenshot` → `eval_js` → `logs` → `app_restart` → `app_stop`).
- Added Dev Harness self-test as stage `[3/4]` in `scripts/verify.sh`.
- `./scripts/verify.sh` PASSED across all 4 stages (Rust tests: 36 passed, Frontend build: passed in 1.88s, Dev harness self-test: passed, Native UI E2E test: 1 passed in 4.6s).
<!-- SECTION:FINAL_SUMMARY:END -->
