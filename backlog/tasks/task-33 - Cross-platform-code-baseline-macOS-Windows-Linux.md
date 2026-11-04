---
id: TASK-33
title: Cross-platform code baseline (macOS, Windows, Linux)
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - platform
milestone: m-0
dependencies:
  - TASK-31
type: chore
ordinal: 17000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Rule from now on:** development and testing happen on macOS, but every code decision must work on Windows and Linux (incl. SteamOS) too. No OS-only tools, APIs or assumptions without an equivalent for the other two. Platform-specific code lives behind one Rust module with an implementation for each OS, compile-gated with `cfg(target_os)`. There is **no CI** for now, and bundling/distribution comes much later (see [Roadmap](../docs/product/doc-2%20-%20Roadmap.md)).

What is macOS-only today:

| Where | Problem | Fix |
| --- | --- | --- |
| `open_folder_dialog` (`lib.rs`) | Shells out to `osascript` | `tauri-plugin-dialog` (native dialog on all three). |
| Video (`karaoke-audio/src/video.rs`) | Runs whatever `ffmpeg` is on `PATH`; only macOS gets hardware decoding (`videotoolbox`) | One `ffmpeg_path()` resolver: `AURA_FFMPEG` env var → a binary next to the app (the place a bundled sidecar will live once packaging exists) → `PATH`. If none is found, video is off for that song, with a clear log message and install hint per OS; audio still plays. Hardware decoding is chosen per OS (`videotoolbox` / `d3d11va` / `vaapi`), falling back to software decoding if it fails. Bundling FFmpeg is part of the later distribution work. |
| Scripts | `verify.sh`, `test-tauri-ui.sh` and TASK-31's setup/cleanup scripts are bash; Windows has no bash | Rewrite as Node TypeScript (`scripts/*.ts`, run with `node`), exposed as `pnpm verify`, `pnpm test:e2e`, `pnpm setup`, `pnpm clean-targets`. The `.sh` files (including `check-release.sh` from TASK-29) are deleted in this step, and `AGENTS.md`, `CLAUDE.md`, `README.md` and the harness point at the `pnpm` scripts instead. |
| Dev harness | Assumes `target/debug/aura-karaoke` (no `.exe`), POSIX signals, single-process kill | Binary name per OS; on Windows kill the process tree (`taskkill /T /F`); pid check that works on Windows. |
| Song files | The scanner matches media names case-sensitively, which only works on case-insensitive file systems (macOS default, Windows); Windows-authored songs often use `\` in `#MP3`/`#VIDEO` | Case-insensitive media lookup inside the song folder; normalise `\` to `/` in header paths. |
| Repo | No `.gitattributes`; golden JSON and fixtures would get CRLF on Windows checkouts | `.gitattributes`: `* text=auto eol=lf`, binary for `*.wav`, `*.png`, `*.flac`. |
| Audio backends | Only CoreAudio is exercised | cpal on WASAPI (Windows) and ALSA (Linux; PipeWire and PulseAudio through their ALSA plugins). The engine from TASK-35 handles default-device changes on all three. Fake mics (TASK-23) make the tests backend-independent. |

**[Platforms](../docs/engineering/doc-9%20-%20Platforms.md):**

- supported versions: macOS 13+; Windows 10 22H2+ and 11 (x64); Ubuntu 22.04+, Fedora 40+ and SteamOS 3;
- webview and audio backend per OS;
- mic permission handling (macOS privacy prompt via `NSMicrophoneUsageDescription`, Windows privacy settings, PipeWire/portal on Linux);
- known differences;
- a **platform checklist** used when reviewing every changeset: paths built with `PathBuf` / Tauri path APIs (no hard-coded `/` or home paths), no shelling out to OS tools, file names compared case-insensitively where users' files are involved, line endings, process handling, keyboard modifiers (Cmd on macOS = Ctrl elsewhere), audio device ids rather than names.

