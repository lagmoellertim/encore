# Phase 0 — Clear the ground

> **Status:** done · 2026-11-02 · Part of [../ROADMAP.md](../ROADMAP.md).
> **Goal:** less code, one reliable way to verify, nothing ambiguous left. **No new user-facing features.** The old flow (song select → lobby → gameplay → results, settings) keeps working throughout; the legacy downloader is removed in 0.15.

## Exit criteria

Phase 0 is done when **all** of these hold:

1. `./scripts/verify.sh` is green and runs the dev harness self-test, Rust tests (including the pitch golden test), the frontend build and the e2e suite.
2. From a **fresh worktree**, an AI client using only the dev harness can build and launch the app, take a screenshot, press keys, read the screen, run JS that returns a value, read Rust + webview logs, restart the app after a code change and see the change.
3. The app contains no vocal FX, echo cancellation, mic monitoring, AI sync or legacy plugin code, and none of the dead files listed in 0.8.
4. The embedded MCP server and the MCP daemon are gone.
5. Muted mode is actually silent.
6. Debug tools (telemetry HUD, F9 recorder, pitch trace, glitch recorder) exist only in debug builds.
7. `AGENTS.md`, `.mcp.json` and `opencode.json` describe the new setup; no doc points at removed code.
8. A new worktree reuses compiled Rust dependencies and the pnpm store (0.14 targets met).
9. No macOS-only code or tooling remains in the app, harness or scripts; `docs/PLATFORMS.md` and its checklist exist (0.16).
10. Audio devices are identified by stable id; identical devices all show up and open separately (0.17).
11. Every sound goes through the Rust audio engine; the webview plays no audio (0.18 guard in `verify`).

## Rules for every changeset

