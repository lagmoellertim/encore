---
id: doc-2
title: Roadmap
type: guide
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-16T12:00:00Z'
tags:
  - product
  - roadmap
---
# Roadmap — from today's code to the UX concept

> **Status:** agreed direction · 2026-11-02 · Target: [UX Concept](doc-1%20-%20UX-Concept.md). This document says how we get there and what stays out of v1. The steps themselves are tickets grouped into one epic per phase: `bd epic status` shows the open phases and their progress.

## Strategy

**Replace screen by screen inside the running app, not a big-bang rewrite.** The app stays runnable after every changeset. Each new screen replaces its legacy counterpart, and the legacy code is **deleted in the same phase**, so two versions of a screen never live side by side for long.

Order follows the core loop: first make the ground solid (cut, clean, reliable verification, Rust owns logic and data), then build the loop *Library → Get Ready → Sing → Results* end to end, then the screens around it.

Every screen goes through the same pipeline:

1. **Spec** in `docs/screens/` from [Screen Spec Template](../screens/doc-7%20-%20Screen-Spec-Template.md), derived from the concept. Specs are product-owner work and are tracked in [Spec Process](../process/doc-4%20-%20Spec-Process.md), not in the phases: **phases contain implementation only**, ordered so an agent can work through them while the specs they wait for are written.
2. **Missing components** added to the After Hours design system and checked in the gallery.
3. **Build** the screen in `<Stage>`/`<Screen>`, wired to real data.
4. **e2e spec** for its main path + a check through the dev harness (screenshot, console, logs).
5. **Delete** the legacy screen, its styles and any IPC only it used.

---

## Architecture rule: Rust thinks, the frontend draws

The frontend does visualization, UI, UX and presentation. Everything that computes, decides or remembers lives in Rust and reaches the frontend as **typed commands and events**.

| Concern | Today | Target |
| --- | --- | --- |
| **Pitch post-processing** (register offset / octave voting, plosive floor, latency compensation, smoothing, glitch detection) | ~30 `useRef` maps inside `GameplayView.tsx` | `encore-core` pitch pipeline, unit-tested against every invariant in AGENTS.md §6, driven by the Rust master clock. Emits per mic: corrected pitch, voicing, active note, hit state. |
| **Scoring** (note hits, golden notes, combo, accuracy, rating) | Hand-written in `GameplayView` (`noteHitsRef`, `calculateRating`); `encore-core::ScoreCalculator` exists but **is not used by the app** | One Rust scorer per mic slot, with difficulty tolerances and key transpose. Emits live score updates and the final result. |
| **Persistence**: mics, latency, difficulty, volumes, UI SFX, highway layout, scores, favorites, last key, profiles, sessions | 10 `localStorage` keys in 4 files, incl. competing latency keys | One Rust store in the app data dir (SQLite). No migration; old local data is dropped. |
| **Library queries**: search, fuzzy match, shelves, sort, filters | `.filter()` chains in `SongSelectionStage` | Rust query API (works at 10k songs); the frontend asks for "shelf X, sorted by Y, page Z". |
| **All audio**: song playback, library preview, key preview, UI sounds | Song in Rust; preview via two `HTMLAudioElement`s; UI sounds via Web Audio | One Rust `AudioEngine` with a single output stream and buses (music, preview, sfx); the webview plays nothing (bd-p0.19). Key preview uses the same preview source with the Rust pitch shifter. |
| **Downloads**: queue, progress, validation, library insert | Frontend calls the plugin and waits | Rust download manager on the plugin host (`encore-plugins`, [Plugin Host](../screens/doc-31%20-%20Plugin-Host-Spec.md)), emits progress events; the frontend only shows the Downloads tab. Song sources, downloads and Get Songs: [Get Songs Spec](../screens/doc-33%20-%20Get-Songs-Spec.md) (doc-33). |
| **Session / profile / record logic** | — | Rust. |
| **IPC types** | Hand-written duplicates in `types.ts` (400 lines) | Generated from Rust (e.g. `tauri-specta` or `ts-rs`), so the contract can't drift. |
| **Mock data** in `api.ts` (browser fallback) | Fake songs when there's no Tauri | Removed; frontend-only work uses gallery fixtures. |

What **stays** in the frontend: rendering the highway and lyrics (including purely visual interpolation between pitch events at 60 fps), animations, focus and navigation, input handling, UI sound effects, layout.

---

## Dev harness: stable testing and interactive AI debugging

**Why the current setup is fragile** (from reading legacy MCP server scripts and `src-tauri/src/mcp/`):

- The MCP server lives **inside the app**, so when the app crashes, hangs or is mid-rebuild, the AI loses its tools; even `tools/list` launches the app.
- The daemon only builds when the binary is missing, so it **silently runs stale code** after changes.
- Ports come from `hash(cwd) % 100`: two worktrees can collide, and the "is it running?" check accepts any HTTP server on that port, including another worktree's app.
- The embedded HTTP server is hand-rolled and **reads one 64 KB chunk**: requests split across TCP packets or larger bodies fail randomly.
- It answers CORS with `Access-Control-Allow-Origin: *`, so in debug builds any web page could call `eval_js` on the app.
- Screenshots go MCP → hand-rolled HTTP client → embedded WebDriver: two custom protocol layers.
- Concurrent tool calls can each start a launch; app output goes to `/dev/null`, so crashes leave no trace.