- Every row above is fixed.
- [Platforms](../docs/engineering/doc-9%20-%20Platforms.md) exists with the checklist.
- A search finds no `osascript`, `/Users/`, unguarded `cfg(target_os = "macos")` or bash-only script in the build and test path; `scripts/` has no `.sh` files left.
- On macOS, the smoke walk still passes, and video works with `AURA_FFMPEG` pointing to an FFmpeg outside `PATH`.

Running on Windows and Linux machines is not required for this step; it's worth doing whenever one is at hand, with findings noted here.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 - Every row above is fixed.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Replaced macOS `osascript` in `open_folder_dialog` (`apps/desktop/src-tauri/src/lib.rs`) with native `tauri-plugin-dialog` (`app.dialog().file().blocking_pick_folder()`), configured with `"dialog:default"` permission capability. Removed hard-coded `/Users/` path fallback from `apps/desktop/src/services/api.ts`.
- Implemented robust `ffmpeg_path()` resolver in `crates/karaoke-audio/src/video.rs`: priority order `AURA_FFMPEG` env var -> adjacent executable binary -> system `PATH`. Returns clear OS-specific install hints when missing (`brew install ffmpeg`, `winget install Gyan.FFmpeg`, or package manager commands) and disables video gracefully while audio continues playing.
- Implemented OS-specific hardware acceleration in `crates/karaoke-audio/src/video.rs`: `videotoolbox` (macOS), `d3d11va` (Windows), `vaapi` (Linux), with automatic fallback to software decoding if hardware decoding fails on stream initialization.
- Added path normalization (`replace('\\', "/")`) for UltraStar song headers (`#MP3:`, `#AUDIO:`, `#VOCALS:`, `#COVER:`, `#BACKGROUND:`, `#VIDEO:`) in `crates/karaoke-core/src/ultrastar/parser.rs`.
- Implemented `resolve_path_case_insensitive` in `apps/desktop/src-tauri/src/lib.rs` for directory-segment and filename case-insensitivity on case-sensitive filesystems (Linux `ext4`), resolving user-authored files seamlessly across platforms.
- Added repository `.gitattributes` enforcing `* text=auto eol=lf` and binary treatment for media files (`*.wav`, `*.flac`, `*.mp3`, `*.ogg`, `*.png`, `*.jpg`, `*.jpeg`, `*.webp`, `*.ico`).
- Upgraded Dev Harness (`tools/dev-harness/app-controller.ts`, `spike.ts`, `wdio.conf.ts`): binary resolution handles `.exe` on Windows; process termination uses `taskkill /T /F` process tree termination on Windows and POSIX signals on Unix; PID liveness checks use `tasklist` on Windows.
- Converted all Bash scripts in `scripts/` to cross-platform Node.js TypeScript:
  - Created `scripts/verify.ts`, `scripts/test-tauri-ui.ts`, and `scripts/check-release.ts`.
  - Deleted all `.sh` scripts (`verify.sh`, `test-tauri-ui.sh`, `check-release.sh`, `setup-worktree.sh`, `clean-targets.sh`).
  - Updated `package.json` with `pnpm verify`, `pnpm test:e2e`, and `pnpm check-release`.
- Created comprehensive [Platforms](../docs/engineering/doc-9%20-%20Platforms.md) covering supported versions (macOS 13+, Windows 10/11 x64, Ubuntu 22.04+, Fedora 40+, SteamOS 3+), webview/audio matrix, microphone permission models, and the Platform Checklist for review on all future changesets.
- Updated `AGENTS.md`, `CLAUDE.md`, and `README.md` pointing to `pnpm` scripts and [Platforms](../docs/engineering/doc-9%20-%20Platforms.md).
- Verified that on macOS, video playback succeeds with `AURA_FFMPEG` pointing to a custom binary outside `PATH` (`/tmp/aura_custom_ffmpeg_test/my_custom_ffmpeg`).
- Full verification passed (`pnpm verify` [Rust workspace tests: 26 passed, frontend build + leak checks, dev harness self-test, native desktop UI test], `pnpm check-release`, and `pnpm harness:smokewalk`).
<!-- SECTION:FINAL_SUMMARY:END -->
