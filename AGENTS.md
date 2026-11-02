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
| Verify everything | `pnpm verify` | Rust tests → frontend build + bundle leak check → dev harness self-test → native UI test. Run before every commit. |
| Rust tests | `cargo test --workspace` | Single crate: `cargo test -p karaoke-core`. |
| Frontend build | `pnpm --filter aura-desktop build` (or `npm --prefix apps/desktop run build`) | `tsc && vite build`; must pass with 0 errors. |
| Dev harness self-test | `pnpm harness:selftest` (or `node tools/dev-harness/selftest.ts`) | Self-test exercising lifecycle, UI tools, screenshot, and console logs. |
| Dev harness smokewalk | `pnpm harness:smokewalk` (or `node tools/dev-harness/smokewalk.ts`) | E2E smoke walk with fake mic input and live pitch tracking. |
| Native UI test | `pnpm test:e2e` | Builds `aura-karaoke` (debug) and runs WebdriverIO (`wdio.conf.ts`, specs in `tests/e2e/`) against the real Tauri binary. |
| Check release bundle | `pnpm check-release` | Verifies production release build strips all debug commands, state inspection, and HUD. |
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
5. **Commit only your own changes.** If the tree already has someone else's uncommitted work, leave it alone: stage your paths explicitly (`git commit -- <paths>`), never `git add -A`. If a check fails because of that other work, say so instead of "fixing" it.
6. Don't commit debug artifacts (`debug_singing_*.wav`, `debug_pitch_trace_*.json` in `<app_data_dir>/debug/`, produced by F9).

---

## 4. Repository map

```
karaoke_ai/
├── crates/                         # Rust workspace members
│   ├── karaoke-core/               # Pure logic, no I/O
│   │   ├── src/pitch/              # McLeod Pitch Method (NSDF, peak picking, parabolic interpolation), MIDI helpers
│   │   ├── src/ultrastar/          # UltraStar .txt model & parser (beats, golden/freestyle/rap notes, ms timing)
│   │   └── src/scoring/            # Scoring rules
│   └── karaoke-audio/              # CPAL mic capture & fake mics (input.rs), Symphonia playback & clock (playback.rs),
│                                   # FFmpeg video (video.rs), DSP limiter (dsp.rs)
├── apps/desktop/
│   ├── src-tauri/src/
│   │   └── lib.rs                  # Tauri commands, app state, audio wiring, debug handlers
│   └── src/                        # React frontend
│       ├── design-system/          # "After Hours" UI kit: tokens, 38 components, Stage/Screen, InputDeviceProvider, Gallery
│       ├── components/             # Screens. Legacy look, to be migrated: songs/ (SongSelectionStage, ReadyLobbyScreen,
│       │                           # QuickJumpOverlay), GameplayView.tsx (canvas highway + pitch post-processing +
│       │                           # telemetry HUD), ResultsView, settings/ (ConsoleSettingsDeck.tsx), shell/, ui/
│       ├── hooks/                  # useGameInput (keyboard + gamepad polling, repeat), useAudioPreview
│       ├── services/               # api.ts (Tauri IPC wrappers), favorites, scores
│       └── audio/gameAudio.ts      # UI sound effects
├── tools/dev-harness/              # Standalone MCP test harness & WebDriver automation (main.ts, selftest.ts, smokewalk.ts)
├── tests/e2e/                      # WebdriverIO specs against the native binary (wdio.conf.ts at the root)
├── scripts/                        # TypeScript scripts: verify.ts, test-tauri-ui.ts, check-release.ts, setup-worktree.ts, clean-targets.ts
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
- **Headless & Muted:** Launches run headless (`AURA_HEADLESS=1`, invisible window, no focus stealing) and muted (`AURA_MUTE=1`, output buffers zeroed while master clock runs) by default.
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

### 6.3 Persistence and `localStorage` allow-list

All persistent application data (settings, volumes, latencies, profiles, scores, library folders) lives in SQLite (`<app_data_dir>/aura.db`) managed by `karaoke-store`. `localStorage` is strictly restricted to per-screen UI conveniences only.

Allowed `localStorage` keys:
- `aurakaraoke_highway_layout`: legacy canvas highway layout (deleted with `GameplayView` in Phase 2).
- `aura_mics`: mic configs (temporary until Task 1.5 mic registry in Rust).
- `aura_players`: player configs (temporary until Task 1.5 mic registry in Rust).

Never add new keys to `localStorage`.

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
