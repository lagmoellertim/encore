---
id: TASK-19
title: Logging foundation
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - tooling
milestone: m-0
dependencies:
  - TASK-18
type: feature
ordinal: 3000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The harness can only show what the app writes.

| Change | Detail |
| --- | --- |
| Rust logging | Initialise `tracing-subscriber` in `run()` (stderr, `RUST_LOG`-style filter, default `info`, `aura=debug` in debug builds). Replace `println!`/`eprintln!` in `lib.rs` and `karaoke-audio` with `tracing` macros. |
| Webview console forwarding | Debug builds only: a small bootstrap in `main.tsx` wraps `console.{log,info,warn,error}`, `window.onerror` and `unhandledrejection`, and sends each entry to a new debug command `debug_console(level, message, stack?)`, which logs it with target `webview`. |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 a `console.error` in the webview and a Rust `warn!` both show up on the app's stderr with level and source.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Initialized `tracing-subscriber` in `aura_karaoke::run()` writing to stderr with `EnvFilter` (default `info,aura_karaoke=debug,aura=debug,webview=debug` in debug builds; `info` in release builds).
- Added debug-only `debug_console(level, message, stack)` command in `lib.rs` logging with target `webview`.
- Replaced `println!`/`eprintln!` in `crates/karaoke-audio` (`input.rs`, `playback.rs`) with `tracing` macros.
- Added webview bootstrap in `apps/desktop/src/main.tsx` intercepting `console.{log,info,warn,error}`, `window.onerror`, and `unhandledrejection` to forward messages via `debug_console` to stderr.
- Verified in `cargo test -p aura-karaoke` that both Rust `warn!` (`aura_karaoke::tests`) and webview `error` (`webview`) appear on stderr with their respective levels and sources.
- `./scripts/verify.sh` PASSED across all 3 stages.
<!-- SECTION:FINAL_SUMMARY:END -->
