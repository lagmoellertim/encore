---
id: m-0
title: "Phase 0: Clear the ground"
---

## Description

**Goal:** less code, one reliable way to verify, nothing ambiguous left. **No new user-facing features.** The old flow (song select → lobby → gameplay → results, settings) keeps working throughout; the legacy downloader is removed in TASK-32.

**Status:** done 2026-11-02.

### Exit criteria

Phase 0 is done when **all** of these hold:

1. `./scripts/verify.sh` is green and runs the dev harness self-test, Rust tests (including the pitch golden test), the frontend build and the e2e suite.
2. From a **fresh worktree**, an AI client using only the dev harness can build and launch the app, take a screenshot, press keys, read the screen, run JS that returns a value, read Rust + webview logs, restart the app after a code change and see the change.
3. The app contains no vocal FX, echo cancellation, mic monitoring, AI sync or legacy plugin code, and none of the dead files listed in TASK-25.
4. The embedded MCP server and the MCP daemon are gone.
5. Muted mode is actually silent.
6. Debug tools (telemetry HUD, F9 recorder, pitch trace, glitch recorder) exist only in debug builds.
7. `AGENTS.md`, `.mcp.json` and `opencode.json` describe the new setup; no doc points at removed code.
8. A new worktree reuses compiled Rust dependencies and the pnpm store (TASK-31 targets met).
9. No macOS-only code or tooling remains in the app, harness or scripts; [Platforms](../docs/engineering/doc-9%20-%20Platforms.md) and its checklist exist (TASK-33).
10. Audio devices are identified by stable id; identical devices all show up and open separately (TASK-34).
11. Every sound goes through the Rust audio engine; the webview plays no audio (TASK-35 guard in `verify`).

### Rules for every changeset

- One changeset = one commit, in the order below; steps marked parallel in "Order and dependencies" may run in separate worktrees at the same time. Each must leave the app runnable.
- From TASK-33 on, every changeset is reviewed against the platform checklist in [Platforms](../docs/engineering/doc-9%20-%20Platforms.md) (development and testing stay on macOS; there's no CI).
- Before committing: `./scripts/verify.sh`, plus the **smoke walk** (below) through the harness once it exists (from TASK-21 on; before that, manually).
- Conventional commit message with the changeset id in the body (e.g. `Phase 0.8`).
- If a step uncovers something not in this plan, write it down in "Findings" at the end of this file instead of widening the changeset.

**Smoke walk** (used from TASK-21 on): start the app muted with the sample library → screenshot of song select → arrow keys + Enter into the lobby → start a song → `inject_pitch` a few notes → Escape/pause → quit to results → back. Check the logs for errors.

### Order and dependencies

0.0–TASK-30 ran in sequence and are done. From TASK-31 on:

- **TASK-31 first, alone.** It rewrites `verify.sh`, the harness build step and every package script, and it is what makes parallel worktrees cheap (sccache, pnpm store). Starting other worktrees before it lands means full from-scratch builds.
- **Then TASK-32, TASK-33 and TASK-34 in parallel**, each in its own worktree and branch, merged one at a time into `main` (rebase on the latest `main` and re-run `verify` before each merge):
  - **TASK-32** (plugin removal): plugin crate, `plugins/`, plugin commands in `lib.rs`, `PluginDownloader`, `App.tsx` tabs, `api.ts`/`types.ts`, plugin line in the harness `app_state`.
  - **TASK-33** (cross-platform): scripts → Node TS, harness process handling, `open_folder_dialog`, `video.rs` FFmpeg resolver, scanner media lookup, `.gitattributes`, [Platforms](../docs/engineering/doc-9%20-%20Platforms.md). Stays after TASK-31 because both rewrite the same scripts.
  - **TASK-34** (cpal upgrade): `karaoke-audio` device listing and input streams, fake mic ids, legacy mic settings.
  - Expected overlaps are mechanical: `Cargo.lock` (TASK-32 drops a crate, TASK-33 adds `tauri-plugin-dialog`, TASK-34 bumps cpal — regenerate with `cargo build` after rebasing), the app's `Cargo.toml` dependencies and `lib.rs` command registration. None of them reworks code another one changes.
- **TASK-35 last.** It needs TASK-34 (the audio engine is written against the new cpal API once), TASK-33 (its guard goes into the Node `verify` script, and it is reviewed against the platform checklist) and TASK-32 (both edit `app_state` in the harness and the `AppState` in `lib.rs`).
- Each of these steps updates the docs it affects (`AGENTS.md`, `README.md`, [Roadmap](../docs/product/doc-2%20-%20Roadmap.md)) itself, since the docs reset (TASK-30) already landed.

### Risks

| Risk | Mitigation |
| --- | --- |
| Embedded WebDriver can't screenshot a hidden window or attach from a plain `remote()` | Spike TASK-20 decides the fallback before anything is built on it. |
| Extracting `MicProcessor` changes pitch behaviour subtly | Within TASK-23, first capture baselines by running the fixtures through the existing detector (`karaoke-core::pitch`, which is already pure) with the current gain/limit code copied verbatim; then do the extraction as a pure move and require the same output. |
| Removing the mic mix changes playback timing (the clock is advanced in the output callback) | Smoke walk compares song position against wall time over 60 s before and after. |
| Old settings screen shows empty categories after cuts | Each cut removes its category from `ConsoleSettingsDeck` in the same changeset; the e2e suite opens Settings. |
| Node version without native TypeScript | Harness checks `process.version` on start and fails with a clear message (needs ≥ 23.6). |
| `sccache` misses because worktree paths differ (absolute paths in compiler args) | Measure hit rate in TASK-31; if paths break caching, set `--remap-path-prefix` via `RUSTFLAGS` in the config. |
| pnpm's strict `node_modules` layout breaks a tool that relied on hoisting (wdio, Tauri CLI, Vite plugins) | Fix with `public-hoist-pattern` for that package only; the e2e suite and harness self-test catch it. |
| Removing the downloader leaves no way to get songs until Phase 3 | Accepted; the sample library and folders cover development and testing. |
| UI sounds feel late through IPC + the output buffer | Measure key press → sound in TASK-35; target < 30 ms. The sounds are already preloaded buffers; if it's still higher, shrink the output buffer size or trigger from the input router's earliest event. |
| cpal 0.17+ changes APIs the input and playback code use | Upgrade in its own changeset (TASK-34) with the golden test and smoke walk; no other changes mixed in. |
| Without CI, Windows/Linux breakage goes unnoticed until someone runs it there | Platform checklist on every changeset; platform code isolated in one module per concern; a smoke walk on Windows and the SteamOS machine whenever available, and before distribution work starts at the latest. |
| Moving song playback into the engine changes the master clock | The clock keeps counting the song source's rendered frames; position vs wall time is compared before and after. |