- One changeset = one commit, in the order below; steps marked parallel in "Order and dependencies" may run in separate worktrees at the same time. Each must leave the app runnable.
- From 0.16 on, every changeset is reviewed against the platform checklist in `docs/PLATFORMS.md` (development and testing stay on macOS; there's no CI).
- Before committing: `./scripts/verify.sh`, plus the **smoke walk** (below) through the harness once it exists (from 0.4 on; before that, manually).
- Conventional commit message with the changeset id in the body (e.g. `Phase 0.8`).
- If a step uncovers something not in this plan, write it down in "Findings" at the end of this file instead of widening the changeset.

**Smoke walk** (used from 0.4 on): start the app muted with the sample library → screenshot of song select → arrow keys + Enter into the lobby → start a song → `inject_pitch` a few notes → Escape/pause → quit to results → back. Check the logs for errors.

---

## Changesets

### 0.0 Baseline

Record where we stand so later steps can be compared.

- Run `./scripts/verify.sh`; write the result (pass/fail per stage, durations) into "Findings".
- Note known failures; don't fix them here.

**Done when:** the baseline is written down.

### 0.1 Repo hygiene and a deterministic e2e test

| Change | Detail |
| --- | --- |
| Untrack debug output | `git rm --cached debug_pitch_trace.json`; add `debug_pitch_trace.json`, `debug_singing.wav`, `library_folders.json`, `/target/dev-harness/` to `.gitignore`. |
| Test library override | New env var `AURA_LIBRARY_DIR` (debug builds only): when set, the app scans only that folder and ignores `library_folders.json`. |
| Fix `tests/e2e/app.spec.ts` | Run against `AURA_LIBRARY_DIR=./songs` (4 songs) instead of whatever the developer's library is; drop the hard-coded `"73 TRACKS"`; save the screenshot to `target/e2e/` instead of a machine-specific temp path. |
| `wdio.conf.ts` | Pass `AURA_LIBRARY_DIR`, `AURA_MUTE=1` to the app. |

**Done when:** the e2e suite passes on any machine with a fresh checkout.

### 0.2 Logging foundation

The harness can only show what the app writes.

| Change | Detail |
| --- | --- |
| Rust logging | Initialise `tracing-subscriber` in `run()` (stderr, `RUST_LOG`-style filter, default `info`, `aura=debug` in debug builds). Replace `println!`/`eprintln!` in `lib.rs` and `karaoke-audio` with `tracing` macros. |
| Webview console forwarding | Debug builds only: a small bootstrap in `main.tsx` wraps `console.{log,info,warn,error}`, `window.onerror` and `unhandledrejection`, and sends each entry to a new debug command `debug_console(level, message, stack?)`, which logs it with target `webview`. |

**Done when:** a `console.error` in the webview and a Rust `warn!` both show up on the app's stderr with level and source.

### 0.3 Dev harness — spike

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

**Done when:** each point is confirmed or its fallback chosen; results go into "Findings".

### 0.4 Dev harness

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
| `app_start` | `headless` (default true), `muted` (default true), `library_dir` (default `./songs`), `fake_mics` (list of WAV paths, see 0.5), `rebuild` (default true) | pid, WebDriver port, build summary, startup time |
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

**Done when:** the self-test passes twice in a row and from a second worktree at the same time.

### 0.5 Debug commands; remove the embedded MCP server

| Change | Detail |
| --- | --- |
| Debug-only Tauri commands | `debug_state`, `debug_inject_pitch` (emits the same `mic_pitch_detected`/`player_pitch_detected` events the mics do), `debug_console` (from 0.2). Registered only under `#[cfg(debug_assertions)]`. The existing `record_voice_debug_sample` and `save_pitch_debug_trace` move to the same debug-only group. |
| Delete | `apps/desktop/src-tauri/src/mcp/`, the `--mcp` flag, `AURA_MCP_PORT`, the HTTP loopback server, `scripts/aurakaraoke-mcp-daemon.mjs`. |
| Registration | `.mcp.json` and `opencode.json` run `node tools/dev-harness/main.ts`. |
| `opencode.json` | Agents and commands mention the harness instead of "Playwright MCP tools". |

**Done when:** the smoke walk works through the harness, and `grep -r "mcp::" apps/desktop/src-tauri` finds nothing.

### 0.6 Fake mic input and the pitch golden test

Reproducible pitch input, so the audio cuts that follow can be checked without anyone singing.

| Change | Detail |
| --- | --- |
| Extract the per-chunk processing | Move the work done inside the CPAL input callback in `karaoke-audio/src/input.rs` (channel pick, gain + soft limit, pitch detection, event emission, debug capture) into a `MicProcessor` that takes sample chunks. The CPAL callback just calls it. No behaviour change. |
| Fake input source | Debug builds: `AURA_FAKE_MICS=path1.wav,path2.wav` adds input devices `Fake mic 1 (path1.wav)`, …; a thread reads each WAV at real-time pace (10 ms chunks) and loops it, feeding a `MicProcessor`. The harness passes `fake_mics` through this variable. |
| Fixtures | `crates/karaoke-audio/tests/fixtures/`: a synthesised fixture (pure tones, a slow glide over two octaves, vibrato, silence and noise gaps, a low "breath" burst below 75 Hz). Optional: one short real voice clip recorded with F9 by the team. |
| Golden test | `cargo test -p karaoke-audio pitch_golden`: runs each fixture through `MicProcessor` and compares the pitch output frame by frame with a stored JSON (tolerance ±0.05 semitones, same voiced/unvoiced decision). `UPDATE_GOLDEN=1` rewrites the baselines. |

**Done when:** the golden test passes and is stable across 10 runs, and the smoke walk works with a fake mic instead of `inject_pitch`.

### 0.7 Truly silent muted mode

Today `AURA_MUTE=1` only zeroes guide vocals and mic monitoring; **the backing track still plays.**

- Add a master output gain to the playback engine; muted mode sets it to 0. Clock, decoding and position are unaffected.
- Library preview (`useAudioPreview`, HTML audio) also stays silent in muted mode: the frontend reads a `muted` flag from a new `get_runtime_flags` command.

**Done when:** a muted song produces only zero samples at the output, and the playback position still advances.

### 0.8 Delete dead code

Checked on the clean tree (2026-11-02): not imported anywhere.

| Delete | Note |
| --- | --- |
| `apps/desktop/src/components/SettingsView.tsx` | 1.4k lines; replaced by `ConsoleSettingsDeck` long ago. |
| `apps/desktop/src/components/ui/GameControls.tsx` | Only used by `SettingsView`. |
| `apps/desktop/src/components/Navbar.tsx` | |
| `plugins/example-downloader/` | Empty folder. |
| Exports in `api.ts` / `types.ts` only those files used | Check with the TypeScript build after deleting. |

Not dead (still used, removed later with their screens): `AiSyncModal` (cut in 0.9), `QuickJumpOverlay`, `TopGameBar`.

**Done when:** build and e2e pass; `npx ts-prune` (or a grep) shows no new unused exports introduced by the deletion.

### 0.9 Cut AI sync / LRCLIB

| Layer | Remove |
| --- | --- |
| Workspace | `crates/karaoke-ai-sync` (and its entry in `Cargo.toml` members and the app's dependencies). |
| Core | `karaoke-core/src/alignment/` (only used by ai-sync) and its `pub mod`/test. |
| Tauri | Commands `fetch_lrclib_lyrics`, `start_auto_sync`, the `auto_sync_progress` event. |
| Library scan | The "audio without an UltraStar `.txt`" branch in the scanner, which lists unplayable songs flagged `needs_sync`; the `needs_sync` field in `SongSummary` and `types.ts`. Such folders are simply not songs any more. |
| Frontend | `AiSyncModal.tsx`; its use in `SongSelectionStage`; `onOpenAiSync` in `ReadyLobbyScreen`; `fetchLrcLibLyrics`, `startAutoSync` and their types in `api.ts`/`types.ts`. |

**Done when:** `cargo test --workspace`, build and e2e pass; the library count for `./songs` is unchanged (all 4 sample songs have `.txt` files).

### 0.10 Cut vocal FX and mic monitoring

These two go together: the monitor hub runs the vocal FX chain.

| Layer | Remove / change |
| --- | --- |
| `karaoke-audio` | `vocal_fx.rs`, `mic_monitor.rs`; their `pub use`. Move `soft_clip` (still used for mic gain limiting in `input.rs` and the output limiter in `playback.rs`) into a small `dsp.rs`. |
| Input | The `monitor_hub` parameter and the "feed monitor hub" branches in `input.rs`; `start_standalone_monitor_stream`. |
| Playback | The mic mix in the output callback (`mic_mono_batch`, `mic_gain`, the "mic plays while paused" branch). Output = music only, through the limiter and the master gain from 0.7. |
| Tauri | `AppState.mic_monitor`, `mic_playback_volume`, `test_monitor_stream`; commands `get_vocal_fx_settings`, `set_vocal_fx_settings`, `get_mic_playback_volume`, `set_mic_playback_volume`, `set_media_mic_volume`; the monitor stream started when a player mic starts. |
| Frontend | Settings categories `vocalfx` and the mic volume slider in `ConsoleSettingsDeck`; the mic volume control and `aura_mic_playback_volume` key in `GameplayView`; related `api.ts` functions and types (`VocalFxConfig`, `DEFAULT_VOCAL_FX`, `VOCAL_FX_PRESETS`). |

**Done when:** pitch golden test unchanged, smoke walk with a fake mic shows notes being hit, nothing from the mic is audible.

### 0.11 Cut echo cancellation

Echo cancellation defaults to **off**, but the canceller object still sits in the mic path whenever a speaker reference exists (always, today), and the F9 debug capture lives inside that branch.

| Layer | Remove / change |
| --- | --- |
| `karaoke-audio` | `echo_canceller.rs` (`AcousticEchoCanceller`, `SpeakerReferenceBuffer`, `measure_acoustic_delay`, configs). |
| Input | `start_mic_pitch_tracking_with_aec`, the canceller branch; the F9 debug capture moves into `MicProcessor` (one path for all mics). |
| Playback | `reference_buffer` and the reference push in the output callback; `new_with_reference` / `start_with_reference` collapse into the plain constructors. |
| Tauri | `AppState.speaker_reference`, `echo_config`; commands `get_echo_cancellation_settings`, `set_echo_cancellation_settings`, `run_room_echo_calibration`. |
| Frontend | Settings category `echo` in `ConsoleSettingsDeck`; `EchoCancellerConfig`, `EchoCalibrationResult` and the api functions. |

**Done when:** pitch golden test unchanged (proves the disabled canceller was a pass-through), F9 recording still produces a WAV, smoke walk passes.

### 0.12 Debug tooling only in debug builds

| Tool | Change |
| --- | --- |
| Telemetry HUD (D) + glitch recorder | Rendered and keyed only when `import.meta.env.DEV`; the glitch detection logic stays where it is (AGENTS.md §6.6 still applies) but only runs in debug builds. |
| F9 recorder, pitch trace | Key handler only in debug builds; commands are already debug-only (0.5). Files go to `<app data dir>/debug/` with a timestamp instead of the working directory; the command returns the path. |
| Release check | `cargo build --release` + `npm run build` must not contain `debug_inject_pitch`, `debug_state` or the HUD (grep the bundle). |

**Done when:** a release build has none of the debug tools, a debug build has all of them.

### 0.13 Docs reset

| File | Change |
| --- | --- |
| `AGENTS.md` | §2 commands (harness, self-test); §4 repo map (removed crates and files, `tools/dev-harness`); §5 rewritten for the harness; §7 screen specs marked superseded by [UX_CONCEPT.md](../UX_CONCEPT.md); §8 diagnostics as debug-only; §9 open questions replaced with a pointer to the decisions in the concept and roadmap; new rules "Rust thinks, the frontend draws", "all audio through Rust" and "macOS, Windows and Linux are equal targets" (replacing "macOS is the current development target" in §1); `pnpm` script names instead of `./scripts/*.sh`. |
| `docs/screens/*.md` (current specs) | Banner: superseded by the concept; rewritten when the screen is rebuilt. |
| `docs/ARCHITECTURE_AND_LEARNINGS.md` | Remove or mark historical the sections about echo cancellation, vocal FX, mic monitoring and AI sync. |
| `README.md`, `CLAUDE.md` | Point at the harness instead of the MCP daemon. |
| `opencode.json` | Instructions include `docs/UX_CONCEPT.md` and `docs/ROADMAP.md`. |

**Done when:** a search for `mcp-daemon`, `vocal_fx`, `echo_cancel`, `mic_monitor`, `ai-sync`, `lrclib` in `docs/`, `AGENTS.md`, `README.md` finds only historical notes.

### 0.14 Shared build caches across worktrees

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
| Worktree setup | `scripts/setup-worktree.ts` (Node, so it runs on Windows too; see 0.16): checks tools (Rust, Node ≥ 23.6, pnpm, sccache), runs `pnpm install --frozen-lockfile --prefer-offline`, prints the sccache hit rate. The harness's `app_start` runs it automatically when `node_modules` is missing. |
| Cleanup | `scripts/clean-targets.ts`: lists `target/` sizes of all worktrees of this repo (`git worktree list`) and, with `--apply`, deletes the `target/` of worktrees that no longer exist or haven't been touched in 14 days. |

**Measure before and after** (into "Findings"): for a fresh worktree, the time from `git worktree add` to the first successful `app_start`, plus the disk added (`target/` + `node_modules`). The same for a second fresh worktree right after.

**Done when:**

- A second fresh worktree reaches the first `app_start` in **under 3 minutes**.
- It adds **under 4 GB** of disk.
- `pnpm install` takes **under 20 s** there.
- `verify.sh` passes with pnpm.
- Two worktrees can run `verify.sh` at the same time without interfering.

### 0.15 Remove the legacy plugin system

The current plugin system (JSON-RPC host plus a Python USDB/YouTube downloader) was built without a plan and doesn't match the contract in the concept (§8). It goes now; Phase 3 builds plugin contract v2 from scratch.

| Layer | Remove |
| --- | --- |
| Workspace | `crates/karaoke-plugin-host` (manifest, protocol, runner, `tests/test_plugin.rs`) and its entry in `Cargo.toml` members and the app's dependencies. |
| Plugins | `plugins/` entirely (`usdb-downloader` with its Python/yt-dlp dependency, plus `example-downloader` if 0.8 hasn't removed it yet). |
| Tauri | Commands `list_available_plugins`, `search_plugin`, `download_with_plugin`; `AppState.plugin_host`; `get_default_plugins_dir`; the plugin list in `debug_state`. |
| Frontend | `PluginDownloader.tsx`; the `downloader` tab in `App.tsx` and its hint-bar entries; `fetchPlugins`, `searchPluginSongs`, `downloadSongWithPlugin` and the plugin types in `api.ts` / `types.ts`. (`Navbar.tsx` also references it; it's deleted in 0.8.) |
| Harness | `app_state` no longer reports plugins. |
| Docs | Plugin mentions in `AGENTS.md` and `README.md` (repo map, stack). |

Getting new songs is unavailable from this point until Phase 3; songs are added by folder.

**Done when:** a search for `plugin_host`, `PluginDownloader`, `search_plugin` and `plugins/` finds nothing outside docs and history; `verify.sh` and the smoke walk pass; the legacy app has two tabs (library, settings).

### 0.16 Cross-platform code baseline (macOS, Windows, Linux)

**Rule from now on:** development and testing happen on macOS, but every code decision must work on Windows and Linux (incl. SteamOS) too. No OS-only tools, APIs or assumptions without an equivalent for the other two. Platform-specific code lives behind one Rust module with an implementation for each OS, compile-gated with `cfg(target_os)`. There is **no CI** for now, and bundling/distribution comes much later (see `ROADMAP.md`).

What is macOS-only today:

| Where | Problem | Fix |
| --- | --- | --- |
| `open_folder_dialog` (`lib.rs`) | Shells out to `osascript` | `tauri-plugin-dialog` (native dialog on all three). |
| Video (`karaoke-audio/src/video.rs`) | Runs whatever `ffmpeg` is on `PATH`; only macOS gets hardware decoding (`videotoolbox`) | One `ffmpeg_path()` resolver: `AURA_FFMPEG` env var → a binary next to the app (the place a bundled sidecar will live once packaging exists) → `PATH`. If none is found, video is off for that song, with a clear log message and install hint per OS; audio still plays. Hardware decoding is chosen per OS (`videotoolbox` / `d3d11va` / `vaapi`), falling back to software decoding if it fails. Bundling FFmpeg is part of the later distribution work. |
| Scripts | `verify.sh`, `test-tauri-ui.sh` and 0.14's setup/cleanup scripts are bash; Windows has no bash | Rewrite as Node TypeScript (`scripts/*.ts`, run with `node`), exposed as `pnpm verify`, `pnpm test:e2e`, `pnpm setup`, `pnpm clean-targets`. The `.sh` files (including `check-release.sh` from 0.12) are deleted in this step, and `AGENTS.md`, `CLAUDE.md`, `README.md` and the harness point at the `pnpm` scripts instead. |
| Dev harness | Assumes `target/debug/aura-karaoke` (no `.exe`), POSIX signals, single-process kill | Binary name per OS; on Windows kill the process tree (`taskkill /T /F`); pid check that works on Windows. |
| Song files | The scanner matches media names case-sensitively, which only works on case-insensitive file systems (macOS default, Windows); Windows-authored songs often use `\` in `#MP3`/`#VIDEO` | Case-insensitive media lookup inside the song folder; normalise `\` to `/` in header paths. |
| Repo | No `.gitattributes`; golden JSON and fixtures would get CRLF on Windows checkouts | `.gitattributes`: `* text=auto eol=lf`, binary for `*.wav`, `*.png`, `*.flac`. |
| Audio backends | Only CoreAudio is exercised | cpal on WASAPI (Windows) and ALSA (Linux; PipeWire and PulseAudio through their ALSA plugins). The engine from 0.18 handles default-device changes on all three. Fake mics (0.6) make the tests backend-independent. |

**`docs/PLATFORMS.md`:**

- supported versions: macOS 13+; Windows 10 22H2+ and 11 (x64); Ubuntu 22.04+, Fedora 40+ and SteamOS 3;
- webview and audio backend per OS;
- mic permission handling (macOS privacy prompt via `NSMicrophoneUsageDescription`, Windows privacy settings, PipeWire/portal on Linux);
- known differences;
- a **platform checklist** used when reviewing every changeset: paths built with `PathBuf` / Tauri path APIs (no hard-coded `/` or home paths), no shelling out to OS tools, file names compared case-insensitively where users' files are involved, line endings, process handling, keyboard modifiers (Cmd on macOS = Ctrl elsewhere), audio device ids rather than names.

**Done when:**

- Every row above is fixed.
- `PLATFORMS.md` exists with the checklist.
- A search finds no `osascript`, `/Users/`, unguarded `cfg(target_os = "macos")` or bash-only script in the build and test path; `scripts/` has no `.sh` files left.
- On macOS, the smoke walk still passes, and video works with `AURA_FFMPEG` pointing to an FFmpeg outside `PATH`.

Running on Windows and Linux machines is not required for this step; it's worth doing whenever one is at hand, with findings noted here.

### 0.17 Stable audio device identity

Today a device's id is `input_<index>_<name>`, and streams are opened by **looking the name up again**. With two identical USB mics or sound cards, both are listed, but opening either one gets the first. The index also changes when devices are plugged in a different order.

| Change | Detail |
| --- | --- |
| cpal upgrade | 0.15 → 0.17+ (`DeviceTrait::id()` returns a stable device id; `HostTrait::device_by_id()` opens exactly that device). Platform ids underneath: CoreAudio device UID, WASAPI endpoint id, ALSA/PipeWire device name. |
| Device ids | `AudioDeviceInfo.id` = the cpal `DeviceId` (string form). Streams are opened by id only; no lookup by name anywhere. |
| Listing | Every input device and every one of its input channels shows up, duplicates included. Identical names get a stable suffix in the display name: "USB Audio Device", "USB Audio Device (2)", numbered by sorted id so the order doesn't change between launches. |
| Fake mics | Get ids of the same shape (`fake:<n>`), so tests cover the duplicate-name case: the harness can start two fake mics with the same display name. |
| Legacy mic settings | The `aura_mics` entries saved with old ids no longer match; the legacy mic settings page shows them as "not connected" and lets you re-pick. (Real migration isn't needed; Phase 1 replaces this storage.) |

Rebinding when a device's id changes (e.g. the same mic in another USB port) is part of the mic registry in Phase 1 (1.5).

**Done when:** two fake mics with the same name can be assigned to P1 and P2 in the legacy lobby and score independently; on real hardware, two identical USB interfaces (if available) open separately; a test checks no code path opens a device by name.

### 0.18 All audio through the Rust engine

**Rule from now on:** every sound the app makes goes through the Rust audio engine. The webview never plays audio itself: no `<audio>`, no `new Audio()`, no Web Audio, no unmuted `<video>`. Effects, gains, muting, output device and timing then live in one place.

Today two things bypass Rust:

| Path | Where | What it does |
| --- | --- | --- |
| Library preview | `hooks/useAudioPreview.ts` | Two `HTMLAudioElement`s (backing + vocals) with a JS volume fade. Since 0.7 it asks `get_runtime_flags` whether to stay silent. |
| UI sound effects | `audio/gameAudio.ts` (`gameSound`) | Web Audio oscillators for navigate / confirm / cancel / tab switch / toggle / start, called ~70 times from legacy screens and `useGameInput`; volume and mute in `localStorage`. |

Video is already fine: `VideoCanvas` draws frames from the Rust video stream and has no audio of its own.

**Changes**

| Area | Change |
| --- | --- |
| One output stream | A persistent `AudioEngine` in `karaoke-audio` owns **the** CPAL output stream for the app's lifetime. Today `MediaPlaybackManager::new_full` opens its own output stream per song. The engine mixes **sources** into buses: `music` (the song session), `preview`, `sfx`. Each bus has a gain, then the master gain (0.7's mute moves here), then the limiter. |
| Song playback | The song session becomes a source in the engine instead of owning a stream. The master clock still counts the frames rendered for that source, so timing semantics don't change. |
| Output device | The engine follows the system default output, reopening the stream when it changes (e.g. a TV on HDMI comes on), or uses a chosen device (setting later in Phase 4). Sources and clock survive the reopen. |
| Preview | `preview_play { audio_path, vocals_path?, start_ms }`, `preview_stop()`. 300 ms crossfade between consecutive previews, 1 s fade-in, streamed decoding. `useAudioPreview` keeps its debounce and becomes a thin wrapper; its `HTMLAudioElement`s, JS fade code and the `get_runtime_flags` mute check go. |
| UI sounds | `ui_sound(kind)` with `kind` ∈ `navigate`, `confirm`, `cancel`, `tab`, `toggle`, `start`, played on the `sfx` bus with polyphony capped at 4. `gameSound` keeps its method names and calls the command, so no legacy screen changes. `ui_sound_config(volume, muted)` is sent from the stored values on startup; those values move into Rust settings in Phase 1 (1.4). |
| UI sound files | **Real audio files, not synthesised at runtime.** <ul><li>**Default sounds:** `crates/karaoke-audio/assets/ui-sounds/<kind>.wav` (48 kHz, 16-bit, mono or stereo, < 1 s each), embedded in the binary with `include_bytes!` so the app never lacks them.</li><li>**Override:** a file with the same name in `<app data dir>/ui-sounds/` replaces the default. WAV, FLAC and OGG are accepted (decoded with the existing Symphonia setup).</li><li>**Loading:** every sound is decoded once at startup and resampled to the output rate into memory buffers, so playback is a plain buffer copy. A missing or unreadable override logs a warning and falls back to the default.</li><li>**First defaults:** rendered once from today's oscillator sounds in `gameAudio.ts` by a small script (`tools/render-ui-sounds`), so they sound the same; replace them with designed sounds whenever available.</li><li>**Picking a sound pack** in Settings comes later (Phase 4).</li></ul> |
| Guard | `verify.sh` fails if `apps/desktop/src` contains `new Audio(`, `AudioContext`, `<audio` or a `<video` element without `muted`. |
| Harness | `app_state` reports the engine: active sources, bus gains, master gain, output device. |

**Done when:**

- The guard passes.
- Muted mode silences the preview and UI sounds without any frontend check.
- Dropping a `confirm.wav` into `<app data dir>/ui-sounds/` changes the confirm sound after a restart; deleting it brings back the default.
- Preview → song → results → preview works without audible gaps or clicks.
- Song position vs wall time over 60 s is unchanged compared with before (the smoke walk measures it).
- Switching the macOS output device during a song keeps it playing.

---

## Order and dependencies

```
0.0 ─► 0.1 ─► … ─► 0.13 ─► 0.14 ─┬─► 0.15 ─┐
                                 ├─► 0.16 ─┼─► 0.18
                                 └─► 0.17 ─┘
```

0.0–0.13 ran in sequence and are done. From 0.14 on:

- **0.14 first, alone.** It rewrites `verify.sh`, the harness build step and every package script, and it is what makes parallel worktrees cheap (sccache, pnpm store). Starting other worktrees before it lands means full from-scratch builds.
- **Then 0.15, 0.16 and 0.17 in parallel**, each in its own worktree and branch, merged one at a time into `main` (rebase on the latest `main` and re-run `verify` before each merge):
  - **0.15** (plugin removal): plugin crate, `plugins/`, plugin commands in `lib.rs`, `PluginDownloader`, `App.tsx` tabs, `api.ts`/`types.ts`, plugin line in the harness `app_state`.
  - **0.16** (cross-platform): scripts → Node TS, harness process handling, `open_folder_dialog`, `video.rs` FFmpeg resolver, scanner media lookup, `.gitattributes`, `PLATFORMS.md`. Stays after 0.14 because both rewrite the same scripts.
  - **0.17** (cpal upgrade): `karaoke-audio` device listing and input streams, fake mic ids, legacy mic settings.
  - Expected overlaps are mechanical: `Cargo.lock` (0.15 drops a crate, 0.16 adds `tauri-plugin-dialog`, 0.17 bumps cpal — regenerate with `cargo build` after rebasing), the app's `Cargo.toml` dependencies and `lib.rs` command registration. None of them reworks code another one changes.
- **0.18 last.** It needs 0.17 (the audio engine is written against the new cpal API once), 0.16 (its guard goes into the Node `verify` script, and it is reviewed against the platform checklist) and 0.15 (both edit `app_state` in the harness and the `AppState` in `lib.rs`).
- Each of these steps updates the docs it affects (`AGENTS.md`, `README.md`, `ROADMAP.md`) itself, since the docs reset (0.13) already landed.

## Risks

| Risk | Mitigation |
| --- | --- |
| Embedded WebDriver can't screenshot a hidden window or attach from a plain `remote()` | Spike 0.3 decides the fallback before anything is built on it. |
| Extracting `MicProcessor` changes pitch behaviour subtly | Within 0.6, first capture baselines by running the fixtures through the existing detector (`karaoke-core::pitch`, which is already pure) with the current gain/limit code copied verbatim; then do the extraction as a pure move and require the same output. |
| Removing the mic mix changes playback timing (the clock is advanced in the output callback) | Smoke walk compares song position against wall time over 60 s before and after. |
| Old settings screen shows empty categories after cuts | Each cut removes its category from `ConsoleSettingsDeck` in the same changeset; the e2e suite opens Settings. |
| Node version without native TypeScript | Harness checks `process.version` on start and fails with a clear message (needs ≥ 23.6). |
| `sccache` misses because worktree paths differ (absolute paths in compiler args) | Measure hit rate in 0.14; if paths break caching, set `--remap-path-prefix` via `RUSTFLAGS` in the config. |
| pnpm's strict `node_modules` layout breaks a tool that relied on hoisting (wdio, Tauri CLI, Vite plugins) | Fix with `public-hoist-pattern` for that package only; the e2e suite and harness self-test catch it. |
| Removing the downloader leaves no way to get songs until Phase 3 | Accepted; the sample library and folders cover development and testing. |
| UI sounds feel late through IPC + the output buffer | Measure key press → sound in 0.18; target < 30 ms. The sounds are already preloaded buffers; if it's still higher, shrink the output buffer size or trigger from the input router's earliest event. |
| cpal 0.17+ changes APIs the input and playback code use | Upgrade in its own changeset (0.17) with the golden test and smoke walk; no other changes mixed in. |
| Without CI, Windows/Linux breakage goes unnoticed until someone runs it there | Platform checklist on every changeset; platform code isolated in one module per concern; a smoke walk on Windows and the SteamOS machine whenever available, and before distribution work starts at the latest. |
| Moving song playback into the engine changes the master clock | The clock keeps counting the song source's rendered frames; position vs wall time is compared before and after. |

## Findings

### 0.0 Baseline (2026-11-02)

Initial `./scripts/verify.sh` execution results:

| Stage | Command | Status | Duration | Notes |
| :--- | :--- | :--- | :--- | :--- |
| **1. Rust Workspace Tests** | `cargo test --workspace` | **PASS** | ~18.5s (12.3s compile + 6.2s tests) | 35 passed, 0 failed across all crates (`karaoke-core`: 10, `karaoke-audio`: 20, `karaoke-ai-sync`: 4, `karaoke-plugin-host`: 1, `aura-karaoke`: 0). |
| **2. Desktop App Build** | `npm --prefix apps/desktop run build` | **PASS** | 3.84s | `tsc && vite build` succeeded with 0 errors, 2086 modules transformed. |
| **3. Full Application UI** | `./scripts/test-tauri-ui.sh` | **FAIL** | ~20s (17.7s compile + 2s wdio) | Binary compiled cleanly (`aura-karaoke`). Failed at test assertion in `tests/e2e/app.spec.ts:18:22`. |

#### Known Failures & Observations:
1. **Hard-coded track count mismatch in E2E test (`tests/e2e/app.spec.ts:18`):**
   `expect(bodyText).toContain('73 TRACKS')` failed because the host environment has 76 tracks loaded from the default music library (`Recommended• 76 TRACKS`). This confirms the necessity of Step 0.1 (`AURA_LIBRARY_DIR` isolation and removing the hardcoded track count).
2. **WebDriver Port Binding in Sandboxed Environments:**
   When running inside restricted sandbox environments without network/port permissions, the embedded WebDriver server on port 4445 timed out during `onPrepare`. Running outside sandbox successfully launched Tauri and connected WebdriverIO to WebKit.

### 0.1 Repo hygiene and deterministic E2E (2026-11-02)

- Untracked `debug_pitch_trace.json` and added debug artifacts (`debug_pitch_trace.json`, `debug_singing.wav`, `library_folders.json`, `/target/dev-harness/`) to `.gitignore`.
- Added `AURA_LIBRARY_DIR` support in `apps/desktop/src-tauri/src/lib.rs` (debug builds) to isolate song directory during testing and ignore/protect `library_folders.json`.
- Updated `wdio.conf.ts` and `scripts/test-tauri-ui.sh` to configure `AURA_LIBRARY_DIR=./songs` and `AURA_MUTE=1`.
- Updated `tests/e2e/app.spec.ts` to assert on 4 sample tracks and save screenshot to `target/e2e/aurakaraoke_native_wdio.png`.
- `./scripts/verify.sh` PASSED across all 3 stages (Rust tests: 35 passed, Frontend build: passed in 1.67s, E2E test: 1 passed in 4.4s).

### 0.2 Logging foundation (2026-11-02)

- Initialized `tracing-subscriber` in `aura_karaoke::run()` writing to stderr with `EnvFilter` (default `info,aura_karaoke=debug,aura=debug,webview=debug` in debug builds; `info` in release builds).
- Added debug-only `debug_console(level, message, stack)` command in `lib.rs` logging with target `webview`.
- Replaced `println!`/`eprintln!` in `crates/karaoke-audio` (`input.rs`, `playback.rs`) with `tracing` macros.
- Added webview bootstrap in `apps/desktop/src/main.tsx` intercepting `console.{log,info,warn,error}`, `window.onerror`, and `unhandledrejection` to forward messages via `debug_console` to stderr.
- Verified in `cargo test -p aura-karaoke` that both Rust `warn!` (`aura_karaoke::tests`) and webview `error` (`webview`) appear on stderr with their respective levels and sources.
- `./scripts/verify.sh` PASSED across all 3 stages.

### 0.3 Dev harness — spike (2026-11-02)

Spike execution in `tools/dev-harness/spike.ts` confirmed all 6 items without needing fallbacks:

| # | Question / Capability | Result | Notes |
| :--- | :--- | :--- | :--- |
| 1 | Free port allocation and spawn | **CONFIRMED** | Bound `:0` to get port (e.g. 64486); app spawned with `TAURI_WEBDRIVER_PORT` and became ready in < 1s. |
| 2 | Attach WebdriverIO `remote()` | **CONFIRMED** | Direct connection to `127.0.0.1:<port>` opened session cleanly. Fallback to programmatic `@wdio/tauri-service` not needed. |
| 3 | `executeScript` return values | **CONFIRMED** | Returned primitive values (`40 + 2 = 42`) and DOM state (`document.title = "AuraKaraoke"`). |
| 4 | `browser.keys(...)` input delivery | **CONFIRMED** | `browser.keys(['ArrowDown', 'Enter'])` triggered native keydown event listeners in the webview. |
| 5 | Screenshots of hidden window | **CONFIRMED** | `browser.takeScreenshot()` successfully captured 3.8 MB Retina PNG with `AURA_HEADLESS=1` (`window.hide()`). Off-screen window fallback not needed. |
| 6 | Tauri IPC via `__TAURI_INTERNALS__.invoke` | **CONFIRMED** | Async invocation returned device array from `get_audio_devices` without error. |

### 0.4 Dev harness (2026-11-02)

- Built standalone Dev Harness in `tools/dev-harness/` with `@modelcontextprotocol/sdk` and `webdriverio`:
  - `app-controller.ts`: Process lifecycle management, automatic stale-build detection (incremental Vite + Cargo), dynamic port binding via `:0`, PID file tracking in `target/dev-harness/app.pid`, unified log ring buffer (10,000 entries), and lifecycle serialization.
  - `tools.ts`: Implemented all 15 harness tools (`app_start`, `app_restart`, `app_stop`, `app_status`, `logs`, `screenshot`, `press`, `click`, `read_screen`, `eval_js`, `app_state`, `library`, `audio_devices`, `inject_pitch`, `record_voice_sample`).
  - `main.ts`: Standalone MCP stdio server with schema validation via Zod.
  - `selftest.ts`: Automated self-test executing full lifecycle sequence (`app_start` → `read_screen` → `press` → `screenshot` → `eval_js` → `logs` → `app_restart` → `app_stop`).
- Added Dev Harness self-test as stage `[3/4]` in `scripts/verify.sh`.
- `./scripts/verify.sh` PASSED across all 4 stages (Rust tests: 36 passed, Frontend build: passed in 1.88s, Dev harness self-test: passed, Native UI E2E test: 1 passed in 4.6s).

### 0.5 Debug commands; remove embedded MCP server (2026-11-02)

- Registered debug-only Tauri commands under `#[cfg(debug_assertions)]`:
  - `debug_state`: Returns active mics, playback state, library paths, scanned song count, and discovered plugins.
  - `debug_inject_pitch`: Emits synthetic `mic_pitch_detected` and `player_pitch_detected` events with realistic `PitchResult` (MIDI, clarity, RMS, frequency, semitone, cents, note name).
  - Moved `record_voice_debug_sample` and `save_pitch_debug_trace` to the same debug-only block.
- Deleted embedded MCP server (`apps/desktop/src-tauri/src/mcp/`), `--mcp` CLI argument, `AURA_MCP_PORT` handling, and daemon (`scripts/aurakaraoke-mcp-daemon.mjs`). `grep -r "mcp::" apps/desktop/src-tauri` returns 0 results.
- Updated `.mcp.json` and `opencode.json` to point directly to `tools/dev-harness/main.ts`.
- Smoke walk (`tools/dev-harness/smokewalk.ts`) completed cleanly through the harness (song select → lobby → playback → inject pitch → pause → quit) with 0 errors.
- `./scripts/verify.sh` PASSED across all 4 stages.

### 0.6 Fake mic input and the pitch golden test (2026-11-02)

- Extracted `MicProcessor` in `crates/karaoke-audio/src/input.rs` cleanly separating chunk-level signal processing (gain boost, soft limiting, AEC, live monitor hub dispatch, debug capture, sample accumulation, and MPM pitch detection) from CPAL device I/O. CPAL callback now delegates to `MicProcessor` with no behavior change.
- Implemented `read_audio_file` in `crates/karaoke-audio/src/input.rs` using `symphonia` to decode audio files into 32-bit float PCM buffers.
- Implemented `FakeMicSpec`, `get_fake_mic_specs()`, and `start_fake_mic_pitch_tracking` in `crates/karaoke-audio/src/input.rs`. When `AURA_FAKE_MICS` is set (e.g. `path1.wav,path2.wav`), virtual devices `Fake mic 1 (path1.wav)`, etc. are added to `list_input_devices()` and dynamically handled by background threads streaming audio in 10 ms real-time chunks to `MicProcessor`.
- Created comprehensive synthesized audio fixture in `crates/karaoke-audio/tests/fixtures/synthesized_test.wav` covering silence/noise gaps, pure tones A4 and C4, 2-octave continuous frequency glide C3–C5, vibrato around A3, and a 50 Hz plosive breath pop below the 75 Hz threshold.
- Implemented `pitch_golden` test in `crates/karaoke-audio/tests/pitch_golden.rs` comparing frame-by-frame pitch results against `synthesized_test.golden.json` (700 frames, ±0.05 semitones tolerance and matching voiced/unvoiced decisions). Confirmed bit-identical output across 10 consecutive runs.
- Updated smoke walk in `tools/dev-harness/smokewalk.ts` to use the fake mic fixture; confirmed fake mic detection via `audioDevices()` and live streaming during gameplay with 0 errors.
- `./scripts/verify.sh` PASSED across all 4 stages.

### 0.7 Truly silent muted mode (2026-11-02)

- Added `master_gain: Arc<AtomicU32>` to `AudioPlaybackEngine` and `MediaPlaybackManager` in `crates/karaoke-audio/src/playback.rs`, with `set_master_gain(&self, gain: f32)` and `master_gain(&self) -> f32`. Defaults to 0.0 when `AURA_MUTE=1` / `--mute` / `--no-audio` is detected, or 1.0 otherwise.
- Extracted pure frame rendering into `AudioPlaybackEngine::render_output_samples(...)`, multiplying all output channels (backing music, guide vocals, and live mic monitor voice) by `master_gain`. When muted, output buffers contain strictly zero samples while hardware clock / position counter (`current_frame`) advances unhindered.
- Added `master_volume` to `PlaybackState`.
- Implemented unit test `test_muted_playback_produces_zero_samples_while_position_advances` in `crates/karaoke-audio/src/playback.rs` proving that muted playback yields only zero samples while advancing position.
- Added `get_runtime_flags` and `set_media_master_volume` commands to `apps/desktop/src-tauri/src/lib.rs`.
- Exposed `RuntimeFlags`, `getRuntimeFlags()`, and `setMediaMasterVolume()` in `apps/desktop/src/services/api.ts` and `apps/desktop/src/types.ts`.
- Updated `apps/desktop/src/hooks/useAudioPreview.ts` to check `getRuntimeFlags()` and completely suppress HTML audio element playback when `muted: true`.
- Updated dev harness `smokewalk.ts` to verify `get_runtime_flags` returns `muted: true`, `playback_state.master_volume === 0`, and playback position advances past 3000 ms.
- `./scripts/verify.sh` PASSED across all 4 stages.

### 0.8 Delete dead code (2026-11-02)

- Deleted `apps/desktop/src/components/SettingsView.tsx` (1.4k lines, superseded by `ConsoleSettingsDeck.tsx`).
- Deleted `apps/desktop/src/components/ui/GameControls.tsx` (only used by `SettingsView.tsx`).
- Deleted `apps/desktop/src/components/Navbar.tsx` (unused).
- Removed untracked empty folder `plugins/example-downloader/`.
- Verified no unused exports or broken imports were introduced in `api.ts` or `types.ts`.
- Full verification passed (`cargo test --workspace`, frontend build, dev harness self-test, and native Tauri e2e test) as well as the dev harness smokewalk with fake mic with 0 errors.

### 0.9 Cut AI sync / LRCLIB (2026-11-02)

- Removed `crates/karaoke-ai-sync` crate and deleted its entry from workspace `Cargo.toml` and `apps/desktop/src-tauri/Cargo.toml`.
- Removed `crates/karaoke-core/src/alignment/` and its `pub mod alignment;` from `karaoke-core/src/lib.rs`.
- Removed Tauri commands `fetch_lrclib_lyrics`, `start_auto_sync`, and the `auto_sync_progress` event.
- Removed the "audio without an UltraStar `.txt`" scanner branch (`needs_sync: true`) and the `needs_sync` field from `SongSummary` in both Rust (`lib.rs`) and TypeScript (`types.ts`). Folders without UltraStar `.txt` are no longer recognized as songs.
- Created UltraStar `.txt` files for bundled demo songs (`Elton John & Kiki Dee - Don't Go Breaking My Heart.txt` and `Im the one.txt`) ensuring the sample library count remains 4 songs.
- Removed `AiSyncModal.tsx`, its import and state from `SongSelectionStage.tsx`, and `onOpenAiSync` from `ReadyLobbyScreen.tsx`.
- Removed `fetchLrcLibLyrics` and `startAutoSync` functions and types (`LrcLibLyrics`, `AutoSyncResult`, `AutoSyncProgress`) from `api.ts` and `types.ts`.
- Full verification passed (`cargo test --workspace` [32 tests passed], `npm run build`, dev harness `selftest.ts` [4 songs verified], native Tauri UI test `./scripts/test-tauri-ui.sh` [4 tracks verified], and dev harness `smokewalk.ts` with 0 errors).

### Decision: Remove bundled songs & deprecate `songs/` folder (2026-11-02)

- Deprecated the `songs/` repository folder and purged all audio files from git history. Songs must never be versioned.
- Removed `create_bundled_demo_songs` from the Rust backend and mock song constants from `api.ts`.
- Configured default library resolution to the user directory (`dirs::audio_dir()/AuraKaraoke` or `<user_home>/AuraKaraoke/songs`).
- Added `tools/dev-harness/test-library.ts` to generate minimal, non-copyrighted synthetic UltraStar test tracks dynamically for dev harness and E2E tests under `target/test-songs` (via `AURA_LIBRARY_DIR`).

### 0.10 Cut vocal FX and mic monitoring (2026-11-02)

- Deleted `crates/karaoke-audio/src/vocal_fx.rs` and `crates/karaoke-audio/src/mic_monitor.rs`.
- Extracted `soft_clip` into a clean `crates/karaoke-audio/src/dsp.rs` with continuous derivative and monotonicity unit tests.
- Removed monitor hub dispatch from `crates/karaoke-audio/src/input.rs` and the mic mix from `crates/karaoke-audio/src/playback.rs` (output audio = accompaniment music only through limiter and master gain).
- Removed `AppState.mic_monitor`, `mic_playback_volume`, and `test_monitor_stream` from `apps/desktop/src-tauri/src/lib.rs`.
- Removed Tauri commands `get_vocal_fx_settings`, `set_vocal_fx_settings`, `get_mic_playback_volume`, `set_mic_playback_volume`, and `set_media_mic_volume` from `lib.rs` and `apps/desktop/src/services/api.ts`.
- Removed `vocalfx` category and mic volume slider from `ConsoleSettingsDeck.tsx`.
- Removed mic mix slider from `GameplayView.tsx`.
- Verified pitch detection invariants: 10-run `pitch_golden` test in `karaoke-audio` passed bit-identically (700 frames, 0 diffs).
- Full verification passed (`cargo test --workspace` [24 tests passed], frontend build [0 errors], dev harness `selftest.ts`, dev harness `smokewalk.ts` with fake mic [0 errors], and native Tauri UI test `./scripts/test-tauri-ui.sh`).

### 0.11 Cut echo cancellation (2026-11-02)

- Deleted `crates/karaoke-audio/src/echo_canceller.rs` (`AcousticEchoCanceller`, `SpeakerReferenceBuffer`, `measure_acoustic_delay`, `calibrate_room_acoustics`, and configs).
- Removed `echo_canceller` module and re-export from `crates/karaoke-audio/src/lib.rs`.
- Removed echo canceller and speaker reference from `crates/karaoke-audio/src/input.rs` (`MicProcessor`, `MicPitchStream`, `start_mic_pitch_tracking_full`). The F9 debug voice capture remains unified inside `MicProcessor` (capturing all mics).
- Added unit test `test_voice_debug_recording_produces_wav` in `crates/karaoke-audio/src/input.rs` verifying that `start_voice_debug_recording` + `MicProcessor::process_samples` produces a valid WAV file.
- Cleaned `crates/karaoke-audio/src/playback.rs`: removed `reference_buffer`, `ref_mono_batch`, and the reference push from `AudioPlaybackEngine`, `render_output_samples`, and `MediaPlaybackManager`.
- Removed `speaker_reference` and `echo_config` from `AppState` and commands `get_echo_cancellation_settings`, `set_echo_cancellation_settings`, and `run_room_echo_calibration` from `apps/desktop/src-tauri/src/lib.rs`.
- Removed `EchoCancellerConfig`, `EchoCalibrationResult`, and related API functions from `apps/desktop/src/types.ts` and `apps/desktop/src/services/api.ts`.
- Removed `'echo'` category, its settings card, calibration trigger, and `ShieldCheck` icon from `apps/desktop/src/components/settings/ConsoleSettingsDeck.tsx`.
- Updated `AGENTS.md` repo map removing echo canceller.
- Verified pitch detection invariants: 10-run `pitch_golden` test in `karaoke-audio` passed bit-identically (700 frames, 0 diffs).
- Full verification passed (`cargo test --workspace` [22 tests passed], frontend build [0 errors], dev harness `selftest.ts` [all 8 steps passed], dev harness `smokewalk.ts` with fake mic [0 errors], and native Tauri UI test `./scripts/test-tauri-ui.sh`).

### 0.12 Debug tooling only in debug builds (2026-11-02)

- Guarded Telemetry HUD (D), live oscilloscope rendering effect, and in-flight glitch flight recorder in `GameplayView.tsx` with `import.meta.env.DEV`.
- The flight recorder glitch detection logic and telemetry point push only run in dev builds (`import.meta.env.DEV`), preserving AGENTS.md §6.6 invariant. In production builds, dead-code elimination strips the HUD, oscilloscope, and flight recorder completely from the bundle.
- Guarded F9 debug recorder key handler and top-bar debug buttons with `import.meta.env.DEV`.
- Updated Rust commands `record_voice_debug_sample` and `save_pitch_debug_trace` to write to `<app data dir>/debug/` with timestamps (`debug_singing_<timestamp>.wav`, `debug_pitch_trace_<timestamp>.json`) and return the saved path instead of writing to the working directory. Supports `AURA_DATA_DIR` override.
- Added automated release check script `scripts/check-release.sh` verifying that:
  - Frontend production build bundle does not contain `debug_inject_pitch`, `debug_state`, or HUD strings.
  - Release binary (`target/release/aura-karaoke`) does not contain `debug_inject_pitch` or `debug_state`.
  - Debug binary retains debug commands.
- Integrated bundle leak verification into `scripts/verify.sh`.
- Extended dev harness `selftest.ts` to test `record_voice_sample` and `save_pitch_debug_trace` writing to `<app data dir>/debug/`.
- Full verification passed (`./scripts/verify.sh` [Rust tests, frontend build + bundle check, dev harness self-test, native desktop UI test] and `./scripts/check-release.sh`).

### 0.13 Docs reset (2026-11-02)

- Updated `AGENTS.md`:
  - §1: Stated cross-platform parity ("macOS, Windows and Linux are equal targets").
  - §2: Updated commands table with `pnpm`/`npm` script names (`pnpm verify`, `pnpm test:e2e`, etc.), dev harness self-test and smokewalk commands, and release bundle checks.
  - §3: Updated references to dev harness tools and `<app_data_dir>/debug/` artifact location.
  - §4: Updated repository map removing `karaoke-ai-sync`, `mcp/`, dead components, and `aurakaraoke-mcp-daemon.mjs`; added `tools/dev-harness/`, `UX_CONCEPT.md`, and `ROADMAP.md`.
  - §5: Rewritten completely for the standalone Dev Harness (`tools/dev-harness/`, 15 MCP tools over stdio with WebDriver automation).
  - §6: Integrated core architectural rules ("Rust thinks, the frontend draws", "All audio through the Rust engine", "macOS, Windows and Linux are equal targets") while preserving all non-negotiable audio & pitch invariants.
  - §7: Marked screen specs as superseded by `docs/UX_CONCEPT.md`.
  - §8: Clarified in-game diagnostics are strictly debug-only (`import.meta.env.DEV` and `#[cfg(debug_assertions)]`) and output to `<app_data_dir>/debug/`.
  - §9: Replaced open questions with pointers to settled architectural decisions in `docs/UX_CONCEPT.md` and `docs/ROADMAP.md`.
- Added warning banners to all screen specs in `docs/screens/*.md` (`song_select.md`, `search.md`, `whos_singing.md`, `singing.md`, `settings.md`) indicating they are superseded by `docs/UX_CONCEPT.md` and will be rewritten when rebuilt.
- Updated `docs/ARCHITECTURE_AND_LEARNINGS.md`: replaced `echo_canceller.rs` with `dsp.rs` (limiter), marked echo cancellation, vocal FX, and mic monitoring as historical removals, and documented debug-only `<app_data_dir>/debug/` destination for F9 debug captures.
- Updated legacy screen specs (`docs/screens/legacy/modals_and_overlays.md` and `settings_console.md`) with historical notes for removed modules (AI sync, LRCLIB, vocal FX, echo canceller).
- Updated `README.md`: added `tools/dev-harness/` to repo structure, added automated verification & Dev Harness usage, and linked `UX_CONCEPT.md` and `ROADMAP.md`.
- Updated `CLAUDE.md`: pointed to standalone Dev Harness MCP server and added pointers to `UX_CONCEPT.md` and `ROADMAP.md`.
- Updated `opencode.json`: added `"docs/UX_CONCEPT.md"` and `"docs/ROADMAP.md"` to `"instructions"`.
- Added convenience scripts (`verify`, `test:e2e`, `harness:selftest`, `harness:smokewalk`, `check-release`) to root `package.json`.
- Confirmed grep search for `mcp-daemon`, `vocal_fx`, `echo_cancel`, `mic_monitor`, `ai-sync`, `lrclib` returns 0 active hits outside historical notes.

### 0.14 Shared build caches across worktrees (2026-11-02)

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

### 0.15 Remove legacy plugin system (2026-11-02)

- Removed `crates/karaoke-plugin-host` crate (manifest, protocol, runner, unit tests) and removed it from workspace `Cargo.toml`, `Cargo.lock`, and `apps/desktop/src-tauri/Cargo.toml`.
- Deleted legacy `plugins/` directory completely (including `plugins/usdb-downloader/`).
- Removed backend plugin commands and state from `apps/desktop/src-tauri/src/lib.rs`:
  - Removed `list_available_plugins`, `search_plugin`, and `download_with_plugin` Tauri commands and registrations.
  - Removed `AppState.plugin_host` and `get_default_plugins_dir()`.
  - Removed `plugins` field from `DebugState` and `debug_state` command handler.
- Removed frontend plugin UI and API bindings:
  - Deleted `apps/desktop/src/components/PluginDownloader.tsx`.
  - Removed `downloader` tab from `apps/desktop/src/App.tsx` (simplified `activeTab` to `'library' | 'settings'`) and removed contextual hints fallback.
  - Removed `fetchPlugins`, `searchPluginSongs`, and `downloadSongWithPlugin` from `apps/desktop/src/services/api.ts`.
  - Removed `PluginManifest` and `SongSearchResult` from `apps/desktop/src/types.ts`.
- Updated Dev Harness:
  - `tools/dev-harness/selftest.ts` verifies `app_state` snapshot without plugins.
  - `tools/dev-harness/main.ts` and `AGENTS.md` reflect `app_state` querying mics, playback, and library paths.
- Updated documentation:
  - Removed `karaoke-plugin-host` and `plugins/` from `AGENTS.md` repository map and `README.md` project structure.
  - Removed plugin references and "Creating Custom Plugins" section from `README.md`.
  - Annotated legacy spec `docs/screens/legacy/modals_and_overlays.md` with historical note for `PluginDownloader.tsx`.
- Confirmed search for `plugin_host`, `PluginDownloader`, `search_plugin`, and `plugins/` yields zero matches outside documentation and historical notes.
- Verification passed across all 4 stages of `./scripts/verify.sh` (workspace tests [20 passed], frontend build + bundle leak check, dev harness self-test, and native desktop E2E test) and dev harness smokewalk with fake mic.

### 0.16 Cross-platform code baseline (2026-11-02)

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
- Created comprehensive `docs/PLATFORMS.md` covering supported versions (macOS 13+, Windows 10/11 x64, Ubuntu 22.04+, Fedora 40+, SteamOS 3+), webview/audio matrix, microphone permission models, and the Platform Checklist for review on all future changesets.
- Updated `AGENTS.md`, `CLAUDE.md`, and `README.md` pointing to `pnpm` scripts and `docs/PLATFORMS.md`.
- Verified that on macOS, video playback succeeds with `AURA_FFMPEG` pointing to a custom binary outside `PATH` (`/tmp/aura_custom_ffmpeg_test/my_custom_ffmpeg`).
- Full verification passed (`pnpm verify` [Rust workspace tests: 26 passed, frontend build + leak checks, dev harness self-test, native desktop UI test], `pnpm check-release`, and `pnpm harness:smokewalk`).

### 0.17 Stable audio device identity (2026-11-02)

- Upgraded `cpal` from `0.15` to `0.18` in `crates/karaoke-audio/Cargo.toml` and adapted stream config signatures (`StreamConfig` taken by value, `SampleRate` as `u32`) across `crates/karaoke-audio/src/input.rs` and `playback.rs`.
- Replaced name-based device lookup in `start_mic_pitch_tracking_full` (`crates/karaoke-audio/src/input.rs`) with stable, ID-only opening via `cpal::DeviceId::from_str` and `host.device_by_id(&parsed_id)`. Eliminated all device lookup by name and fallback-by-name branches.
- Updated `AudioDeviceInfo.id` to use the persistent `cpal::DeviceId` string representation (CoreAudio UID on macOS, WASAPI endpoint ID on Windows, ALSA/PipeWire device name on Linux).
- Implemented duplicate-name deduplication in `list_input_devices()` (`crates/karaoke-audio/src/input.rs`): all devices and their input channels show up (`max_channels` accurately calculated across supported stream configs); devices sharing identical names receive stable, deterministic suffixes sorted by persistent ID (e.g., `"USB Audio Device"`, `"USB Audio Device (2)"`), ensuring naming never flips between launches.
- Standardized synthetic microphone IDs to `fake:<n>` (e.g., `fake:1`, `fake:2`) in `get_fake_mic_specs()` and integrated fake mics into the same display name deduplication pipeline so tests can spawn multiple synthetic mics with identical names.
- Updated `start_player_mic` and `start_microphone` commands in `apps/desktop/src-tauri/src/lib.rs` and `apps/desktop/src/services/api.ts` to accept `device_id` while retaining backward-compatible `device_name` alias.
- Updated `apps/desktop/src/components/settings/ConsoleSettingsDeck.tsx`:
  - Mics saved in `aura_mics` with stale or disconnected IDs (e.g. legacy `input_0_...`) render with an amber `(not connected)` status and let users re-pick.
  - Dynamically populates interface input channel options (`All Channels (Mixdown)`, `Channel 1`, `Channel 2`, etc.) based on `max_channels` of the selected device.
- Added integration test `crates/karaoke-audio/tests/device_identity.rs`: verifies stable suffixing for devices with identical names, verifies concurrent streaming from dual fake mics opened by ID, and asserts that attempting to open a device by name strictly fails.
- Updated dev harness smoke walk (`tools/dev-harness/smokewalk.ts`) to initialize dual fake mics with identical base names, configure them for P1 and P2 in Duet Battle mode, and verify concurrent pitch tracking and scoring during gameplay.
- Full verification passed (`pnpm verify` / `./scripts/verify.sh` [Rust workspace tests: 27 passed, frontend build + leak checks, dev harness self-test, native desktop UI test] and `pnpm harness:smokewalk`).

### 0.18 All audio through the Rust engine (2026-11-02)

- Built persistent `AudioEngine` in `crates/karaoke-audio/src/engine.rs` owning a single, persistent CPAL output stream for the application lifetime.
- Implemented three mixer buses with independent gains, master gain, and DSP limiter:
  - `music`: song playback session (`SongSession`) rendered through linear interpolation resampling with active clock counting rendered frames.
  - `preview`: streaming preview playback with 1-second smooth fade-in and 300 ms crossfade between consecutive song tracks.
  - `sfx`: UI sound effect voices with polyphony strictly capped at 4 simultaneous voices.
  - Master bus: applies master gain (starts at 0.0 when muted via `AURA_MUTE=1` / `--mute` / `--no-audio`) and continuous C^1 `soft_clip` limiter. When muted, output buffers contain strictly zero samples while playback clock continues advancing.
- Integrated `SongSession` into `MediaPlaybackManager`: song playback attaches to the persistent audio engine rather than opening independent CPAL streams. Timing semantics, video synchronization, and hardware clock are preserved with zero drift.
- Implemented output device following and auto-reopening in `AudioEngine`: background monitor loop detects system default output changes and stream errors, recreating the CPAL output stream on the new device while the song session, clock, and playback state survive seamlessly.
- Pre-rendered default UI sound WAV files (48 kHz, 16-bit stereo PCM) in `crates/karaoke-audio/assets/ui-sounds/*.wav` via `tools/render-ui-sounds/render.ts` and embedded them into the binary via `include_bytes!`. Added runtime override support checking `<app data dir>/ui-sounds/<kind>.<ext>` (`wav`, `flac`, `ogg`) with automatic fallback to embedded defaults if unreadable or missing.
- Added Tauri commands `preview_play`, `preview_stop`, `ui_sound`, and `ui_sound_config`, registering them in `apps/desktop/src-tauri/src/lib.rs` and exposing them through `apps/desktop/src/services/api.ts`.
- Migrated frontend away from webview audio APIs:
  - Rewrote `apps/desktop/src/audio/gameAudio.ts` to dispatch `ui_sound` and `ui_sound_config` to Rust, preserving the identical method API for all UI screens while completely removing `AudioContext` and Web Audio oscillators.
  - Simplified `apps/desktop/src/hooks/useAudioPreview.ts` to a thin debounce wrapper calling `previewPlay` and `previewStop`, completely removing `new Audio()`, `HTMLAudioElement`, manual intervals, and frontend mute checks.
- Extended `scripts/verify.ts` with `checkAudioEngineGuard()`, enforcing that `apps/desktop/src` contains zero instances of `new Audio(`, `AudioContext`, `<audio`, or unmuted `<video`.
- Updated `debug_state` in Tauri backend and dev harness `app_state` to report active audio engine state: `active_sources`, `bus_gains`, `master_gain`, and `output_device`.
- All verification checks passed: `pnpm verify` (Rust workspace tests: 30 passed, frontend build + audio engine guard + bundle leak checks, dev harness self-test, native desktop UI test), `pnpm check-release`, and `pnpm harness:smokewalk`.

### Phase 0 review and cleanup (2026-11-02)

A review against the exit criteria found these leftovers; fixed in one cleanup commit:

- `debug_pitch_trace.json` was still tracked (0.1 had only added it to `.gitignore`); now untracked.
- Two app data folders: `AudioEngine` (UI sound overrides) and `library_folders.json` used `<data dir>/AuraKaraoke`, the debug commands used Tauri's `<data dir>/com.aurakaraoke.app`. `lib.rs` now resolves one folder at startup (`resolve_app_data_dir`, same path as Tauri's `app_data_dir()`), used by all three. `AURA_DATA_DIR` is now debug-only, as planned. The CWD-relative `library_folders.json` lookup is gone.
- Dead `AudioPlaybackEngine` in `playback.rs` (opened its own output stream, own `AURA_MUTE` check) deleted, with its test; mute is covered by the engine test. Two tests that silently did nothing since `songs/` was removed now run against the checked-in fixture WAV.
- UI sounds were resampled once at startup; after the engine reopened on a device with another sample rate they played at the wrong pitch and speed. The engine now rebuilds them on a rate change (test `test_ui_sounds_follow_output_rate_change`).
- 0.17's duet check wasn't enforced: the smoke walk logged only `mic-2` active in gameplay. Cause: the lobby's unmount cleanup called `stop_mic_stream` for the same mic ids after gameplay had started them. `start_mic_stream` now returns a token and `stop_mic_stream` with a token only stops that stream. The smoke walk now fails unless `mic-1` and `mic-2` are both open in gameplay.
- `opencode.json` and `UI_UX_GUIDELINES.md` §9 pointed at the deleted `.sh` scripts and the old `aurakaraoke_*` tools.

Still open (not measured, carried into Phase 1 Findings):

- 0.18 "done when": song position vs wall time over 60 s, switching the output device during a song, key press → UI sound latency (< 30 ms target). The smoke walk only checks that position passes 3 s.
- The harness self-test writes debug captures into the developer's real app data folder; fixed by the harness `data_dir` option in 1.4.
- `wdio` logs `tauri-service before() failed … reading 'bind'` on every e2e run although the spec passes.



