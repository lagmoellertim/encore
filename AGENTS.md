# AuraKaraoke — AI Agent & Developer Handbook 🤖🎤

Welcome! If you are an AI assistant or human developer working on this codebase, **read this document first**. It provides the architectural blueprint, development workflows, core invariants, and links to in-depth DSP and UI/UX documentation.

---

## 1. Quick Reference & Commands

| Task | Command | Notes |
| :--- | :--- | :--- |
| **Run All Rust Tests** | `cargo test --workspace` | Tests core parser, pitch detection, audio echo cancellation, and plugin host. |
| **Build Desktop App** | `npm --prefix apps/desktop run build` | Runs `tsc && vite build`. Must compile with 0 TypeScript errors. |
| **Test Full App UI** | `./scripts/test-tauri-ui.sh` | Boots Tauri + DevTools, drives UI via Playwright, asserts 0 errors. |
| **Run Desktop App (Dev)** | `npm --prefix apps/desktop run dev` | Starts Vite dev server for web preview. |
| **Run Full Tauri App** | `cargo run --bin aura-karaoke` | Launches native desktop app with CoreAudio capture & media engine. |
| **Single Rust Crate Tests**| `cargo test -p karaoke-core` | Quick validation for pitch or UltraStar parser changes. |

---

## 2. Mandatory Agent Workflow: Atomic Changeset & Commit Protocol

To ensure development remains reliable, predictable, and bisectable, all AI assistants and developers must adhere to the **Atomic Changeset Protocol**:

1. **Well-Defined Scope**:
   - Break tasks down into clear, self-contained units of work (e.g. one screen feature, one DSP fix, or one component refactor).
   - Avoid accumulating sprawling, unrelated edits across disparate subsystems.
2. **Self-Verification Before Commit**:
   - For backend/Rust changes: run `cargo test --workspace` (must pass 100%).
   - For frontend/desktop changes:
     - Run `npm --prefix apps/desktop run build` (must pass with 0 errors).
     - Run `./scripts/test-tauri-ui.sh` or drive via native MCP (`tools.aurakaraoke.*`) to verify that the **full application** launches, responds to navigation keys, and reports **0 console errors**. Never test just an isolated frontend mock.
3. **Immediate Commit After Verification**:
   - As soon as a changeset is verified, **commit it immediately** using conventional commit format:
     - `feat(<scope>): <concise description>`
     - `fix(<scope>): <concise description>`
     - `refactor(<scope>): <concise description>`
     - `docs(<scope>): <concise description>`
   - Never leave dirty working trees across multiple unrelated tasks.

---

## 3. Interactive Agentic Development via Native MCP

AuraKaraoke includes an **embedded native Rust Model Context Protocol (MCP) server** directly inside the desktop binary (`src/mcp/`), backed by a **resilient, worktree-isolated, self-healing daemon** (`scripts/aurakaraoke-mcp-daemon.mjs`):

* **Key Architectural Features**:
  * **Always Connected**: The MCP daemon stays online in OpenCode 100% of the time over stdio. Quitting the game never breaks the agent's connection.
  * **On-Demand Auto-Launch**: Calling any tool automatically starts the native desktop binary if not already running.
  * **Silent & Headless by Default**: Auto-launched instances run with `AURA_HEADLESS=1` (invisible window, zero OS focus stealing, active GPU rendering) and `AURA_MUTE=1` (silent speakers, active clock), allowing agents to test without disrupting the user.
  * **Worktree & Branch Isolated**: Binary path resolves from `process.cwd()` and derives deterministic ports (`4000 + hash`, `4445 + hash`), allowing parallel worktrees to operate simultaneously with zero collision.
* **Available MCP Tools (`tools.aurakaraoke.*`)**:
  * `aurakaraoke_take_screenshot`: Capture a 1080p Retina screenshot (3600×2160) of the live window directly through the embedded driver without external screen recording permissions.
  * `aurakaraoke_get_library`: Query parsed UltraStar library songs with fuzzy search and metadata.
  * `aurakaraoke_get_playback_state`: Inspect Symphonia playback clock, track position, duration, and volumes.
  * `aurakaraoke_get_audio_devices`: List host physical audio input devices detected by CPAL.
  * `aurakaraoke_send_key`: Dispatch keyboard/gamepad navigation keys directly into the running webview.
  * `aurakaraoke_eval_js`: Execute arbitrary JavaScript expressions inside the live webview.
  * `aurakaraoke_get_ui_state`: Inspect active element, window title, and viewport bounds.
  * `aurakaraoke_inject_pitch`: Inject synthetic pitch packets into the scoring/highway engine for automated DSP regression testing.
  * `aurakaraoke_record_voice_sample`: Trigger 5.0-second 48 kHz voice debug WAV capture.
