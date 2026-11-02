# Roadmap — from today's code to the UX concept

> **Status:** agreed direction · 2026-11-02 · Target: [UX_CONCEPT.md](UX_CONCEPT.md). This file says *in which order* we get there and what we throw away on the way.

## Strategy

**Replace screen by screen inside the running app, not a big-bang rewrite.** The app stays runnable after every changeset. Each new screen replaces its legacy counterpart, and the legacy code is **deleted in the same phase**, so two versions of a screen never live side by side for long.

Order follows the core loop: first make the ground solid (cut, clean, reliable verification, Rust owns logic and data), then build the loop *Library → Get Ready → Sing → Results* end to end, then the screens around it.

Every screen goes through the same pipeline:

1. **Spec** in `docs/screens/<screen>.md` from `_TEMPLATE.md`, derived from the concept. Specs are product-owner work and are tracked in [roadmap/SPECS.md](roadmap/SPECS.md), not in the phases: **phases contain implementation only**, ordered so an agent can work through them while the specs they wait for are written.
2. **Missing components** added to the After Hours design system and checked in the gallery.
3. **Build** the screen in `<Stage>`/`<Screen>`, wired to real data.
4. **e2e spec** for its main path + a check through the dev harness (screenshot, console, logs).
5. **Delete** the legacy screen, its styles and any IPC only it used.

---

## Architecture rule: Rust thinks, the frontend draws

The frontend does visualization, UI, UX and presentation. Everything that computes, decides or remembers lives in Rust and reaches the frontend as **typed commands and events**.

| Concern | Today | Target |
| --- | --- | --- |
| **Pitch post-processing** (register offset / octave voting, plosive floor, latency compensation, smoothing, glitch detection) | ~30 `useRef` maps inside `GameplayView.tsx` | `karaoke-core` pitch pipeline, unit-tested against every invariant in AGENTS.md §6, driven by the Rust master clock. Emits per mic: corrected pitch, voicing, active note, hit state. |
| **Scoring** (note hits, golden notes, combo, accuracy, rating) | Hand-written in `GameplayView` (`noteHitsRef`, `calculateRating`); `karaoke-core::ScoreCalculator` exists but **is not used by the app** | One Rust scorer per mic slot, with difficulty tolerances and key transpose. Emits live score updates and the final result. |
| **Persistence**: mics, latency, difficulty, volumes, UI SFX, highway layout, scores, favorites, last key, profiles, sessions | 10 `localStorage` keys in 4 files, incl. two competing latency keys (`aura_latency_offset`, `aurakaraoke_mic_latency`) | One Rust store in the app data dir (SQLite). No migration; old local data is dropped. |
| **Library queries**: search, fuzzy match, shelves, sort, filters | `.filter()` chains in `SongSelectionStage` | Rust query API (works at 10k songs); the frontend asks for "shelf X, sorted by Y, page Z". |
| **All audio**: song playback, library preview, key preview, UI sounds | Song in Rust; preview via two `HTMLAudioElement`s; UI sounds via Web Audio | One Rust `AudioEngine` with a single output stream and buses (music, preview, sfx); the webview plays nothing (Phase 0.18). Key preview uses the same preview source with the Rust pitch shifter. |
| **Downloads**: queue, progress, validation, library insert | Frontend calls the plugin and waits | Rust download manager, emits progress events; the frontend only shows the tray. |
| **Session / profile / record logic** | — | Rust. |
| **IPC types** | Hand-written duplicates in `types.ts` (400 lines) | Generated from Rust (e.g. `tauri-specta` or `ts-rs`), so the contract can't drift. |
| **Mock data** in `api.ts` (browser fallback) | Fake songs when there's no Tauri | Removed; frontend-only work uses gallery fixtures. |

What **stays** in the frontend: rendering the highway and lyrics (including purely visual interpolation between pitch events at 60 fps), animations, focus and navigation, input handling, UI sound effects, layout.

---

## Dev harness: stable testing and interactive AI debugging

