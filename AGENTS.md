# AuraKaraoke — Agent & Developer Handbook

Read this first. It says what the product is, where the code lives, how to verify and commit, and which rules must never break. Deeper material is linked, not repeated.

---

## 1. The product in one paragraph

AuraKaraoke is **party karaoke for a TV**: a group on the couch, usually 2–4 people and sometimes 8 or more, passing microphones around and singing UltraStar songs. It is driven equally by game controller, keyboard and mouse, and is designed at 1920×1080 to be read from about 3 m away. Players and mics are separate concepts (a mic has a fixed number and color; a player is just a name), and the singing screen scales by song *part*, not by person. "AuraKaraoke" is the repository's working name; the final game name and logo are still open.

**Stack (decided):** Rust workspace (pitch detection, audio, video) + Tauri v2 desktop app with a React 19 / TypeScript / Tailwind frontend and an HTML5 canvas for the note highway. macOS, Windows and Linux are equal targets.

---

## 2. Commands

| Task | Command | Notes |
| :--- | :--- | :--- |
| Verify everything | `pnpm verify` | Rust tests → bindings freshness → frontend build + bundle leak check → dev harness self-test → harness suites (input router, focus, shell, mic registry, smoke walk) and native UI test in parallel. About 1 min warm; failing runs print their output (`VERIFY_VERBOSE=1` prints all). Run before every commit. |
| Rust tests | `cargo test --workspace` | Single crate: `cargo test -p karaoke-core`. |
| Frontend build | `pnpm --filter aura-desktop build` (or `npm --prefix apps/desktop run build`) | `tsc && vite build`; must pass with 0 errors. |
| Dev harness self-test | `pnpm harness:selftest` (or `node tools/dev-harness/selftest.ts`) | Self-test exercising lifecycle, UI tools, screenshot, and console logs. |
| Dev harness smokewalk | `pnpm harness:smokewalk` (or `node tools/dev-harness/smokewalk.ts`) | E2E smoke walk with fake mic input and live pitch tracking. |
| Native UI test | `pnpm test:e2e` | Builds `aura-karaoke` (debug) and runs WebdriverIO (`wdio.conf.ts`, specs in `tests/e2e/`) against the real Tauri binary. Headless and muted by default; `AURA_HEADLESS=0 pnpm test:e2e` shows the window. |
| Check release bundle | `pnpm check-release` | Verifies production release build strips all debug commands, state inspection, and HUD. The release build goes to the **main checkout's** `target/release`, shared by all worktrees. |
| Prune build cache | `pnpm prune-target` (`--force` to prune now) | Cargo never deletes old build variants, so `target/debug` grows by GBs a day. Over the limit (`AURA_TARGET_LIMIT_GB`, default 8) it cleans the workspace crates, then the whole dev profile if needed; next build ~2 min. Runs at the start of `pnpm verify`. |
| Run the app | `cargo run --bin aura-karaoke` (or `npm start`) | Native app with audio capture, playback and video. |
| Frontend only | `pnpm --filter aura-desktop dev` (or `npm --prefix apps/desktop run dev`) | Vite on :5173, no Tauri IPC (most features won't work). Use for the component gallery at `/?ah-gallery`. |
| Regenerate design tokens | `pnpm --filter aura-desktop tokens` (or `npm --prefix apps/desktop run tokens`) | After editing `apps/desktop/src/design-system/tokens.json`. |

---

## 3. Working protocol: atomic changesets

1. **Scope:** one self-contained unit of work per changeset (one screen feature, one DSP fix, one refactor). Don't mix unrelated subsystems.
2. **Verify before committing:**
   - Rust: `cargo test --workspace` passes.
   - Frontend: the build passes, **and** the full app is exercised: `pnpm test:e2e` and/or the dev harness MCP tools (§5): navigate with keys, take a screenshot, check `eval_js`/DevTools for console errors. Never verify against the frontend-only Vite page alone. The e2e spec checks content, not console errors, so check those yourself.
   - UI work: also walk the Definition of Done in [docs/UI_UX_GUIDELINES.md](docs/UI_UX_GUIDELINES.md).
   - Cross-platform check: walk the platform checklist in [docs/PLATFORMS.md](docs/PLATFORMS.md).
3. **Record findings:** when a roadmap step lands, add its entry under *Findings* at the bottom of its phase file (`docs/roadmap/PHASE_*.md`) in the same commit: what was done, deviations from the plan, measurements, follow-ups. A step without its entry isn't done.
4. **Commit immediately after verification** with conventional commits: `feat(<scope>):`, `fix(<scope>):`, `refactor(<scope>):`, `docs(<scope>):`, `test(<scope>):`.
5. **Commit only your own changes.** If the tree already has someone else's uncommitted work, leave it alone: name your paths explicitly (`jj commit <paths> -m "..."`), never a bare `jj commit`, which takes the whole working copy. If a check fails because of that other work, say so instead of "fixing" it.
6. Don't commit debug artifacts (`debug_singing_*.wav`, `debug_pitch_trace_*.json` in `<app_data_dir>/debug/`, produced by F9).
7. **Use jj only, never git commands.** All version control goes through jj (`jj status`, `jj diff`, `jj log`, `jj commit`), including read-only checks. The repo also has git alongside jj, so git commands will still appear to work: don't use them.
8. **Tickets live in `backlog/`** and are managed with the Backlog.md CLI (`npm i -g backlog.md`). Use the CLI to change them, not manual edits. Find work with `backlog task list --ready -s "To Do" -a agent --plain` from an up-to-date checkout of `main`, and read a ticket with `backlog task view <id> --plain`. Mark your ticket Done (`backlog task edit <id> -s Done`) in the same commit as its code, so a ticket is Done exactly when its code is on `main`; dependents become ready from that point. Add new tickets on top of `main`, one change at a time, so IDs don't collide. A ticket marked as a draft gets its final brief before work starts, and a screen ticket whose spec isn't marked *approved* in `docs/roadmap/SPECS.md` stops and reports instead of guessing.

---

## 4. Repository map

```
karaoke_ai/
├── crates/                         # Rust workspace members
│   ├── karaoke-core/               # Pure logic, no I/O
│   │   ├── src/pitch/              # McLeod Pitch Method (NSDF, peak picking, parabolic interpolation), MIDI helpers
│   │   ├── src/ultrastar/          # UltraStar .txt model & parser (beats, golden/freestyle/rap notes, ms timing)
│   │   └── src/scoring/            # Scoring rules
│   ├── karaoke-audio/              # CPAL mic capture & fake mics (input.rs), Symphonia playback & clock (playback.rs),
│   │                               # FFmpeg video (video.rs), DSP limiter (dsp.rs), unified device watcher
│   └── karaoke-store/              # SQLite store (aura.db), migrations, song identity & rescan, settings, library query
├── apps/desktop/
│   ├── src-tauri/src/
│   │   ├── lib.rs                  # App run(), plugin setup, command mounting
│   │   ├── state.rs                # AppState (store, audio engine, mic registry, gamepad service)
│   │   ├── paths.rs                # The one app data dir resolver (resolve_app_data_dir, AURA_DATA_DIR override)
│   │   ├── window.rs               # Main window visibility, headless mode (is_headless)
│   │   ├── error.rs                # AppError with typed error codes
│   │   ├── gamepad.rs              # Gilrs ~250 Hz background gamepad poller and family detector
│   │   ├── mics/                   # Mic registry, 4-rule matching, listen lease manager
│   │   ├── commands/               # Tauri commands: library, mics, playback, settings, debug
│   │   └── library/                # Recursive folder scanner and case-insensitive resolver
│   └── src/                        # React frontend
│       ├── App.tsx                 # Root component (< 80 lines): providers + shell
│       ├── shell/                  # Typed state machine, routes (Stage vs legacy router), overlay stack, toasts
│       ├── input/                  # Unified input router (pad/key/mouse), semantic useAction, useScope, useInputDevice
│       ├── focus/                  # 2D spatial navigation engine, useFocusable, FocusRegion (translate3d GPU scroll)
│       ├── ipc/                    # Generated Specta bindings: bindings.ts, debug_bindings.ts (DO NOT EDIT)
│       ├── design-system/          # "After Hours" UI kit: tokens, 38 components, Stage/Screen, Gallery
│       ├── components/             # Screens. Legacy look, to be migrated: songs/ (SongSelectionStage, ReadyLobbyScreen,
│       │                           # QuickJumpOverlay), GameplayView.tsx (canvas highway + pitch post-processing +
│       │                           # telemetry HUD), ResultsView, settings/ (ConsoleSettingsDeck.tsx), shell/, ui/
│       ├── hooks/                  # useGameInput (thin adapter over useAction), useSettings, useAudioPreview
│       ├── services/               # api.ts (typed IPC wrappers over ipc/bindings.ts)
│       └── audio/gameAudio.ts      # UI sound effects (dispatched to Rust AudioEngine sfx bus)
├── tools/dev-harness/              # Standalone MCP test harness & WebDriver automation (main.ts, selftest.ts, smokewalk.ts)
├── tests/e2e/                      # WebdriverIO specs against the native binary (wdio.conf.ts at the root)
├── scripts/                        # TypeScript scripts: verify.ts, test-tauri-ui.ts, check-release.ts, prune-target.ts, release-target.ts, setup-worktree.ts, clean-targets.ts
└── docs/
    ├── UX_CONCEPT.md               # Target UX architecture & design concept
    ├── ROADMAP.md                  # Implementation roadmap & phased migration
    ├── PLATFORMS.md                # Platform architecture & cross-platform review checklist
    ├── UI_UX_GUIDELINES.md         # THE UI/UX rules
    ├── DESIGN_SYSTEM.md            # After Hours in code
    ├── screens/                    # Screen specs (_TEMPLATE.md; legacy/ = pre-After-Hours screens)
    └── ARCHITECTURE_AND_LEARNINGS.md # Audio pipeline, latency, MPM math, bug post-mortems
```

**Where pitch logic actually lives:** raw pitch detection is Rust (`karaoke-core/src/pitch`, fed by `karaoke-audio/src/input.rs`). The post-processing that the invariants in §6 protect (register offset, plosive floor, latency compensation, smoothing, glitch recorder) is currently in **`apps/desktop/src/components/GameplayView.tsx`** (migrating to `karaoke-core` in Phase 2). Check both before changing pitch behaviour.

---

## 5. Driving the running app via Dev Harness

The dev harness (`tools/dev-harness/`) runs as a standalone MCP server outside the Tauri app, communicating via standard stdio and automating the app through WebDriver (WebdriverIO). The harness manages the application lifecycle independently: listing tools never starts the app, and app crashes or rebuilds cannot terminate the MCP connection.

- **Architecture:** The harness compiles the app incrementally if stale (`cargo build --bin aura-karaoke`), dynamically allocates a free OS port (`:0`), and launches the Tauri binary with WebDriver enabled (`TAURI_WEBDRIVER_PORT`).
- **Headless & Muted:** Every test launch (harness and `pnpm test:e2e`) runs headless (`AURA_HEADLESS=1`) and muted (`AURA_MUTE=1`, output buffers zeroed while master clock runs) by default. The window starts hidden (`tauri.conf.json`) and is shown only on a normal launch; headless runs never show it, and on macOS they also never activate the app or show a Dock icon, so tests don't take focus. To watch a run, pass `headless: false` to `app_start` or set `AURA_HEADLESS=0`.
- **Waiting:** suites wait for state with `tools.waitFor(...)` (screen, open mics, mic status) instead of fixed sleeps.
- **Registration:** Configured in `opencode.json` and `.mcp.json` running `node tools/dev-harness/main.ts`.
- **Diagnostics & Logs:** Unified log ring buffer captures stdout, stderr, and webview console logs with filtering.

| Tool | Purpose |
| --- | --- |
| `app_start` | Incremental build & launch (options: headless, muted, fake mics) |
| `app_restart` | Clean restart of the app session |
| `app_stop` | Stop the running app instance |
| `app_status` | Current status, PID, port, and uptime |
| `logs` | Retrieve app stdout, stderr, and webview console logs |
| `screenshot` | Capture 1080p Retina screenshot of the live window |
| `press` | Send keyboard or gamepad navigation keys |
| `click` | Click elements or coordinates in the webview |
| `read_screen` | Read visible text, active element, and UI screen state |
| `eval_js` | Evaluate JavaScript in the webview context |
| `app_state` | Query debug state (mics, playback, library paths) |
| `library` | Query parsed UltraStar song library with search |
| `audio_devices` | List audio input devices seen by CPAL |
| `inject_pitch` | Inject synthetic pitch packets (debug builds only) |
| `record_voice_sample` | Record voice debug WAV to `<app_data_dir>/debug/` |

---

## 6. Architecture & pitch invariants (non-negotiable)

Preserve these when touching architecture, pitch detection, audio or the highway canvas. Background and derivations: [docs/ARCHITECTURE_AND_LEARNINGS.md](docs/ARCHITECTURE_AND_LEARNINGS.md).

### 6.1 Core architectural rules

1. **Rust thinks, the frontend draws.** The frontend does visualization, UI, UX and presentation. Everything that computes, decides or remembers (pitch post-processing, scoring, persistence, library queries, downloads, session state) lives in Rust and reaches the frontend as typed commands and events.
2. **All audio through the Rust engine.** One Rust `AudioEngine` with a single output stream and mixer buses (music, preview, sfx); the webview plays no audio directly.
3. **macOS, Windows and Linux are equal targets.** Development and testing happen on macOS, but every code decision must work on Windows and Linux (including SteamOS). No OS-only tools, APIs or assumptions without an equivalent for all three. Platform-specific code lives behind one Rust module compile-gated with `cfg(target_os)`.

### 6.2 Pitch and audio invariants

1. **Continuous linear pitch projection.** `targetPitch = filteredMidi - baseOffset`. Never wrap with `% 12`: modular wrapping creates a 12-semitone flip whenever the singer is ~6 semitones from a note.
2. **Dominant register voting.** Never calibrate `baseOffset` on silence, unvoiced audio or intro music. Calibrate only when voicing, an active note is playing, and clarity ≥ 0.70. Otherwise ambient noise (~MIDI 69) locks the offset and pins low voices (~MIDI 50) to the highway floor.
3. **Plosive breath floor.** Reject `rawMidi < 38.0` (≈ 75 Hz, D#2). Breath puffs and desk bumps sit at 30–65 Hz.
4. **Hardware delay compensation (milliseconds).** Query notes at `micLocalMs = localMs - micLatencyMs`. Hardware, CPAL buffers and autocorrelation add ~45–65 ms between phonation and the pitch value reaching JavaScript.
5. **HiDPI canvas scaling.** `canvas.width = rect.width * dpr`, then `ctx.scale(dpr, dpr)`; all drawing coordinates are CSS pixels.
6. **Flight recorder integrity.** Log a glitch only when the needle moves ≥ 2.8 semitones in one 16 ms frame (excluding note onsets and intentional leaps); suppressed consonant bursts (< 1.0 st) must never trigger it.

### 6.3 Persistence, store and `localStorage` allow-list

All persistent application data (settings, volumes, latencies, profiles, scores, library folders) lives in SQLite (`<app_data_dir>/aura.db`) managed by `karaoke-store`.
- **Data directory resolver:** `paths.rs` (`resolve_app_data_dir()`) resolves `<OS data dir>/com.aurakaraoke.app`. In debug builds, the `AURA_DATA_DIR` environment variable overrides it (used by the dev harness to isolate test data in `target/dev-harness/data-dirs/`).
- `localStorage` is strictly restricted to per-screen UI conveniences only. Allowed keys:
  - `aurakaraoke_highway_layout`: legacy canvas highway layout (deleted with `GameplayView` in Phase 2).
  - `aura_players`: player configs (temporary until Phase 5 user profiles in Rust).
  Never add new keys to `localStorage`.

### 6.4 Mic registry & listen leases

Mics are physical input channels numbered 1, 2, ... and owned by Rust (`apps/desktop/src-tauri/src/mics/`).
- **Identity & re-binding:** A mic is `device_id + input_channel` with a user-chosen After Hours color token. Re-plugged devices match in priority order: exact device ID -> single unassigned candidate by name and channel count -> needs identifying -> missing.
- **Listen leases:** Microphones capture and process audio only while an active lease exists (`mics_listen({ mics, mode })` -> `mics_release(lease_id)`). Outside singing screens (e.g. song select and results), **zero input streams are open**. Webview page reloads automatically drop all active leases.
- **Hot-plug watcher:** Device lists are polled every 2 s by `AudioEngine` in the background, emitting `mics_changed` events.

### 6.5 Generated IPC bindings (never edit `bindings.ts`)

- All Tauri commands and emitted events have TypeScript types generated by `tauri-specta` (`cargo run --bin export_bindings` or `pnpm bindings`).
- Outputs: `apps/desktop/src/ipc/bindings.ts` and `apps/desktop/src/ipc/debug_bindings.ts`.
- **Rule:** Never edit `bindings.ts` or `debug_bindings.ts` by hand. `pnpm verify` checks freshness with `git diff --exit-code` and fails if bindings are stale.
- Never use raw string `invoke('...')` outside `src/ipc/`.

### 6.6 Unified input router & TV focus manager

- **Input Router (`apps/desktop/src/input/`):**
  - Pad inputs are captured in Rust via `gilrs` at ~250 Hz and forwarded as `pad_input` / `pad_devices` events.
  - Keyboard and mouse pointer events are captured in the webview.
  - `useAction(action, handler, options)` and `useActions` register semantic action handlers (`move`, `confirm`, `back`, `secondary`, `search`, `prev`, `next`, `jumpPrev`, `jumpNext`, `menu`, `pause`, etc.).
  - Scope stack: `useScope(name)` / `<ScopeProvider name="...">` isolates input so only the top active scope (e.g. overlays, modals) receives actions.
  - `useInputDevice()` returns `{ device, padFamily, gamepadConnected }`.
- **Focus Manager (`apps/desktop/src/focus/`):**
  - TV spatial navigation engine adhering strictly to the 7-rule focus contract (`docs/UI_UX_GUIDELINES.md` §5).
  - `useFocusable({ id, onConfirm, onFocus })` provides `{ ref, focused, focusSelf, focusProps }`.
  - `FocusRegion` scrolls grids using GPU `translate3d`, never `scrollIntoView`.
  - Hovering sets logical focus without drawing the lime focus ring or scrolling.

### 6.7 Shell state machine & navigation

- **State machine (`apps/desktop/src/shell/`):**
  - Routes: Tabs (`library`, `get-songs` [hidden until Phase 3], `settings`), `get-ready(songId)`, `sing(setup)`, and `results(resultId)`.
  - Overlays: LIFO stack (`search`, `mic-check`, `players`, `downloads`), plus auto-dismissing floating toasts.
  - Invalid transitions are impossible by type (`ValidTransition<From>`).
  - Back navigation contract: Back on a tab other than Library -> Library; Back on Library -> does nothing; Back on `get-ready` / `results` -> Library; Back always pops the top overlay first.
- **Stage vs Legacy Screens:**
  - New routes render inside `<Stage>` with an empty header slot and a `HintBar` slot fed by the active route.
  - Legacy routes render full-window outside `<Stage>` and keep their own chrome (`SongSelectionStage`, `ReadyLobbyScreen`, `GameplayView`, `ResultsView`, `ConsoleSettingsDeck`).
  - The root element carries `data-screen="<route>"` and `data-overlay="<top overlay>"` (inspected by `read_screen`).
  - `App.tsx` is strictly minimal (< 80 lines, currently 18 lines) containing only `<ShellProvider>` and `<Shell />`.

---

## 7. UI/UX: rules, design system and screen specs

All UI work follows **[docs/UI_UX_GUIDELINES.md](docs/UI_UX_GUIDELINES.md)** and is built from the **After Hours** design system in `apps/desktop/src/design-system` ([docs/DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md)). Read both before touching `apps/desktop/src`.

**Hard constraints** (details in the guidelines):

1. Big screen first: designed at 1920×1080 inside `<Stage>`, read from ~3 m.
2. Pad, keyboard and mouse are all first-class; every action works with each alone.
3. Glyphs follow the last input used (`InputDeviceProvider`); never two devices at once.
4. Any number of players; never a fixed "Player 1 / Player 2".
5. Players and mics are separate: **color and number belong to the mic, the name belongs to the player.**
6. Scale by part, not by person: one pitch lane per part, one score card per active mic.
7. One lime focus ring, always visible; hover never draws it.

**Never:** fixed P1/P2 · per-player colors · hover-only actions · text < 20 px at 1080p · controls outside the safe area · a second lime highlight · emoji · hard-coded hex outside `tokens.json`.

**Building a new screen:**

1. Copy [`docs/screens/_TEMPLATE.md`](docs/screens/_TEMPLATE.md) and fill in layout, components, pad/keyboard/mouse mapping and focus rules.
2. Build it inside `<Stage>` + `<Screen>` with design-system components; show a `HintBar`. Missing a component? Add it to the design system first.
3. Check it in the gallery (`/?ah-gallery`) and in the full app; walk the Definition of Done (incl. 1, 2, 4 and 8 singers).

**Screen specs:** [Song select](docs/screens/song_select.md) · [Search](docs/screens/search.md) · [Who's singing](docs/screens/whos_singing.md) · [Singing + pause](docs/screens/singing.md) · [Settings](docs/screens/settings.md). *(Note: These specs are currently superseded by [docs/UX_CONCEPT.md](docs/UX_CONCEPT.md) and will be rewritten when the screen is rebuilt in Phase 2).* Results, player management, mic identify, first-run, loading and error states are described in [docs/UX_CONCEPT.md](docs/UX_CONCEPT.md).

**Legacy screens** (`ReadyLobbyScreen`, `GameplayView`, `ResultsView`, `ConsoleSettingsDeck`, overlays; song select is mid-migration) still use the old Royal Indigo look; their specs are in [`docs/screens/legacy/`](docs/screens/legacy/). Don't extend that look; migrate a screen to its new spec when you change it substantially.

**Known gap:** `hooks/useGameInput.ts` key bindings predate the new input map (F = search, X/R/Tab/M = X action, WASD = movement). Align it in its own commit when the first new screen needs it.

---

## 8. In-game diagnostics (debug builds only)

All in-game diagnostic tools are strictly gated behind debug builds (`import.meta.env.DEV` in frontend and `#[cfg(debug_assertions)]` in Rust) and are dead-code eliminated from production release bundles.

1. **Telemetry HUD — press D during gameplay.** Available in dev builds (`import.meta.env.DEV`). Live raw MIDI, frequency, note, octave shift, target/display/active pitch, clarity and RMS, plus a 3-second oscilloscope (amber = target note, cyan = needle). If cyan steps up after amber, raise the latency with the `+5ms` / `+10ms` buttons until they align.
2. **Glitch flight recorder** (top of the HUD): captures needle jumps ≥ 2.8 st; "Copy Report" copies the JSON trace. Only active in dev builds.
3. **Voice debug recorder — press F9 in game:** debug builds only. Records 5 s of 48 kHz mic audio to `<app_data_dir>/debug/debug_singing_<timestamp>.wav` and writes `<app_data_dir>/debug/debug_pitch_trace_<timestamp>.json` (frame-by-frame pitch, locked offsets, smoothed values). Never commit debug artifacts.

`<app_data_dir>` is one folder for everything the app writes (debug captures, `ui-sounds/` overrides, `library_folders.json`): `<OS data dir>/com.aurakaraoke.app`, the same as Tauri's `app_data_dir()`. Debug builds: `AURA_DATA_DIR` overrides it.

---

## 9. Product concept & architecture roadmap

The product direction, visual concepts, and technical roadmap have been settled. See:
- **[docs/UX_CONCEPT.md](docs/UX_CONCEPT.md)**: Product identity, party ergonomics, screen layouts, and domain model (party vs. mics, song parts, scoring).
- **[docs/ROADMAP.md](docs/ROADMAP.md)**: Phased transition from today's code to the target concept (Phase 0: Clear the ground, Phase 1: Foundations, Phase 2: Core loop).
- **[docs/roadmap/PHASE_0.md](docs/roadmap/PHASE_0.md)**: Detailed status of Phase 0 ground-clearing changesets.
- **[docs/roadmap/PHASE_1.md](docs/roadmap/PHASE_1.md)**: Phase 1 changesets, numbered in the order to implement them.
- **[docs/roadmap/SPECS.md](docs/roadmap/SPECS.md)**: Spec work. Specs are the product owner's decisions: agents never write or approve them on their own. A phase step that waits for a spec names it; if the spec isn't approved, stop before that step.

---

## 10. Further reading

- [docs/ARCHITECTURE_AND_LEARNINGS.md](docs/ARCHITECTURE_AND_LEARNINGS.md): audio pipeline and latency anatomy, MPM in Rust, vocal physiology vs. DSP, highway smoothing, and post-mortems of past engine bugs. Read the relevant post-mortem before changing pitch or highway code.
