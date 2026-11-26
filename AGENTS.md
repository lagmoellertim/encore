# Encore — Agent & Developer Handbook

Read this first. It says what the product is, where the code lives, how to verify and commit, and which rules must never break. Deeper material is linked, not repeated: **project knowledge (tickets, phases, decisions, documents) lives in beads and `docs/`, see §11.**

---

## 1. The product in one paragraph

Encore is **party karaoke for a TV**: a group on the couch, usually 2–4 people and sometimes 8 or more, passing microphones around and singing UltraStar songs. It is driven by game controller or keyboard, with the mouse as a convenience, and is designed at 1920×1080 to be read from about 3 m away. Players and mics are separate concepts (a mic has a fixed number and color; a player is just a name), and the singing screen scales by song *part*, not by person.

**Stack (decided):** Rust workspace (pitch detection, audio, video) + Tauri v2 desktop app with a React 19 / TypeScript / Tailwind frontend and an HTML5 canvas for the note highway. macOS, Windows and Linux are equal targets.

---

## 2. Commands

| Task | Command | Notes |
| :--- | :--- | :--- |
| Find project knowledge | `bd search "<query>"` and `rg -il "<query>" docs` | Tickets and decisions, then documents. See §11. |
| Verify everything | `pnpm verify` | Rust tests → bindings freshness → frontend build + bundle leak check → dev harness self-test → harness suites (input router, focus, shell, mic registry, smoke walk) and native UI test in parallel → the scoring test alone. The self-test does the build; the parallel stage runs with `ENCORE_SKIP_BUILD=1` because any `cargo build`, even a no-op, deletes and recreates the binary. About 1 min warm; failing runs print their output (`VERIFY_VERBOSE=1` prints all). A main agent runs it when told (§3); in an agent run, the orchestrator runs it once at the end. |
| Rust tests | `cargo test --workspace` | Single crate: `cargo test -p encore-core`. |
| Frontend build | `pnpm --filter encore-desktop build` (or `npm --prefix apps/desktop run build`) | `tsc && vite build`; must pass with 0 errors. |
| Dev harness self-test | `pnpm harness:selftest` (or `node tools/dev-harness/selftest.ts`) | Self-test exercising lifecycle, UI tools, screenshot, and console logs. |
| Dev harness smokewalk | `pnpm harness:smokewalk` (or `node tools/dev-harness/smokewalk.ts`) | E2E smoke walk with fake mic input and live pitch tracking. |
| Native UI test | `pnpm test:e2e` | Builds `encore` (debug) and runs WebdriverIO (`wdio.conf.ts`, specs in `tests/e2e/`) against the real Tauri binary. Headless and muted by default; `ENCORE_HEADLESS=0 pnpm test:e2e` shows the window. |
| Check release bundle | `pnpm check-release` | Verifies production release build strips all debug commands, state inspection, and HUD. The release build goes to the **main checkout's** `target/release`, shared by all worktrees. |
| Prune build cache | `pnpm prune-target` (`--force` to prune now) | Cargo never deletes old build variants, so `target/debug` grows by GBs a day. Over the limit (`ENCORE_TARGET_LIMIT_GB`, default 8) it cleans the workspace crates, then the whole dev profile if needed; next build ~2 min. Runs at the start of `pnpm verify`. |
| Run a ticket with agents | In Antigravity, select Gemini 3.8 Flash High and say `Run <bead-id>` | An orchestrator and its subagents work in their own worktrees and end in a `run/<ticket>` branch to test by hand. See "Agent runs" in the [Spec Process](docs/process/doc-4%20-%20Spec-Process.md). |
| Check how a screen looks | `pnpm capture <screen>` | About a minute, no model involved. Measures layout problems, and saves screenshots at several window sizes and inputs, next to their references, to `target/evidence/`. The window stays hidden, with motion off so each shot shows the final state. |
| Check pinned workbench frames | `pnpm capture --workbench [screen]` | About a minute, headless, no model. Shoots every pin of the screen in `apps/desktop/src/workbench/pins/<screen>.json` at 1920×1080 and 1280×720, frame only, to `target/evidence/<worktree>/workbench/<screen>/`. With no screen, every screen that has pins. Agents add, label and order pins by editing those JSON files; the workbench doesn't write them. Starts its own dev server. |
| Check a screen keeps the shared rules | `pnpm harness:screen-rules [screen]` | Walks each screen in `tools/dev-harness/test-screen-rules.ts` with keys, pad and mouse: focus ring whole at two window sizes, glyphs stay on mouse move, key and pad glyphs match, hover never scrolls. Part of `pnpm verify`. |
| Routine steps of an agent run | `node scripts/task.ts start\|tick\|merge <id> ...` | Starts a subtask, ticks its boxes without rewriting the text, and merges a finished one. |
| Check a ticket can be handed off | `pnpm check-handoff <id>` | Checks a ticket and its subtasks, and prints the rounds to run them in. |
| Run the app | `cargo run --bin encore` (or `npm start`) | Native app with audio capture, playback and video. |
| Export plugin protocol | `pnpm plugin-protocol` (or `cargo run --bin export_plugin_protocol`) | Writes `sdk/plugin-protocol.openrpc.json`. Part of `pnpm verify`. |
| Frontend only | `pnpm --filter encore-desktop dev` (or `npm --prefix apps/desktop run dev`) | Vite on :5173, no Tauri IPC (most features won't work). Use for the prototype workbench at `/` (`/?workbench`). |
| Regenerate design tokens | `pnpm --filter encore-desktop tokens` (or `npm --prefix apps/desktop run tokens`) | After editing `apps/desktop/src/design-system/tokens.json`. |

---

## 3. Working protocol: atomic changesets

**Who does what.** A main agent is the one the product owner talks to directly; a subagent is one started by another agent.

- **Subagents** each work in their own git worktree, never a shared one, and follow this protocol, except where their instructions in `.agents/agents/` say otherwise.
- **Main agents** work in the current checkout. They use a worktree, verify, walk the platform checklist, commit or close a ticket only when told, and being told to do one doesn't imply the others. A ticket's Definition of Done still has to hold before it is closed.

1. **Scope:** one self-contained unit of work per changeset (one screen feature, one DSP fix, one refactor). Don't mix unrelated subsystems.
2. **Verify:**
   - Rust: `cargo test --workspace` passes.
   - Frontend: the build passes, **and** the full app is exercised: `pnpm test:e2e` and/or the dev harness MCP tools (§5): navigate with keys, take a screenshot, check `eval_js`/DevTools for console errors. Never verify against the frontend-only Vite page alone. The e2e spec checks content, not console errors, so check those yourself.
   - UI work: use and look at the real app, compare it with the reference, and walk the Definition of Done in the [UI/UX Guidelines](docs/design/doc-5%20-%20UI-UX-Guidelines.md).
   - Cross-platform check: walk the platform checklist in [Platforms](docs/engineering/doc-9%20-%20Platforms.md).
3. **Record findings:** when a ticket lands, its final summary (`bd close <id> --reason "..."`) says what was done, deviations from the plan, measurements and follow-ups, right after the commit. A ticket without one isn't done.
4. **Commit** with conventional commits, and as a subagent, immediately after verification: `feat(<scope>):`, `fix(<scope>):`, `refactor(<scope>):`, `docs(<scope>):`, `test(<scope>):`. Name the bead ID in the message when there is a ticket.
5. **Commit only your own changes.** Stage your paths by name (`git add <paths>`), never `git add -A` or `git commit -a`. If a check fails because of someone else's work, say so instead of "fixing" it.
6. Don't commit debug artifacts (`debug_singing_*.wav`, `debug_pitch_trace_*.json` in `<app_data_dir>/debug/`, produced by F9).
7. **Every subagent gets its own git worktree.** Antigravity subagents get one with `workspace: "branch"`. Their work reaches `main` through a branch that the product owner merges. Never push. `bd` itself writes to `.beads/` in the main checkout, including from a subagent's worktree (§11).
8. **Tickets live in beads** and are managed with the `bd` CLI (§11). Find work with `bd ready -a agent`, and read a ticket with `bd show <id>`. Set it to `in_progress` when you start (`bd update <id> --status in_progress`), check off acceptance criteria and the Definition of Done only with evidence, and close it right after its commit. Only the planner creates tickets. A ticket labelled `needs-brief` gets its final brief before work starts. Don't create an implementation ticket before its spec is approved: a spec ticket creates its follow-ups as part of finishing, so the board holds no placeholders. Never write or approve a spec on your own.

---

## 4. Repository map

```
karaoke_ai/
├── crates/                         # Rust workspace members
│   ├── encore-core/                # Pure logic, no I/O
│   │   ├── src/pitch/              # McLeod Pitch Method (NSDF, peak picking, parabolic interpolation), MIDI helpers
│   │   ├── src/ultrastar/          # UltraStar .txt model & parser (beats, golden/freestyle/rap notes, ms timing)
│   │   └── src/scoring/            # Scoring rules
│   ├── encore-audio/               # CPAL mic capture & fake mics (input.rs), Symphonia playback & clock (playback.rs),
│   │                               # FFmpeg video (video.rs), DSP limiter (dsp.rs), key change (pitch_shift.rs),
│   │                               # unified device watcher
│   ├── encore-store/               # SQLite store (encore.db), migrations, song identity & rescan, settings, library query
│   ├── encore-plugins/             # Plugin host (Phase 3): plugin.toml, zip install, trust, options, child processes over JSON-RPC
│   └── encore-stretch/             # Vendored Signalsmith Stretch (C++, MIT) behind a safe wrapper; built with `cc` only
├── apps/desktop/
│   ├── src-tauri/src/
│   │   ├── lib.rs                  # App run(), plugin setup, command mounting
│   │   ├── state.rs                # AppState (store, audio engine, mic registry, gamepad service)
│   │   ├── paths.rs                # The one app data dir resolver (resolve_app_data_dir, ENCORE_DATA_DIR override)
│   │   ├── window.rs               # Main window visibility, headless mode (is_headless)
│   │   ├── error.rs                # AppError with typed error codes
│   │   ├── gamepad.rs              # Gilrs ~250 Hz background gamepad poller and family detector
│   │   ├── mics/                   # Mic registry, 4-rule matching, listen lease manager
│   │   ├── commands/               # Tauri commands: library, mics, playback, settings, debug
│   │   └── library/                # Recursive folder scanner and case-insensitive resolver
│   └── src/                        # React frontend
│       ├── App.tsx                 # Root component (< 80 lines): providers + shell
│       ├── shell/                  # Typed state machine, routes (all inside the Stage), overlay stack, toasts
│       ├── input/                  # Unified input router (pad/key/mouse), semantic useAction, useScope, useInputDevice
│       ├── focus/                  # 2D spatial navigation engine, useFocusable, FocusRegion (translate3d GPU scroll)
│       ├── ipc/                    # Generated Specta bindings: bindings.ts, debug_bindings.ts (DO NOT EDIT)
│       ├── design-system/          # "Encore" design system (encore/): tokens, faces, components, Stage; lib.ts glyph tables
│       ├── workbench/              # Dev-only prototype workbench: canvas, focus mode, scenarios, prototypes/<screen>/
│       ├── components/             # Screens as View + container: library/, get-ready/, sing/, results/, settings/;
│       │                           # song-stage/ (Library, Get Ready and Sing on one stage: the glide and the flight)
│       ├── hooks/                  # useGameInput (thin adapter over useAction), useSettings, useAudioPreview
│       ├── services/               # api.ts (typed IPC wrappers over ipc/bindings.ts)
│       └── audio/gameAudio.ts      # UI sound effects (dispatched to Rust AudioEngine sfx bus)
├── sdk/                            # Plugin protocol OpenRPC document (plugin-protocol.openrpc.json)
├── .agents/                        # Antigravity: orchestrator, implementer and reviewer agents, rules, MCP config
├── plugins/echo/                   # Echo plugin for the host's tests (debug builds only). Real plugins, USDB included, live in their own repositories
├── tools/dev-harness/              # Standalone test harness & WebDriver automation: MCP server (main.ts), CLI for agents (cli.ts), selftest.ts, smokewalk.ts
├── tests/e2e/                      # WebdriverIO specs against the native binary (wdio.conf.ts at the root)
├── scripts/                        # TypeScript scripts: verify.ts, test-tauri-ui.ts, check-release.ts, prune-target.ts, release-target.ts, setup-worktree.ts, clean-targets.ts, check-handoff.ts, task.ts
├── .beads/                         # beads: tickets, phases and decisions (§11). issues.jsonl is the committed copy; the database is ignored
└── docs/                           # product/ (concept, roadmap, input map) · design/ (guidelines, design system)
                                    # engineering/ (platforms, DSP & post-mortems, song format) · process/ · screens/
```

**Where pitch and scoring logic actually live:** raw pitch detection is Rust (`encore-core/src/pitch`, fed by `encore-audio/src/input.rs`). The post-processing that the invariants in §6 protect (register offset, plosive floor, latency compensation, smoothing, glitch detection) is in **`encore-core/src/pitch/pipeline.rs`**, and scoring is in **`encore-core/src/scoring/mod.rs`** (10,000 pts/part, tempo-independent, golden split, note threshold, combo, best-line), run per mic slot by `apps/desktop/src-tauri/src/singing.rs`. `apps/desktop/src/components/sing/SingScreen.tsx` receives the results as `sing_frame` and `sing_score` events: it draws them and displays the authoritative Rust-calculated scores.

---

## 5. Driving the running app via Dev Harness

The dev harness (`tools/dev-harness/`) runs as a standalone MCP server outside the Tauri app, communicating via standard stdio and automating the app through WebDriver (WebdriverIO). The harness manages the application lifecycle independently: listing tools never starts the app, and app crashes or rebuilds cannot terminate the MCP connection.

- **Architecture:** The harness compiles the app incrementally if stale (`cargo build --bin encore`), dynamically allocates a free OS port (`:0`), and launches the Tauri binary with WebDriver enabled (`TAURI_WEBDRIVER_PORT`).
- **Headless & Muted:** Every test launch (harness and `pnpm test:e2e`) runs headless (`ENCORE_HEADLESS=1`) and muted (`ENCORE_MUTE=1`, output buffers zeroed while master clock runs) by default. The window starts hidden (`tauri.conf.json`) and is shown only on a normal launch; headless runs never show it, and on macOS they also never activate the app or show a Dock icon, so tests don't take focus. To watch a run, pass `headless: false` to `app_start` or set `ENCORE_HEADLESS=0`.
- **Waiting:** suites wait for state with `tools.waitFor(...)` (screen, open mics, mic status) instead of fixed sleeps.
- **Registration:** Configured in `opencode.json` and `.mcp.json` running `node tools/dev-harness/main.ts`.
- **Diagnostics & Logs:** Unified log ring buffer captures stdout, stderr, and webview console logs with filtering.

| Tool | Purpose |
| --- | --- |
| `app_start` | Incremental build & launch (options: headless, muted, fake mics, `library_size` for a generated library with varied covers) |
| `app_restart` | Clean restart of the app session |
| `app_stop` | Stop the running app instance |
| `app_status` | Current status, PID, port, and uptime |
| `logs` | Retrieve app stdout, stderr, and webview console logs |
| `screenshot` | Return the window as an image and save the full-size PNG to `target/evidence/<workspace>/` |
| `press` | Press keys one after another; `Control+f` holds keys together as a chord |
| `click` | Click elements or coordinates in the webview |
| `move_mouse` | Move the pointer, which switches the app to mouse mode (no focus ring). Triggers no hover handlers |
| `hover` | Move the pointer onto what is at a point and trigger its hover handlers. CSS `:hover` can't be produced under WebDriver, so how hover looks needs a person |
| `settle` | Let the app react, then end running transitions. A hidden window never finishes them, so call it before measuring positions or sizes |
| `wheel` | Turn the mouse wheel over an element or point |
| `resize_window` | Resize the window, to check other sizes and shapes |
| `read_screen` | Read visible text, active element, and UI screen state |
| `eval_js` | Evaluate JavaScript in the webview context |
| `app_state` | Query debug state (mics, playback, library paths) |
| `library` | Query parsed UltraStar song library with search |
| `audio_devices` | List audio input devices seen by CPAL |
| `inject_pitch` | Inject synthetic pitch packets (debug builds only) |
| `record_voice_sample` | Record voice debug WAV to `<app_data_dir>/debug/` |

**Look at the screen.** Tests check text and routes, not what a screen looks like, so UI work needs real screenshots at several window sizes. Tests and agents always run hidden, so they never disturb the desktop. A hidden window doesn't run animations, transitions or `requestAnimationFrame`, so motion is for a person to judge, with `app_start` and `headless: false`. Antigravity starts MCP servers outside the worktree, so its agents use the same tools from their worktree's shell: `node tools/dev-harness/cli.ts <tool> '<json args>'`. `app_status` reports which checkout it acts on as `repo_root`.

---

## 6. Architecture & pitch invariants (non-negotiable)

Preserve these when touching architecture, pitch detection, audio or the highway canvas. Background and derivations: [Architecture and Learnings](docs/engineering/doc-10%20-%20Architecture-and-Learnings.md).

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

All persistent application data (settings, volumes, latencies, profiles, scores, library folders, plugin state and plugin options including their passwords) lives in SQLite (`<app_data_dir>/encore.db`) managed by `encore-store`. Passwords never reach the frontend ([Plugin Host](docs/screens/doc-31%20-%20Plugin-Host-Spec.md)).
- **Data directory resolver:** `paths.rs` (`resolve_app_data_dir()`) resolves `<OS data dir>/de.lagmoellertim.encore`. In debug builds, the `ENCORE_DATA_DIR` environment variable overrides it (used by the dev harness to isolate test data in `target/dev-harness/data-dirs/`). A debug run that sets `ENCORE_LIBRARY_DIR` without `ENCORE_DATA_DIR` gets a throwaway folder in the system temp dir, so test songs never reach the real library database.
- `localStorage` is strictly restricted to per-screen UI conveniences only. No cross-screen or permanent application data may be stored in `localStorage`. Never add new keys to `localStorage`.

### 6.4 Mic registry & listen leases

Mics are physical input channels numbered 1, 2, ... and owned by Rust (`apps/desktop/src-tauri/src/mics/`).
- **Identity & re-binding:** A mic is `device_id + input_channel` with a user-chosen mic colour (Encore's `MIC_COLORS`). Re-plugged devices match in priority order: exact device ID -> single unassigned candidate by name and channel count -> needs identifying -> missing.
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
  - `useInputDevice()` returns `{ device, glyphDevice, padFamily, gamepadConnected }`. `glyphDevice` is the last pad or keyboard used, which is what button hints show.
- **Focus Manager (`apps/desktop/src/focus/`):**
  - TV spatial navigation engine adhering strictly to the 7-rule focus contract ([UI/UX Guidelines](docs/design/doc-5%20-%20UI-UX-Guidelines.md) §5).
  - `useFocusable({ id, onConfirm, onFocus })` provides `{ ref, focused, focusSelf, focusProps }`.
  - `FocusRegion` scrolls grids using GPU `translate3d`, never `scrollIntoView`.
  - Hovering sets logical focus without drawing the focus ring or scrolling.

### 6.7 Shell state machine & navigation

- **State machine (`apps/desktop/src/shell/`):**
  - Routes: `main-menu` (the launch screen), Tabs (`library`, `get-songs` [hidden until Phase 3], `settings`), `get-ready(songId)`, `sing(setup)`, and `results(resultId)`.
  - Overlays: LIFO stack (`search`, `mic-check`, `players`, `downloads`), plus auto-dismissing floating toasts.
  - Invalid transitions are impossible by type (`ValidTransition<From>`).
  - Back navigation contract: Back on Settings or Library -> `main-menu`; Back on Get songs -> Library; Back on `main-menu` -> does nothing (it is the root; Quit is its button); Back on `get-ready` -> where it was opened from (Library, or search with its query); Back on `results` -> Library; Back always pops the top overlay first.
- **Stage and the song stage:**
  - Every route renders inside the Encore `<Stage>` (`shell/NewStageRouter.tsx`), the toasts too.
  - `library`, `get-ready` and `sing` render on one song stage (`components/song-stage/SongStageScreen.tsx`): the card glides between Library and Get Ready, and Start flies it into Sing. The stage only reads the route; transitions and Back are the state machine's.
  - The root element carries `data-screen="<route>"` and `data-overlay="<top overlay>"` (inspected by `read_screen`).
  - `App.tsx` is strictly minimal (< 80 lines, currently 18 lines) containing only `<ShellProvider>` and `<Shell />`.

---

## 7. UI/UX: rules, design system and screen specs

All UI work follows the **[UI/UX Guidelines](docs/design/doc-5%20-%20UI-UX-Guidelines.md)** and is built from the **Encore** design system in `apps/desktop/src/design-system/encore` ([Design System](docs/design/doc-6%20-%20Design-System.md)). Read both before touching `apps/desktop/src`.

**The workbench is the only UI source.** Screens are their approved Views and pinned frames in the workbench (`/` on the dev server); components are the design-system code they render. Design and brainstorm UI there, in code, as ideas, knobs and scenarios. Don't use external design tools (Figma or `.fig` files, Pencil, OpenPencil, Superdesign, image generators, design MCP servers or design skills) to design or as a source of UI. Older images under `docs/design/references/` are history; where they disagree with the workbench, the workbench wins. See "The one UI source" in the [Spec Process](docs/process/doc-4%20-%20Spec-Process.md).

**Hard constraints** (details in the guidelines):

1. Big screen first: designed at a 1920×1080 reference inside `<Stage>`, which fills the window with no black bars; read from ~3 m.
2. Pad alone and keyboard alone reach every action. The mouse is a convenience and needs no path of its own, because anyone with a mouse has a keyboard nearby. One exception: installing a plugin and typing a plugin's text or password options need a keyboard and mouse ([Plugin Host](docs/screens/doc-31%20-%20Plugin-Host-Spec.md) decision 13, [Plugins Settings](docs/screens/doc-32%20-%20Plugins-Settings-Spec.md)).
3. Glyphs follow the last pad or keyboard used (`InputDeviceProvider`) and stay while the mouse is in use; never two devices at once.
4. Any number of players; never a fixed "Player 1 / Player 2".
5. Players and mics are separate: **color and number belong to the mic, the name belongs to the player.**
6. Scale by part by default: one pitch lane per part, one score card per active mic. The **Lanes** setting can give each mic its own lane ([Sing spec](docs/screens/doc-26%20-%20Sing-Screen-Spec.md)).
7. One ivory focus ring (`is-focus` + `data-focus`), always visible; hover never draws it.

**Never:** fixed P1/P2 · per-player colors · hover-only actions · text < 20 px at 1080p · controls outside the safe area · a second ivory main button · emoji · hard-coded hex outside the design system · CSS relative colours (`oklch(from …)`, the webview doesn't draw them) · the song's colour on Sing.

**Building a new screen:**

1. Start from the approved spec and its prototype. A spec is a document under `docs/screens/` based on the [Screen Spec Template](docs/screens/doc-7%20-%20Screen-Spec-Template.md) with layout, components, pad/keyboard/mouse mapping and focus rules. Its prototype in the workbench (`/?workbench`) is the screen's UI and the source of truth for how it looks; see "Prototypes and the workbench" in the [Spec Process](docs/process/doc-4%20-%20Spec-Process.md).
2. **A screen is a View plus a container.** `<Screen>View` draws from props and reports through callbacks, and never calls IPC, the shell or `services/`. `<Screen>Screen` loads the data and renders the View. The app imports the View from the prototype's promotion; never redraw it.
3. The View is built inside `<Stage>` + `<Screen>` with design-system components and shows a `HintBar`. Missing a component? Add it to the design system first.
4. Check it against the pinned frames in the workbench and in the full app; walk the Definition of Done (incl. 1, 2, 4 and 8 singers).

**Screen specs:** [Shell](docs/screens/doc-8%20-%20Shell-Screen-Spec.md), [Library](docs/screens/doc-24%20-%20Library-Screen-Spec.md), [Sing](docs/screens/doc-26%20-%20Sing-Screen-Spec.md), [Settings](docs/screens/doc-27%20-%20Settings-Screen-Spec.md) and [Get Ready](docs/screens/doc-29%20-%20Get-Ready-Screen-Spec.md) are approved, each with an "Encore" section that describes how it looks now; [Results](docs/screens/doc-28%20-%20Results-Screen-Spec.md) is still a draft, though its Encore look is approved (its "Encore" section). The [Plugin Host](docs/screens/doc-31%20-%20Plugin-Host-Spec.md) is approved: plugins are zips with a `plugin.toml`, run as child processes, and the host doesn't know what they do. Song sources come later as a spec on top of it; no app code names a website, video platform or download tool. The older specs (song select, search, the Search overlay doc-25, who's singing, singing, settings, the Plugin Contract doc-30) are in `docs/screens/superseded/`, tagged `superseded`: [UX Concept](docs/product/doc-1%20-%20UX-Concept.md) overrides them, and each is replaced when its screen is rebuilt. Player management, mic identify, first-run, loading and error states are described in the [UX Concept](docs/product/doc-1%20-%20UX-Concept.md).

**One look:** every screen uses Encore (decision bd-ve8, "Encore replaces After Hours", 2026-11-15). The old Royal Indigo and After Hours looks are gone; `docs/screens/legacy/` is history.

---

## 8. Diagnostics and harness recording

The in-game telemetry HUD (D) and F9 key were removed with `GameplayView` (see `docs/screens/doc-26 - Sing-Screen-Spec.md`). The dev harness tool `record_voice_sample` and the Rust command `record_voice_debug_sample` remain available for automated testing. Glitch detection stays in `pipeline.rs` (invariant §6.2.6).

`<app_data_dir>` is one folder for everything the app writes (debug captures, `ui-sounds/` overrides, `library_folders.json`): `<OS data dir>/de.lagmoellertim.encore`, the same as Tauri's `app_data_dir()`. Debug builds: `ENCORE_DATA_DIR` overrides it.

---

## 9. Product concept & architecture roadmap

The product direction, visual concepts, and technical roadmap have been settled. See:
- **[UX Concept](docs/product/doc-1%20-%20UX-Concept.md)**: Product identity, party ergonomics, screen layouts, and domain model (party vs. mics, song parts, scoring).
- **[Roadmap](docs/product/doc-2%20-%20Roadmap.md)**: Strategy for moving from today's code to the concept, and what stays out of v1.
- **Phases** (`bd epic status`, `bd list -t epic --all`): one epic per phase, with its goal, exit criteria, order and risks. Its steps are its child tickets.
- **[Input Map and Domain Model](docs/product/doc-3%20-%20Input-Map-and-Domain-Model.md)**: the confirmed input map, mics and parts.
- **[Spec Process](docs/process/doc-4%20-%20Spec-Process.md)**: specs are the product owner's decisions: agents never write or approve them on their own.

---

## 10. Further reading

- [Architecture and Learnings](docs/engineering/doc-10%20-%20Architecture-and-Learnings.md): audio pipeline and latency anatomy, MPM in Rust, vocal physiology vs. DSP, highway smoothing, and post-mortems of past engine bugs. Read the relevant post-mortem before changing pitch or highway code.
- [Song File Format](docs/engineering/doc-11%20-%20Song-File-Format.md): why UltraStar with a format-agnostic core, and when to revisit that.

---

## 11. Beads and docs: the project knowledge base

Everything we know about the project that isn't code or this handbook lives in beads (tickets, phases, decisions) or `docs/` (documents). **Search them before planning or answering a question about the project.**

| Looking for | Where | How |
| --- | --- | --- |
| Tickets and decisions | Beads, by title | `bd search "<query>"`; add `--desc-contains "<text>"` for descriptions. Closed beads are included. |
| Documents | `docs/` | `rg -il "<query>" docs` |
| What to do next | Tickets | `bd ready -a agent` |
| What a landed step did and found | The close reason of its closed ticket | `bd show <id>` |
| Phases and their progress | Epics | `bd epic status`, `bd show <id>`, `bd children <id>` |
| Why something is the way it is | Decision beads | `bd list -t decision --all`, `bd show <id>` |
| Concept, guidelines, specs, post-mortems | Documents | `ls -R docs`; a document's `doc-<n>` is in its file name |
| An old ID from a commit message (`TASK-11`, `decision-6`, `m-2`) | The bead's external reference | `grep '"TASK-11"' .beads/issues.jsonl` |
| The big picture | Tree of open work | `bd list --status open --limit 0` |

**Rules**

- **IDs follow the phase.** Phase epics are `bd-p<n>` (`bd-later` for later work), their tickets `bd-p2.11` and subtasks `bd-p2.11.1`; `bd create --parent` numbers these for you. Decisions and tickets with no parent keep a hash (`bd-u8a`). A new phase's epic is created with `--id bd-p<n>`. A ticket that moves phase gets its new ID with `bd rename <old> <new>`. Refer to documents as `doc-<n>`. Don't invent numbering schemes, and don't put an ID in a title.
- **Everything has one home.** A finding goes in its ticket's final summary (close reason). A choice that outlives its ticket becomes a decision bead (`bd create -t decision`, with Context, Decision and Consequences in its description, closed with reason `accepted`). Reference material goes in a document under `docs/`. Phase-level goals and rules go in the phase's epic. A ticket with subtasks is an epic too.
- **Write a ticket as a work order for a stranger:** why it exists and its `## Starting point` in the description (see "Ticket template" in the [Spec Process](docs/process/doc-4%20-%20Spec-Process.md)), testable outcomes as `--acceptance`, order with `--deps blocked-by:<id>`, the phase with `--parent <epic>`, the spec with `--spec-id "docs/screens/..."`, and other links as metadata: `--metadata '{"documentation":["docs/..."],"references":["docs/..."]}'`. End its acceptance criteria with a `## Definition of Done` checklist holding the project's items. In an epic, only the epic has this checklist, and it applies to every subtask:

1. `pnpm verify` passes.
2. The platform checklist in the Platforms doc is walked.
3. UI work: the full app is exercised through the dev harness and the Definition of Done in the UI/UX Guidelines doc is walked.
4. The final summary records what landed, any deviations and measurements, and follow-ups.
5. The ticket is closed with its final summary right after its conventional commit, which names the bead ID and only your own paths.

- **Check boxes with `node scripts/task.ts tick <id> "<part of the box's text>" ...`.** Beads has no tick command of its own.
- **Hand off for autonomous agents:** Gemini 3.8 Flash High does all the agent work without asking questions, so walk "Ready for agent" in the [Spec Process](docs/process/doc-4%20-%20Spec-Process.md) before assigning `agent`. Screen tickets also follow its "UI tickets" section.
- **Assignees:** only `agent` and `human`. `agent` can be picked up, `human` can't. The project has one human, who is also the product owner, so specs and approvals are `human` too. A ticket with no assignee isn't briefed yet (label `needs-brief`); assign it `agent` once its brief is final. Don't use `bd update --claim`: it replaces the assignee with your own name.
- **Ticket state is global.** All branches and worktrees share one database, so a change is visible at once, and doesn't travel with a commit. If a branch with closed subtasks is abandoned, `bd reopen` them.
- **Change things through `bd` or the `beads` MCP server (`beads-mcp`, registered in `.mcp.json` and `opencode.json`), not by editing `.beads/`.** Install them with `brew install beads` and `uv tool install beads-mcp`.
- **Retire instead of deleting:** `bd close <id> --reason "..."` plus `bd label add <id> archived` for canceled or duplicate tickets, then `bd dep remove <id> <parent>` so it doesn't count as progress in `bd epic status`; move documents that no longer apply to `docs/screens/superseded/` or tag them `superseded`.
- **Keep the committed copy current.** The database is local and ignored by git, and `bd` refreshes `.beads/issues.jsonl` in the main checkout. With no git remote, that file is the only backup. The product owner commits it there (`chore(beads): sync issues`) when merging a branch. After a fresh clone, run `bd bootstrap`, which rebuilds the database from it, then `chmod 700 .beads` and `git config beads.role maintainer`.
- **After merging branches,** run `bd dep cycles`. (`bd doctor` isn't supported with the embedded database; only its `--check=` variants are.)
- **`bd` needs to leave the sandbox** in an agent worktree, because the database is in the main checkout.
