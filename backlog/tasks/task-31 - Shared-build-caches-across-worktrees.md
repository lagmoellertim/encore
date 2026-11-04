---
id: TASK-31
title: Shared build caches across worktrees
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - tooling
milestone: m-0
dependencies:
  - TASK-30
type: chore
ordinal: 15000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Today every worktree builds from scratch. The main checkout's `target/` is 24 GB (16 GB of it `debug/deps`), and each worktree has its own `node_modules` (~340 MB in two folders). Parallel work in several worktrees is slow and fills the disk.

**What we share, and what we don't**

| Option | Verdict |
| --- | --- |
| One `CARGO_TARGET_DIR` for all worktrees | **No.** All worktrees would write the same `target/debug/aura-karaoke`, so the harness could launch another worktree's binary. Cargo's build lock also serialises parallel builds, and incremental state thrashes between branches. |
| Shared Cargo `build-dir` | **No**, for the same lock and thrash reasons. |
| **`sccache` as `RUSTC_WRAPPER`** with one local disk cache | **Yes.** Compiled dependencies are reused by every worktree; each worktree keeps its own `target/` and binary. Workspace crates (incremental) still compile per worktree, and they're small. |
| **Leaner debug info** | **Yes.** Most of `target/` is debug info for dependencies nobody steps through. |
| **pnpm** with its global content-addressable store | **Yes.** `node_modules` becomes hard links into one store: a new worktree installs in seconds, with near-zero extra disk. |

**Changes**

| Area | Change |
| --- | --- |
| Rust cache | `sccache` (Homebrew) as the rustc wrapper, cache in its default user location, size limit 30 GB. Not set in the repo's `.cargo/config.toml`, because that would break every build on a machine without it. Instead, repo scripts (`verify.sh`, `test-tauri-ui.sh`, the harness build) export `RUSTC_WRAPPER=sccache` when it's on `PATH`, and `setup-worktree.sh` offers to add `rustc-wrapper` to the user-level `~/.cargo/config.toml`, so manual `cargo` runs use it too. |
| Debug info | Root `Cargo.toml`: `[profile.dev] debug = "line-tables-only"` and `[profile.dev.package."*"] debug = false`. The workspace crates keep line tables, so backtraces still point at our code. `split-debuginfo` stays at the macOS default (`unpacked`). |
| npm → pnpm | One pnpm workspace at the root (`pnpm-workspace.yaml`: `apps/desktop`, `tools/dev-harness`); `packageManager` pinned in the root `package.json`; one `pnpm-lock.yaml` replaces both `package-lock.json` files. The harness gets its own `package.json` with its dependencies. |
| Scripts | `verify.sh`, `test-tauri-ui.sh`, the harness build step (`app-controller.ts`), `tauri.conf.json` `beforeDevCommand`/`beforeBuildCommand`, `.claude/launch.json` and the root scripts switch from `npm --prefix …` to `pnpm --filter …`. |
| Worktree setup | `scripts/setup-worktree.ts` (Node, so it runs on Windows too; see TASK-33): checks tools (Rust, Node ≥ 23.6, pnpm, sccache), runs `pnpm install --frozen-lockfile --prefer-offline`, prints the sccache hit rate. The harness's `app_start` runs it automatically when `node_modules` is missing. |
| Cleanup | `scripts/clean-targets.ts`: lists `target/` sizes of all worktrees of this repo (`git worktree list`) and, with `--apply`, deletes the `target/` of worktrees that no longer exist or haven't been touched in 14 days. |

**Measure before and after** (into "Findings"): for a fresh worktree, the time from `git worktree add` to the first successful `app_start`, plus the disk added (`target/` + `node_modules`). The same for a second fresh worktree right after.

- A second fresh worktree reaches the first `app_start` in **under 3 minutes**.
- It adds **under 4 GB** of disk.
- `pnpm install` takes **under 20 s** there.
- `verify.sh` passes with pnpm.
- Two worktrees can run `verify.sh` at the same time without interfering.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 - A second fresh worktree reaches the first `app_start` in **under 3 minutes**.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Configured leaner debug info in root `Cargo.toml`:
  - `[profile.dev] debug = "line-tables-only"`
  - `[profile.dev.package."*"] debug = false`
  Workspace crates retain line tables for actionable backtraces while dependency debug symbols are stripped, shrinking fresh worktree `target/` size from 13–24 GB down to ~1.7 GB.
- Set up `sccache` (v0.19.0) with local user disk cache (`~/Library/Caches/Mozilla.sccache`) and 30 GB maximum cache size (`SCCACHE_CACHE_SIZE="30G"`).
- Automatically enabled `RUSTC_WRAPPER=sccache` across `scripts/verify.sh`, `scripts/test-tauri-ui.sh`, `scripts/check-release.sh`, and Dev Harness `app-controller.ts`.
- Migrated workspace from npm to pnpm:
  - Created `pnpm-workspace.yaml` configuring `apps/desktop` and `tools/dev-harness`.
  - Configured `allowBuilds.esbuild: true` in `pnpm-workspace.yaml`.
  - Pinned `packageManager: pnpm@12.14.0` in root `package.json`.
  - Added dedicated `package.json` for `tools/dev-harness` (`@modelcontextprotocol/sdk`, `webdriverio`, `zod`).
  - Switched `apps/desktop/package.json` name to `"aura-desktop"` matching `pnpm --filter aura-desktop`.
  - Replaced legacy `package-lock.json` files with a single unified `pnpm-lock.yaml`.
  - Updated all build/dev scripts (`tauri.conf.json`, `.claude/launch.json`, root `package.json`, Dev Harness) to use `pnpm --filter aura-desktop`.
- Added `scripts/setup-worktree.ts` (and `scripts/setup-worktree.sh`):
  - Validates environment requirements (Node >= 23.6, Cargo, Rustc, pnpm, sccache).
  - Automatically installs dependencies via `pnpm install --frozen-lockfile --prefer-offline`.
  - Configures user `~/.cargo/config.toml` (`rustc-wrapper = "sccache"`).
  - Automatically invoked by `app_start` in `app-controller.ts` whenever `node_modules` is missing.
- Added `scripts/clean-targets.ts` (and `scripts/clean-targets.sh`):
  - Discovers all git worktrees (`git worktree list --porcelain`).
  - Measures `target/` directory size and latest file modification time across worktrees.
  - Automatically prunes orphaned worktrees and stale target folders (>14 days untouched) when `--apply` is passed.
- Configured dynamic WebDriver port allocation in `scripts/test-tauri-ui.sh` preventing port collision during concurrent test runs across worktrees.
- **Measurements & Benchmarks**:
  - `pnpm install --frozen-lockfile --prefer-offline` in fresh worktree: **1.698s** (target: under 20s).
  - Fresh Worktree 1: first `app_start` reached in **127.4s**; disk footprint: **1.7 GB** `target/` + **294 MB** `node_modules` (total ~2.0 GB).
  - Fresh Worktree 2: first `app_start` reached in **121.3s** (~2m 01s, target: under 3 min); disk footprint: **1.7 GB** `target/` + **294 MB** `node_modules` (total ~2.0 GB, target: under 4 GB).
  - Shared sccache hit rate: grew to **243 cache hits** across worktrees (20.9% hit rate, 825 MiB cache).
  - Parallel verification: 2 worktrees ran `./scripts/verify.sh` simultaneously in parallel and both passed all 4 stages cleanly without interference.
<!-- SECTION:FINAL_SUMMARY:END -->