* **Transports**:
  * **Stdio**: `node ./scripts/aurakaraoke-mcp-daemon.mjs` (registered in `opencode.json`).
  * **HTTP/JSON-RPC Loopback**: Active on `http://127.0.0.1:4000/mcp` (or worktree-derived port) whenever the app is running in debug mode.

---

## 4. Repository Architecture Map

```
karaoke_ai/
├── crates/
│   ├── karaoke-core/            # The Brain: UltraStar .txt parsing, McLeod Pitch Method (MPM), scoring rules
│   │   ├── src/pitch/mod.rs     # McLeod Pitch Method (MPM) DSP, NSDF, lobe peak selection, parabolic interpolation
│   │   └── src/ultrastar/       # Model & parser for beats, golden notes, freestyle, rap, and millisecond timings
│   ├── karaoke-audio/           # The Senses: CPAL audio capture, Symphonia audio playback, FFmpeg video stream
│   │   ├── src/input.rs         # Microphone capture stream (48kHz, hop 512), 5s voice debug WAV recording
│   │   ├── src/playback.rs      # Master clock audio playback, multi-track (backing + vocals), CPAL output
│   │   ├── src/video.rs         # Hardware FFmpeg MJPEG video stream with videogap synchronization
│   │   └── src/echo_canceller.rs# Speaker reference buffer & acoustic delay cancellation
│   ├── karaoke-ai-sync/         # AI Lyric & stem alignment pipeline via LRCLIB
│   └── karaoke-plugin-host/     # Decoupled JSON-RPC 2.0 subprocess manager for scrapers & downloaders
├── apps/
│   └── desktop/                 # Tauri v2 Desktop GUI (React 18, Tailwind CSS, Canvas)
│       ├── src-tauri/           # Rust Tauri bridge & command handlers
│       └── src/
│           ├── components/
│           │   ├── songs/       # Song browser, carousel track, lobby, quick-jump
│           │   ├── settings/    # Console settings deck, soundcheck, latency steppers
│           │   ├── GameplayView.tsx # The Note Highway: 60 FPS Retina Canvas, pitch smoothing, telemetry HUD
│           │   ├── ResultsView.tsx  # Performance breakdown, high scores, confetti
│           │   └── ...
│           └── services/api.ts      # Tauri IPC wrappers for audio, settings, and media playback
├── docs/
│   ├── UI_UX_BASELINE.md        # Universal UI/UX baseline (16ms rule, 100% directional reachability, visual theme)
│   ├── screens/                 # Modular screen specs (Song Browser, Highway, Lobby, Settings, Results, Overlays)
│   └── ARCHITECTURE_AND_LEARNINGS.md # Detailed engineering manual: DSP math, latency analysis, and bug post-mortems
└── plugins/                     # External isolated plugins (e.g. usdb-downloader)
```

---

## 4. Core Invariants (NON-NEGOTIABLE)

When editing pitch detection, audio, or canvas code, you **MUST preserve these invariants**:

1. **Continuous Linear Pitch Projection**:
   - **Rule**: `targetPitch = filteredMidi - baseOffset`.
   - **Why**: Never use modular arithmetic ($\bmod 12$) to wrap vocal pitch to a note. Modular wrapping creates a severe 12-semitone tritone branch cut flip whenever singing $\approx 6$ semitones away from a note.
2. **Dominant Register Voting**:
   - **Rule**: Never calibrate `baseOffset` on silence, unvoiced audio, or intro music.
   - **Why**: Ambient noise ($\approx 69\text{ MIDI}$) will lock `baseOffset = 60`, which clamps male chest voices ($\approx 50\text{ MIDI}$) to the highway floor ($4.2$) forever. Only calibrate when $\text{isVoicing}$ is true, an $\text{activeNote}$ is playing, and $\text{clarity} \ge 0.70$.