**Why the current setup is fragile** (from reading `scripts/aurakaraoke-mcp-daemon.mjs` and `src-tauri/src/mcp/`):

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
                            └─WebDriver (WebdriverIO, same stack as e2e)──► aura-karaoke (debug build)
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
- **Removed**: the embedded MCP server (`src-tauri/src/mcp/`), its HTTP port, the daemon script, `AURA_MCP_PORT`.

---

## Where we start (survey, 2026-11-02)

| Area | State |
| --- | --- |
| Screens | Three visual generations: legacy "Royal Indigo" (`GameplayView`, `ResultsView`, `ReadyLobbyScreen`, `ConsoleSettingsDeck`, `PluginDownloader`), half-migrated song select, After Hours design system (gallery only). |
| Dead code | Not imported anywhere: `SettingsView.tsx` (1.4k lines), `Navbar.tsx`; `GameControls.tsx` only used by the dead `SettingsView`. |
| Monoliths | `GameplayView.tsx` 3.1k lines (highway + pitch post-processing + scoring + HUD + playback); `lib.rs` 1.3k lines (every Tauri command); `App.tsx` routes with `useState` flags. |
| Out-of-scope features | Vocal FX, echo canceller + room calibration, mic monitoring ("hear yourself"), AI lyric sync / LRCLIB (`karaoke-ai-sync`). |
| Debug tooling | Telemetry HUD (D), F9 voice recorder, pitch trace writer: always on; `debug_pitch_trace.json` is committed in the repo root. |
| Tests | 33 Rust tests, one e2e spec, no frontend unit tests; the pitch invariants are untested. |
| Plugins | JSON-RPC host plus a Python USDB/YouTube plugin, built without a plan; protocol has `search` and `download` only. Removed in 0.15. |
| Uncommitted song-select work | Discarded 2026-11-02. |

---

## Phase 0 — Clear the ground

*Goal: less code, one reliable way to verify. No new features.* **Full plan: [roadmap/PHASE_0.md](roadmap/PHASE_0.md).**

| # | Changeset |
| --- | --- |
| 0.0 | Baseline: record the current `verify.sh` result. |
| 0.1 | Repo hygiene (untrack debug output) and a deterministic e2e test on the sample library. |
| 0.2 | Logging foundation: `tracing` in Rust, webview console forwarded to the app log. |
| 0.3 | Dev harness spike (WebDriver attach, hidden-window screenshots, return values). |
| 0.4 | Dev harness: lifecycle, UI, log and app tools; self-test in `verify.sh`. |
| 0.5 | Debug-only Tauri commands; embedded MCP server and daemon removed. |
| 0.6 | Fake mic input from WAV files and a pitch golden test. |
| 0.7 | Muted mode that is actually silent. |
| 0.8 | Delete dead code. |
| 0.9 | Cut AI sync / LRCLIB. |
| 0.10 | Cut vocal FX and mic monitoring. |
| 0.11 | Cut echo cancellation. |
| 0.12 | Debug tooling only in debug builds. |
| 0.13 | Docs reset. |
| 0.14 | Shared build caches across worktrees: sccache, leaner debug info, pnpm workspace, setup and cleanup scripts. |
| 0.15 | Remove the legacy plugin system (plugin host crate, USDB plugin, downloader screen). |
| 0.16 | Cross-platform code baseline: no macOS-only code (native folder dialog, FFmpeg resolver, Node scripts instead of bash, case-insensitive media lookup), `docs/PLATFORMS.md` with a platform checklist. |
| 0.17 | Stable audio device identity (cpal 0.17+ device ids); identical devices all show up and open separately. |
| 0.18 | All audio through the Rust engine: one output stream and mixer; library preview and UI sounds move out of the webview. |

## Phase 1 — Foundations

*Goal: the skeleton every new screen plugs into, with logic and data on the Rust side.* **Full plan: [roadmap/PHASE_1.md](roadmap/PHASE_1.md).** Waits for no open spec.

