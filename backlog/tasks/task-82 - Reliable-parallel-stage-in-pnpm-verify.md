---
id: TASK-82
title: Reliable parallel stage in pnpm verify
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:43:00Z'
updated_date: '2026-11-04T16:41:00Z'
labels:
  - tooling
dependencies: []
ordinal: 23000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
One pnpm verify run failed in the parallel stage with test-mic-registry hitting 'spawn target/debug/aura-karaoke ENOENT'; the suite passed alone and on the next run. Suspected cause: cargo build runs during the parallel stage in scripts/verify.ts and replaces the binary while harness suites spawn it. Confirm the cause and make one build finish before the stage starts, with nothing rebuilding during it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Cause of the ENOENT confirmed with a reproduction
- [x] #2 No cargo or frontend build runs during the parallel stage of pnpm verify
- [x] #3 pnpm test:e2e and harness suites run on their own still build
- [x] #4 Repeated pnpm verify runs after touching a source file pass
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 pnpm verify passes
- [x] #2 Platform checklist in the Platforms doc is walked
- [ ] #3 UI work: the full app is exercised through the dev harness and the Definition of Done in the UI/UX Guidelines doc is walked
- [x] #4 Final summary records what landed and any deviations and measurements and follow-ups
- [x] #5 Ticket is marked Done in the same conventional commit as its code and that commit names only your own paths
<!-- DOD:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-04. Two separate races in the parallel stage of `pnpm verify`, both fixed.

- **Cause of the ENOENT: any `cargo build` replaces the binary path, even with nothing to compile.** Two no-op builds gave `target/debug/aura-karaoke` a new inode with the same mtime, so this is wider than the suspected relink. The stage also ran five builds, not one: the e2e plus the four suites that default to `rebuild: true` (input router, focus, shell, smoke walk). Reproduced in a scratch crate with a 70 MB binary, so the shared target and the app stayed untouched: with 5 no-op build loops, 2 of 927 spawns failed with `spawn target/debug/probe ENOENT` and the path was missing in 0.72% of 6.1M stats; with no builds, 0 of 3,235 spawns failed and it was never missing. The original failing run's log was not available, so the match rests on the identical error.
- **Fix:** `verify.ts` sets `AURA_SKIP_BUILD=1` for the parallel stage only; `app-controller.ts` and `test-tauri-ui.ts` honour it. The self-test still does the one build before the stage. On their own, `pnpm test:e2e` compiled and passed, and an `app_start` with default options still built. `test-mic-registry` passes `rebuild: false` itself, as before, so it has never built on its own.
- **Second race, exposed by the fix:** every `AppController` shared `target/dev-harness/app.pid` and its constructor kills the PID named there, so a suite starting late killed a sibling's fresh app, which then failed with `Embedded WebDriver did not become ready ... within 20s`. Without the builds staggering startup this failed 4 of 12 stage rounds. Proven directly: a second process that only imported the module killed the first process's app. `verify.ts` now sets `AURA_HARNESS_INSTANCE` per suite, which gives each its own PID file; without it the file is still `app.pid`.
- **Measurements** (read-only watcher sampling the binary during the stage, macOS, machine load mostly 25-60 from other workspaces):
  - Before: 5 inode replacements, 1 mtime change, path missing in 350 of 155,300 samples.
  - After both fixes: 24 of 24 stage rounds passed with 0 missing, 0 replaced and no build seen in 4.1M samples.
  - 6 of 6 real `pnpm verify` runs passed after touching a frontend file, a Rust file or both, with the same zeros, plus 1 more after rebasing on `main`.
- **Deviations:** the ticket expected one fix; the PID file race is included because the first fix made it worse. Windows and Linux were not run. The change is Node `path.join` and env vars only, and the platform checklist has nothing else to apply.
- **Follow-ups:**
  - `crates/karaoke-store/tests/library_perf.rs` asserts wall-clock limits and failed 3 `pnpm verify` runs under heavy load (rescan 1.21 s and 1.65 s against 1 s, cold scan 15 s against 10 s), which is a separate source of flaky verify runs.
  - The default `app.pid` is still shared between MCP harness servers in one checkout and a self-test or suite run outside the parallel stage, so those can still kill each other's app.
  - Any `cargo build` run by hand in the same checkout during the stage can still cause the ENOENT.
<!-- SECTION:FINAL_SUMMARY:END -->
