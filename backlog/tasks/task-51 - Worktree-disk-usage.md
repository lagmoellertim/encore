---
id: TASK-51
title: Worktree disk usage
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
labels:
  - tooling
milestone: m-1
dependencies: []
type: chore
ordinal: 15000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Four parallel worktrees plus the main checkout had grown to about 60 GB.
<!-- SECTION:DESCRIPTION:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-03.

Four parallel worktrees plus the main checkout took about 60 GB. Measured on the main checkout: `target/` was 28 GB, against 2.3 GB for a fresh debug build plus tests. `node_modules`, `dist` and `.git` together are about 0.6 GB.

- **Cause.** Cargo never deletes old build variants. Any change in a crate's dependency graph (a new dependency, a feature, a profile setting, a compiler update) builds a new variant next to the old ones. After Phase 1 `target/debug/deps` held 107 variants of `aura_karaoke` (10.4 GB) and 32 of `karaoke_audio` (1 GB), plus 5.4 GB of incremental caches (255 dirs). Nearly all of it was less than a day old. Every worktree also built its own 4.5 GB release binary for `pnpm check-release`. sccache shares compile *time* across worktrees, not disk: each `target/` still gets full copies. `pnpm clean-targets` only removes targets untouched for 14 days, so it never helps while worktrees are in use.
- **Ruled out:** `split-debuginfo = "packed"` on macOS. Three edit-and-rebuild cycles grew neither variant much, and packed doubled rebuild time (2.3 s → 4.7 s).
- **`scripts/prune-target.ts` (`pnpm prune-target`), run at the start of `pnpm verify`.** If `target/debug` is over `AURA_TARGET_LIMIT_GB` (default 8), it runs `cargo clean --profile dev` for the workspace crates. If that isn't enough, it cleans the whole dev profile. It always removes harness data dirs and screenshots older than a day (one data dir per `app_start`). On this checkout: 23 GB → 0 in 38 s (cleaning the workspace crates alone left it over the limit because of old third-party variants, so it fell through to the full clean). The next `pnpm verify` took 174 s instead of 55 s and left 2.4 GB.
- **Shared release build.** `check-release` builds into the main checkout's `target/` (`scripts/release-target.ts`, from `git rev-parse --git-common-dir`); `verify`'s release-leak check reads the same path. Cargo locks each profile dir separately, so this never blocks a worktree's debug builds. Old per-worktree `target/release` dirs are not deleted automatically; `rm -rf target/release` in a worktree frees them.
- Expected size per worktree is now about 2–8 GB plus one 4.5 GB release build in total, instead of growing without bound. Not yet observed over a real multi-worktree session.
<!-- SECTION:FINAL_SUMMARY:END -->
