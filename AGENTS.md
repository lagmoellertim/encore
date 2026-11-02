# AuraKaraoke — Agent & Developer Handbook

Read this first. It says what the product is, where the code lives, how to verify and commit, and which rules must never break. Deeper material is linked, not repeated.

---

## 1. The product in one paragraph

AuraKaraoke is **party karaoke for a TV**: a group on the couch, usually 2–4 people and sometimes 8 or more, passing microphones around and singing UltraStar songs. It is driven equally by game controller, keyboard and mouse, and is designed at 1920×1080 to be read from about 3 m away. Players and mics are separate concepts (a mic has a fixed number and color; a player is just a name), and the singing screen scales by song *part*, not by person. "AuraKaraoke" is the repository's working name; the final game name and logo are still open.

**Stack (decided):** Rust workspace (pitch detection, audio, video, plugins) + Tauri v2 desktop app with a React 19 / TypeScript / Tailwind frontend and an HTML5 canvas for the note highway. macOS (CoreAudio, WebKit webview) is the current development target.

---

## 2. Commands

| Task | Command | Notes |
| :--- | :--- | :--- |
| Verify everything | `./scripts/verify.sh` | Rust tests → frontend build → native UI test. Run before every commit. |
| Rust tests | `cargo test --workspace` | Single crate: `cargo test -p karaoke-core`. |
| Frontend build | `npm --prefix apps/desktop run build` | `tsc && vite build`; must pass with 0 errors. |
| Native UI test | `./scripts/test-tauri-ui.sh` | Builds `aura-karaoke` (debug) and runs WebdriverIO (`wdio.conf.ts`, specs in `tests/e2e/`) against the real Tauri binary. |
| Run the app | `cargo run --bin aura-karaoke` (or `npm start`) | Native app with audio capture, playback and video. |
| Frontend only | `npm --prefix apps/desktop run dev` | Vite on :5173, no Tauri IPC (most features won't work). Use for the component gallery at `/?ah-gallery`. |
| Regenerate design tokens | `npm --prefix apps/desktop run tokens` | After editing `apps/desktop/src/design-system/tokens.json`. |

---

## 3. Working protocol: atomic changesets

1. **Scope:** one self-contained unit of work per changeset (one screen feature, one DSP fix, one refactor). Don't mix unrelated subsystems.
2. **Verify before committing:**
   - Rust: `cargo test --workspace` passes.
   - Frontend: the build passes, **and** the full app is exercised: `./scripts/test-tauri-ui.sh` and/or the `aurakaraoke_*` MCP tools (§5): navigate with keys, take a screenshot, check `aurakaraoke_eval_js`/DevTools for console errors. Never verify against the frontend-only Vite page alone. The e2e spec checks content, not console errors, so check those yourself.
   - UI work: also walk the Definition of Done in [docs/UI_UX_GUIDELINES.md](docs/UI_UX_GUIDELINES.md).
3. **Commit immediately after verification** with conventional commits: `feat(<scope>):`, `fix(<scope>):`, `refactor(<scope>):`, `docs(<scope>):`, `test(<scope>):`.
4. **Commit only your own changes.** If the tree already has someone else's uncommitted work, leave it alone: stage your paths explicitly (`git commit -- <paths>`), never `git add -A`. If a check fails because of that other work, say so instead of "fixing" it.
5. Don't commit debug artifacts (`debug_singing.wav`, `debug_pitch_trace.json` in the repo root, produced by F9).

---

## 4. Repository map

```
karaoke_ai/
├── crates/                         # Rust workspace members
│   ├── karaoke-core/               # Pure logic, no I/O
│   │   ├── src/pitch/              # McLeod Pitch Method (NSDF, peak picking, parabolic interpolation), MIDI helpers
│   │   ├── src/ultrastar/          # UltraStar .txt model & parser (beats, golden/freestyle/rap notes, ms timing)
│   │   ├── src/scoring/            # Scoring rules
│   │   └── src/alignment/          # Lyric/timing alignment helpers
│   ├── karaoke-audio/              # CPAL mic capture (input.rs), Symphonia playback & master clock (playback.rs),
│   │                               # FFmpeg video (video.rs), echo canceller, mic monitor, vocal FX, pitch shift
│   ├── karaoke-ai-sync/            # LRCLIB lyric fetch + alignment / stem pipeline
│   └── karaoke-plugin-host/        # JSON-RPC 2.0 subprocess host for plugins (manifest, protocol, runner)
├── apps/desktop/
│   ├── src-tauri/src/
│   │   ├── lib.rs                  # Tauri commands, app state, audio wiring, debug WAV/trace writers
│   │   └── mcp/                    # Embedded MCP server (stdio + HTTP loopback in debug builds)
│   └── src/                        # React frontend
│       ├── design-system/          # "After Hours" UI kit: tokens, 38 components, Stage/Screen, InputDeviceProvider, Gallery
│       ├── components/             # Screens. Legacy look, to be migrated: songs/ (SongSelectionStage, ReadyLobbyScreen,
│       │                           # QuickJumpOverlay), GameplayView.tsx (canvas highway + pitch post-processing +
│       │                           # telemetry HUD), ResultsView, SettingsView, settings/, shell/, ui/
│       ├── hooks/                  # useGameInput (keyboard + gamepad polling, repeat), useAudioPreview
│       ├── services/               # api.ts (Tauri IPC wrappers), favorites, scores
│       └── audio/gameAudio.ts      # UI sound effects
├── plugins/                        # External plugins run by karaoke-plugin-host (e.g. usdb-downloader, Python)
├── songs/                          # Sample UltraStar library used in development and tests
├── tests/e2e/                      # WebdriverIO specs against the native binary (wdio.conf.ts at the root)
├── scripts/                        # verify.sh, test-tauri-ui.sh, aurakaraoke-mcp-daemon.mjs
└── docs/
    ├── UI_UX_GUIDELINES.md         # THE UI/UX rules
    ├── DESIGN_SYSTEM.md            # After Hours in code
    ├── screens/                    # Screen specs (_TEMPLATE.md; legacy/ = pre-After-Hours screens)
    └── ARCHITECTURE_AND_LEARNINGS.md # Audio pipeline, latency, MPM math, bug post-mortems
```

**Where pitch logic actually lives:** raw pitch detection is Rust (`karaoke-core/src/pitch`, fed by `karaoke-audio/src/input.rs`). The post-processing that the invariants in §6 protect (register offset, plosive floor, latency compensation, smoothing, glitch recorder) is in **`apps/desktop/src/components/GameplayView.tsx`**. Check both before changing pitch behaviour.

---

## 5. Driving the running app via MCP

The desktop binary embeds an MCP server (`apps/desktop/src-tauri/src/mcp/`). A small daemon, `scripts/aurakaraoke-mcp-daemon.mjs`, keeps a stdio connection open for the agent and launches the app on demand.

- **Auto-launch:** calling any tool starts the app if it isn't running, with `AURA_HEADLESS=1` (invisible window, no focus stealing) and `AURA_MUTE=1` (silent output, clock still runs).
- **Worktree isolation:** the daemon resolves the binary from its working directory and derives ports from a hash of it (`4000 + h % 100` for MCP HTTP, `4445 + h % 100` for WebDriver), so parallel worktrees don't collide. The HTTP endpoint `http://127.0.0.1:<port>/mcp` exists in debug builds only.
- **Registration:** `opencode.json` (OpenCode) and `.mcp.json` (Claude Code; approve the project server when prompted). Both run `node ./scripts/aurakaraoke-mcp-daemon.mjs` with the repo root as working directory. If the tools aren't available in your session, fall back to `./scripts/test-tauri-ui.sh`.
- **Needs a debug build:** the daemon launches `target/debug/aura-karaoke`; run `cargo build --bin aura-karaoke` first if it doesn't exist or is stale.

| Tool | Use |
| --- | --- |
| `aurakaraoke_take_screenshot` | 1080p Retina screenshot of the live window |
| `aurakaraoke_send_key` | Send keyboard/gamepad navigation keys |
| `aurakaraoke_get_ui_state` | Active element, window title, viewport |
| `aurakaraoke_eval_js` | Evaluate JavaScript in the webview (inspect state, read console errors) |
| `aurakaraoke_get_library` | Parsed UltraStar library with fuzzy search |
| `aurakaraoke_get_playback_state` | Playback clock, position, duration, volumes |
| `aurakaraoke_get_audio_devices` | Input devices seen by CPAL |
| `aurakaraoke_inject_pitch` | Inject synthetic pitch packets (scoring/highway regression tests) |
| `aurakaraoke_record_voice_sample` | Record a 5 s, 48 kHz voice debug WAV |

---

## 6. Audio & pitch invariants (non-negotiable)

Preserve these when touching pitch detection, audio or the highway canvas. Background and derivations: [docs/ARCHITECTURE_AND_LEARNINGS.md](docs/ARCHITECTURE_AND_LEARNINGS.md).

1. **Continuous linear pitch projection.** `targetPitch = filteredMidi - baseOffset`. Never wrap with `% 12`: modular wrapping creates a 12-semitone flip whenever the singer is ~6 semitones from a note.
2. **Dominant register voting.** Never calibrate `baseOffset` on silence, unvoiced audio or intro music. Calibrate only when voicing, an active note is playing, and clarity ≥ 0.70. Otherwise ambient noise (~MIDI 69) locks the offset and pins low voices (~MIDI 50) to the highway floor.
3. **Plosive breath floor.** Reject `rawMidi < 38.0` (≈ 75 Hz, D#2). Breath puffs and desk bumps sit at 30–65 Hz.
4. **Hardware delay compensation (milliseconds).** Query notes at `micLocalMs = localMs - micLatencyMs`. Hardware, CPAL buffers and autocorrelation add ~45–65 ms between phonation and the pitch value reaching JavaScript.
5. **HiDPI canvas scaling.** `canvas.width = rect.width * dpr`, then `ctx.scale(dpr, dpr)`; all drawing coordinates are CSS pixels.
6. **Flight recorder integrity.** Log a glitch only when the needle moves ≥ 2.8 semitones in one 16 ms frame (excluding note onsets and intentional leaps); suppressed consonant bursts (< 1.0 st) must never trigger it.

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

**Screen specs:** [Song select](docs/screens/song_select.md) · [Search](docs/screens/search.md) · [Who's singing](docs/screens/whos_singing.md) · [Singing + pause](docs/screens/singing.md) · [Settings](docs/screens/settings.md). Results, player management, mic identify, first-run, loading and error states are **not designed yet**.

**Legacy screens** (`ReadyLobbyScreen`, `GameplayView`, `ResultsView`, `SettingsView`, overlays; song select is mid-migration) still use the old Royal Indigo look; their specs are in [`docs/screens/legacy/`](docs/screens/legacy/). Don't extend that look; migrate a screen to its new spec when you change it substantially.

**Known gap:** `hooks/useGameInput.ts` key bindings predate the new input map (F = search, X/R/Tab/M = X action, WASD = movement). Align it in its own commit when the first new screen needs it.

---

## 8. In-game diagnostics

1. **Telemetry HUD — press D during gameplay.** Live raw MIDI, frequency, note, octave shift, target/display/active pitch, clarity and RMS, plus a 3-second oscilloscope (amber = target note, cyan = needle). If cyan steps up after amber, raise the latency with the `+5ms` / `+10ms` buttons until they align.
2. **Glitch flight recorder** (top of the HUD): captures needle jumps ≥ 2.8 st; "Copy Report" copies the JSON trace.
3. **Voice debug recorder — press F9 in game:** records 5 s of 48 kHz mic audio to `./debug_singing.wav` and writes `./debug_pitch_trace.json` (frame-by-frame pitch, locked offsets, smoothed values). Don't commit these files.

---

## 9. Open questions — ask, don't decide silently

- Realistic number of simultaneous mics (the design allows 8+).
- Phones as mics: pairing method.
- Song content licensing (lyrics, videos, cover art).
- Player profiles across sessions vs. "tonight only"; online features.
- Exact scoring and rating thresholds.
- Final game name and logo.

---

## 10. Further reading

- [docs/ARCHITECTURE_AND_LEARNINGS.md](docs/ARCHITECTURE_AND_LEARNINGS.md): audio pipeline and latency anatomy, MPM in Rust, vocal physiology vs. DSP, highway smoothing, and post-mortems of past engine bugs. Read the relevant post-mortem before changing pitch or highway code.