| # | Changeset |
| --- | --- |
| 1.1 | Split `lib.rs` into modules; `AppError`. |
| 1.2 | Generated IPC types (tauri-specta spike, ts-rs fallback). |
| 1.3 | SQLite store (`karaoke-store`), schema v1, per-version song identity. |
| 1.4 | Settings in Rust; `localStorage` removed except an allow-list. |
| 1.5 | Mic registry by mic number; mics open only while a screen listens. |
| 1.6 | Library index + query API (shelves, sort, search, A–Z), format-agnostic song model. |
| 1.7 | Confirmed input map and domain model applied to the docs and `glyphs`. |
| 1.8 | Gamepad service in Rust (`gilrs`, spike first). |
| 1.9 | Input router (pad events from Rust, keyboard/mouse in the webview), text input rules. |
| 1.10 | Focus manager. |
| 1.11 | App shell and navigation (legacy screens as full-window routes). |
| 1.12 | Docs. |

## Phase 2 — The core loop (vertical slice)

*Goal: choose a song and sing it entirely on new screens; the legacy loop is gone afterwards.* Worked-out steps: [roadmap/PHASE_2.md](roadmap/PHASE_2.md). Each screen step waits only for its own spec ([roadmap/SPECS.md](roadmap/SPECS.md) S1.1) and adds the design-system components that spec lists.

| # | Changeset |
| --- | --- |
| 2.1 | **Pitch pipeline to Rust**: port the post-processing from `GameplayView` into `karaoke-core`, one test per AGENTS.md §6 invariant, recorded WAVs as fixtures via the fake mic. The old view consumes the new events: no visual change, riskiest step on its own. |
| 2.2 | **Scoring to Rust**: per-slot scorer with the 3 difficulties and key transpose, live score events, final results; replaces the frontend scoring. |
| 2.3 | **Key preview**: the Phase 0.18 preview source with pitch shift, for Get Ready. |
| 2.4 | **Header frame and shared components** (`shell.md`): header, mic strip, overlay, toast, mic palette. |
| 2.5 | **Library** (build from the approved spec → delete legacy song select). |
| 2.6 | **Get Ready**: parts, mic slots with live meters, "sing to add a mic", guest name or anonymous, difficulty, key ±6 with preview, video toggle. Deletes `ReadyLobbyScreen`. |
| 2.7 | **Sing + Pause**: a highway renderer that only draws Rust events; lanes per part, lyrics, score bar, pause menu, auto-pause on mic loss. Deletes `GameplayView`. |
| 2.8 | **Results**. Deletes `ResultsView`. |

**Done when:** concept walkthroughs A, C and E work with pad, keyboard and mouse alone, with 1, 2 and 4 mics, and a fake-mic e2e test sings a song and checks the score.

## Phase 3 — Get Songs

| # | Changeset |
| --- | --- |
| 3.1 | **Plugin contract v2** (concept §8), designed and built from scratch (the legacy plugin host is removed in 0.15), + Rust download manager with progress events. |
| 3.2 | A USDB source plugin written for v2; a tiny fake plugin for tests. |
| 3.3 | **Get Songs screen + Downloads tray + toasts**, library dedupe, "Search online" bridge; the Get Songs tab appears. |
| 3.4 | `SongWriter` for header-only edits, if a plugin needs it by then ([roadmap/SONG_FORMAT.md](roadmap/SONG_FORMAT.md)). |

## Phase 4 — Settings, Mic check, First run

| # | Changeset |
| --- | --- |
| 4.1 | **Settings** (concept §5.7 minus cut features); plugin option forms rendered from what plugins declare. Deletes `ConsoleSettingsDeck`. |
| 4.2 | **Mic check overlay** and mic identify. |
| 4.3 | **Latency test** (clap/sing), computed in Rust. |
| 4.4 | **First run** flow. |

## Phase 5 — Players: guests, profiles, sessions

| # | Changeset |
| --- | --- |
| 5.1 | Session lifecycle (auto start, manual end, survives restart, recap). |
| 5.2 | Singer picker with session line-up, profiles, guests; Players overlay. |
| 5.3 | Profiles: badge, default difficulty, personal bests, activity; "Save as profile"; event mode. |