3. **Plosive Breath Filter Floor**:
   - **Rule**: Minimum fundamental frequency is $75\text{ Hz}$ ($\approx \text{MIDI } 38$, D#2). Reject $\text{rawMidi} < 38.0$.
   - **Why**: Microphone breath puffs ("p", "t", "b" plosives) and desk bumps produce aerodynamic pressure waves around $30 - 65\text{ Hz}$.
4. **Microsecond Hardware Delay Compensation**:
   - **Rule**: Always subtract $\text{micLatencyMs}$ from playback time when querying active notes: `micLocalMs = localMs - micLatencyMs`.
   - **Why**: Audio hardware, CPAL buffers, and autocorrelation introduce $\approx 45 - 65\text{ms}$ of physical delay between vocal cord phonation and JavaScript receiving the pitch buffer.
5. **Retina / HiDPI Canvas Scaling**:
   - **Rule**: The Canvas uses `devicePixelRatio` scaling: `canvas.width = rect.width * dpr`, followed by `ctx.scale(dpr, dpr)`. All coordinates inside `renderHighwayLane` are in CSS pixels.
6. **Flight Recorder Integrity**:
   - **Rule**: Only log a glitch event when the on-screen visual needle moves by $\Delta \ge 2.8\text{ semitones}$ in a single 16ms frame. Successfully suppressed consonant bursts ($\Delta < 1.0\text{ st}$) must never trigger glitch alerts.

---

## 5. UI/UX Principles & Screen Specifications

Before modifying the frontend, review the corresponding documentation:

* **[Universal UI/UX Baseline](docs/UI_UX_BASELINE.md)**:
  * 16ms input budget & zero main-thread blocking rule.
  * 100% Directional Reachability (every control reachable via D-pad / arrow keys alone).
  * WebKit GPU performance (native gradients, `translate3d`, `React.memo` limiting re-renders to $\le 2$ items).
  * Zero-emoji standard (use Lucide React icons).
* **Modular Screen Specs**:
  * [Song Browser & Carousel](docs/screens/song_browser.md)
  * [Gameplay Highway](docs/screens/gameplay_highway.md)
  * [Theatrical Ready Lobby](docs/screens/ready_lobby.md)
  * [Results Screen](docs/screens/results_screen.md)
  * [Settings Console Deck](docs/screens/settings_console.md)
  * [Modals & Overlays](docs/screens/modals_and_overlays.md)

---

## 6. In-Game Diagnostics & Telemetry Playbook

When debugging pitch stability or highway behavior in the running app:

1. **Press <kbd>D</kbd> during gameplay to open the Live Telemetry HUD**:
   * **Metrics Panel**: Displays live Raw MIDI, Frequency (Hz), Note Name, Octave Shift, Target Pitch, Display Pitch, Active Note Pitch, Clarity %, and RMS Energy.
   * **Live 3-Second Oscilloscope**:
     * **Amber line**: Target song note pitch.
     * **Cyan line**: Visual needle pitch.
     * **How to calibrate latency**: If the cyan voice curve steps up slightly after the amber note step, click `+5ms` or `+10ms` in the HUD until they align horizontally.
2. **Glitch Flight Recorder (Top of Telemetry HUD)**:
   * Captures any sudden needle jerk ($\ge 2.8\text{ st}$).
   * Click **"Copy Report"** to copy the full JSON trace to clipboard for instant analysis.
3. **Voice Debug WAV Recorder (<kbd>F9</kbd>)**:
   * Press <kbd>F9</kbd> in game to record 5.0 seconds of uncompressed 48 kHz microphone audio directly to `./debug_singing.wav` and simultaneously dump `./debug_pitch_trace.json`.
   * Inspect `debug_pitch_trace.json` to verify frame-by-frame pitch, locked offsets, and smoothed values.

---

## 7. Deeper Reading

For the complete DSP mathematical derivations, vocal tract physiology background, and historical post-mortems of resolved engine bugs, read:
👉 **[docs/ARCHITECTURE_AND_LEARNINGS.md](file:///Users/lagmoellertim/Projects/karaoke_ai/docs/ARCHITECTURE_AND_LEARNINGS.md)**