**Proposal: a standalone dev harness that owns the app, plus no server in the app.**

```
 AI client ──stdio MCP──► dev harness (Node, official MCP SDK)          long-lived, never dies with the app
                            │  app lifecycle: build → launch → restart → stop
                            │  captures app stdout/stderr + webview console into a ring buffer
                            │
                            └─WebDriver (WebdriverIO, same stack as e2e)──► encore (debug build)
                                 screenshots, keys, clicks, DOM/text,          tauri-plugin-wdio-webdriver
                                 eval JS, and debug commands via               + debug-only Tauri commands
                                 window.__TAURI__ invoke                        (cfg(debug_assertions))
```

- **Static tool list** defined in the harness: listing tools never starts the app.
- **Lifecycle tools**: `app_start` (always runs incremental `cargo build` first, so code is never stale; options: headless, muted, fake mic), `app_restart`, `app_stop`, `app_status`, `app_logs` (Rust + console, with filters).
- **UI tools** over standard WebDriver: `screenshot`, `press` (key/pad), `click`, `read_screen` (visible text + focused element + current screen), `eval_js`.
- **App tools** as debug-only Tauri commands called through WebDriver: `state` (screen, focus, store snapshot), `library`, `playback`, `audio_devices`, `inject_pitch`, `record_voice_sample`.
- **Fake mic input**: launch with a WAV file per mic as input. Pitch and scoring tests become reproducible without anyone singing, and much closer to reality than injected pitch packets.
- **Ports**: chosen free by the OS at launch and kept in the harness; nothing hashed, nothing shared between worktrees.
- **One code path**: the e2e suite and `verify.sh` use the same harness library, so it's exercised on every commit.
- **Removed**: the embedded MCP server (`src-tauri/src/mcp/`), its HTTP port, the daemon script, the legacy MCP port.

---

## Where we start (survey, 2026-11-02)

| Area | State |
| --- | --- |
| Screens | Three visual generations: legacy "Royal Indigo" (`GameplayView`, `ResultsView`, `ReadyLobbyScreen`, `ConsoleSettingsDeck`, `PluginDownloader`), half-migrated song select, After Hours design system (gallery only). |
| Dead code | Not imported anywhere: `SettingsView.tsx` (1.4k lines), `Navbar.tsx`; `GameControls.tsx` only used by the dead `SettingsView`. |
| Monoliths | `GameplayView.tsx` 3.1k lines (highway + pitch post-processing + scoring + HUD + playback); `lib.rs` 1.3k lines (every Tauri command); `App.tsx` routes with `useState` flags. |
| Out-of-scope features | Vocal FX, echo canceller + room calibration, mic monitoring ("hear yourself"), AI lyric sync / LRCLIB (`karaoke-ai-sync`). Hearing singers through the speakers returned as new work on 2026-11-16 (bd-yrh); the old monitoring and canceller are not its basis. |
| Debug tooling | Telemetry HUD (D), F9 voice recorder, pitch trace writer: always on; `debug_pitch_trace.json` is committed in the repo root. |
| Tests | 33 Rust tests, one e2e spec, no frontend unit tests; the pitch invariants are untested. |
| Plugins | JSON-RPC host plus a Python USDB/YouTube plugin, built without a plan; protocol has `search` and `download` only. Removed in bd-p0.16. |
| Uncommitted song-select work | Discarded 2026-11-02. |

---

## Phases

- **Phase 0: Clear the ground**
- **Phase 1: Foundations**
- **Phase 2: The core loop**
- **Phase 3: Get Songs**
- **Phase 4: Settings, Mic check, First run** (the first new Settings screen and latency calibration moved to Phase 2 on 2026-11-07; Phase 4 adds to them)
- **Phase 5: Players, guests, profiles, sessions**
- **Phase 6: v1 hardening**
- **Later: Bundling and distribution**

Each phase's goal and exit criteria are in its epic, its steps are that epic's child tickets, and what each landed step found is in that ticket's final summary. Decisions are `decision` beads (`bd list -t decision --all`).

## Not in v1

Party queue · game modes beyond Classic · practice / lyrics-only · phones as mics · voice range / key suggestions · vocal FX · AI lyric sync · licensing/attribution UI · lyrics search · search suggestions · song format review (own sidecar or bundle format; triggers in [Song File Format](../engineering/doc-11%20-%20Song-File-Format.md)) · writing song files (beyond plugin header edits) · **Steam integration on SteamOS** (Linux itself is a v1 platform): Steam's floating on-screen keyboard (Steamworks `ShowFloatingGamepadTextInput`; whether it works for a non-Steam shortcut has to be tested on the device) and Steam Input glyphs · **voice search through the karaoke mics** (hold Search, say a title or artist; local speech recognition, e.g. whisper.cpp, matched against the library instead of free dictation; needs no controller mic) · typing on a phone as a remote keyboard (with phones-as-mics).