## Phase 6 — v1 hardening

Performance at 8 mics, 10k-song libraries, error states, TV overscan, reduced motion, colour-blind note shapes, final name and logo; a smoke walk on Windows and Linux (SteamOS) machines.

---

## Much later — Bundling and distribution

Not planned in detail yet; development runs from source on macOS until then.

- Installers per OS:
  - macOS: `.dmg`, signed and notarised;
  - Windows: an MSI or NSIS installer with the WebView2 bootstrapper, signed;
  - Linux: AppImage and Flatpak (SteamOS has a read-only root), plus `.deb`.
- FFmpeg bundled as a sidecar per target (LGPL build, pinned and checksummed), into the place the 0.16 resolver already looks.
- Update mechanism, crash reporting, CI for release builds.

## Not in v1

Party queue · game modes beyond Classic · practice / lyrics-only · phones as mics · voice range / key suggestions · vocal FX · echo cancellation · mic monitoring · AI lyric sync · licensing/attribution UI · typo-tolerant search (wanted later) · song format review (own sidecar or bundle format; triggers in [roadmap/SONG_FORMAT.md](roadmap/SONG_FORMAT.md)) · writing song files (beyond plugin header edits) · **Steam integration on SteamOS** (Linux itself is a v1 platform): Steam's floating on-screen keyboard (Steamworks `ShowFloatingGamepadTextInput`; whether it works for a non-Steam shortcut has to be tested on the device) and Steam Input glyphs · **voice search through the karaoke mics** (hold Search, say a title or artist; local speech recognition, e.g. whisper.cpp, matched against the library instead of free dictation; needs no controller mic) · typing on a phone as a remote keyboard (with phones-as-mics).

## Decisions (2026-11-02)

| Topic | Decision |
| --- | --- |
| Uncommitted song-select work | Discarded. |
| Mic monitoring | Removed for now. |
| Visual language | After Hours design system for all new screens. |
| MCP | Replace with a sturdier setup (dev harness above). |
| Persistence | Rust-side store; losing existing local data is fine. |
| Frontend vs Rust | Frontend = visualization, UI, UX, presentation; logic, calculation and storage in Rust. |
| Audio | Every sound goes through the Rust audio engine (song, preview, UI sounds, later effects); the webview plays no audio. |
| Platforms | Development on macOS; every code decision must work on macOS, Windows and Linux (incl. SteamOS) from Phase 0.16 on, checked against the checklist in `docs/PLATFORMS.md`. |
| Audio devices | Identified by stable device id (+ input channel), never by name; identical devices all show up; rebinding rules in Phase 1 (1.5). |
| CI | None for now. |
| Bundling and distribution | Much later, after v1 features (section above). |
| Legacy plugin system | Removed in Phase 0 (0.15); plugin contract v2 is built fresh in Phase 3. |
| Worktrees | Share compiled Rust dependencies (sccache) and npm packages (pnpm store); each worktree keeps its own `target/` and binary (0.14). |
| Song identity | Every version of a song is its own song; stable internal id matched by path, notes fingerprint, then an unambiguous metadata fallback ([roadmap/PHASE_1.md](roadmap/PHASE_1.md) 1.3). |
| Mic listening | Mics are open only while a screen listens. |
| Search | No typo tolerance in v1; wanted later. |
| Song file format | UltraStar, read-only in v1, with a format-agnostic core ([roadmap/SONG_FORMAT.md](roadmap/SONG_FORMAT.md)). |
| Input map | Pad-first, buttons by position, labels per controller family, no type-to-search ([roadmap/SPECS.md](roadmap/SPECS.md) S1.0). |
| Input handling | Gamepads read in Rust (`gilrs`); keyboard and mouse in the webview; the meaning of inputs decided by the frontend router. |
| Text input | Physical keyboard types directly; pad opens an in-app alphabetical on-screen keyboard beside live results; platform keyboards (Steam) later where available. |
