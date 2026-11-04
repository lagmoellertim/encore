# Phase 2 backlog

> **Superseded by Backlog.md (see `AGENTS.md` §11), 2026-11-04. Don't read or update this file.** The tickets are in `backlog/tasks/`. It stays only so the unmerged TASK-2 and TASK-3 commits, which edit it, still apply; TASK-81 removes it.

> **Status:** living list · 2026-11-03 · Part of [PHASE_2.md](PHASE_2.md) (step plan and findings) and [../ROADMAP.md](../ROADMAP.md). Spec work: [SPECS.md](SPECS.md).
> We plan Phase 2 iteratively: every ticket says what we know now, whether it can start, and what it waits for. A ticket marked **Ready** has a brief an agent can pick up as is. When a blocker clears, the ticket's brief is written here before it starts.

## Board

| Ticket | Roadmap | Title | Status | Depends on | Owner |
| --- | --- | --- | --- | --- | --- |
| [P2-01](#p2-01-pitch-pipeline-to-rust) | 2.1 | Pitch pipeline to Rust | **Ready** | — | agent |
| [P2-02](#p2-02-scoring-to-rust) | 2.2 | Scoring to Rust | Blocked | P2-01 | agent |
| [P2-03](#p2-03-key-preview-with-pitch-shift) | 2.3 | Key preview with pitch shift | **Ready** | — | agent |
| [P2-04](#p2-04-header-frame-and-shared-components) | 2.4 | Header frame and shared components | **Ready** | — | agent |
| [P2-05](#p2-05-mic-ring-palette) | 2.4 | Mic ring palette | Blocked | D-01 | agent |
| [D-01](#d-01-mic-ring-colors-in-the-reference-design-system) | — | Mic ring colors in the reference design system | Open | — | product owner |
| [S-01](#s-01-librarymd-spec) | S1.1 | `library.md` spec | Open | — | product owner |
| [S-02](#s-02-get_readymd-spec) | S1.1 | `get_ready.md` spec | Open | — | product owner |
| [S-03](#s-03-singingmd-spec) | S1.1 | `singing.md` spec | Open | — | product owner |
| [S-04](#s-04-resultsmd-spec) | S1.1 | `results.md` spec | Open | — | product owner |
| [P2-06](#p2-06-library-screen) | 2.5 | Library screen | Blocked | S-01, P2-04 | agent |
| [P2-07](#p2-07-get-ready-screen) | 2.6 | Get Ready screen | Blocked | S-02, P2-03, P2-04, P2-02 | agent |
| [P2-08](#p2-08-sing-and-pause) | 2.7 | Sing + Pause | Blocked | S-03, P2-01, P2-02, P2-04 | agent |
| [P2-09](#p2-09-results-screen) | 2.8 | Results screen | Blocked | S-04, P2-02, P2-04 | agent |
| [P2-10](#p2-10-phase-2-exit-walkthroughs-and-legacy-cleanup) | exit | Phase 2 exit: walkthroughs and legacy cleanup | Blocked | P2-06 … P2-09 | agent |
| [M-01](#m-01-carried-over-audio-engine-measurements) | — | Carried-over audio engine measurements | Open | — | human (needs hardware) |

```
P2-01 ──► P2-02 ──┬──► P2-07 (also S-02, P2-03, P2-04)
                  ├──► P2-08 (also S-03, P2-01, P2-04)
                  └──► P2-09 (also S-04, P2-04)
P2-03 ──► P2-07
P2-04 ──► P2-06 (also S-01), P2-07, P2-08, P2-09
D-01  ──► P2-05
P2-06 … P2-09 ──► P2-10
```

**What can run in parallel now:** P2-01, P2-03 and P2-04 touch different files (P2-01: `karaoke-core`, `src-tauri/src/mics/`, `GameplayView.tsx`; P2-03: `karaoke-audio/src/engine.rs`, `commands/playback.rs`; P2-04: `design-system/`, `shell/`). The only shared file is the generated `ipc/bindings.ts`: whoever lands second regenerates it (`pnpm bindings`) after rebasing. P2-02 waits for P2-01 because both rewrite the same part of `GameplayView.tsx`.

**Rules for every ticket** (from `AGENTS.md` §3 and [PHASE_2.md](PHASE_2.md)): one atomic changeset; `pnpm verify` passes; platform checklist in `docs/PLATFORMS.md` walked; UI work walks the Definition of Done in `docs/UI_UX_GUIDELINES.md`; a *Findings* entry `### <step> <title> (<date>)` at the bottom of `PHASE_2.md` in the same commit; conventional commit; stage only your own paths. A screen ticket whose spec isn't marked *approved* in `SPECS.md` stops and reports instead of guessing.

---

## Ready

### P2-01 Pitch pipeline to Rust

**Status:** Done · Landed in 2.1 (2026-11-03) · **Depends on:** nothing · **Unblocks:** P2-02, P2-08 · **Size:** large.

**What we know**

- Raw pitch detection is already Rust (`karaoke-core/src/pitch`, fed by `karaoke-audio/src/input.rs`); the mic registry emits it per mic as `mic_pitch` (`MicPitchEvent { number, pitch: PitchResult }`, `src-tauri/src/mics/mod.rs` ~l. 648).
- The post-processing lives in `apps/desktop/src/components/GameplayView.tsx` (3.1k lines), spread over ~20 `useRef` maps (l. 296–330) and two loops: the game loop (~l. 967–1260: active-note lookup with short-note lead/tail tolerance, voicing hysteresis with RMS/clarity gates, hit detection) and the canvas render path (~l. 1411–1900: plosive floor at l. 1665, octave/register voting, smoothing with dynamic alpha and magnetic attraction, glitch detection at l. 1867–1894).
- Latency compensation today reads `settings.default_latency_ms` (l. 336). The store already keeps latency **per device** (`device_get_latency` / `device_set_latency`, table `device_latencies`); the Rust pipeline must use the mic's device latency.
- `wrapSemitones()` (l. 118) does `% 12`. Invariant 6.2.1 forbids wrapping the needle projection; check every use and don't port a wrapped projection.
- Fixtures: `crates/karaoke-audio/tests/pitch_golden.rs` with `fixtures/synthesized_test.{wav,golden.json}`; fake mics from WAV files exist (Phase 0.6) and the harness starts them with `app_start({ fake_mics })` (see `tools/dev-harness/smokewalk.ts`).

**Brief**

> Move the pitch post-processing that `GameplayView.tsx` does today into Rust, so the frontend only draws.
>
> 1. **Characterise first.** Before porting, write down (in the Findings entry) every stage the legacy code applies between `mic_pitch` and what it draws or scores, with its constants: voicing gates, plosive floor, register offset voting and when it may calibrate, active-note lookup with lead/tail tolerance, latency compensation, smoothing (alpha, magnetic attraction), glitch detection. Where the render path and the game loop compute the same thing differently, note it and pick one; say which.
> 2. **Port into `karaoke-core`** as a pure, I/O-free pipeline (e.g. `karaoke-core/src/pitch/pipeline.rs`): one instance per mic, fed raw `PitchResult` frames plus the song position at which each frame was captured. Per frame it outputs: corrected (projected) pitch, voicing, the active note it is matched against (part, line, note index) and hit state (no score yet; that is P2-02). Parts are indexed (`Song` parts), not P1/P2.
> 3. **Unit tests, one per invariant in `AGENTS.md` §6.2** (1 continuous projection, no `% 12`; 2 no calibration on silence / unvoiced / intro / clarity < 0.70; 3 reject raw MIDI < 38.0; 4 notes looked up at `position − device latency`; 6 glitch only at ≥ 2.8 st in one 16 ms frame, never for suppressed bursts < 1.0 st, not at note onsets or intentional leaps). Invariant 5 (HiDPI canvas) stays in the frontend. Add a golden test that runs a recorded or synthesised WAV through detection + pipeline against a small chart and compares against a stored trace.
> 4. **Wire it in the app.** A minimal Rust sing session (in `src-tauri`) holds the loaded song, the mic → part assignment and each mic's device latency, reads the master clock, runs one pipeline per mic while a `pitch` lease is open, and emits a new typed event (e.g. `sing_frame` per mic, via `tauri_specta::Event`). Regenerate bindings. The legacy pitch post-processing refs in `GameplayView` are deleted, and the view draws from the new event. Purely visual interpolation between events at 60 fps stays in the frontend.
> 5. **No visual change.** Compare before/after with the harness: same song, same fake-mic WAV, screenshots at fixed positions and the debug pitch trace (F9 trace / telemetry HUD values). Record the comparison in Findings. Debug-only tools (telemetry HUD, glitch recorder) keep working and stay behind `cfg(debug_assertions)` / `import.meta.env.DEV`.
>
> **Out of scope:** scoring (P2-02), any new UI, the highway redesign (P2-08).
>
> **Done when:** the Rust pipeline emits per-mic corrected pitch, voicing, active note and hit state; `GameplayView` has no pitch post-processing left and looks and behaves the same; every §6.2 invariant (except 5) has a named Rust test; `pnpm verify` passes. Read `docs/ARCHITECTURE_AND_LEARNINGS.md` (pitch and highway post-mortems) before changing behaviour.

**Open questions:** none blocking. If the characterisation finds behaviour that looks like a bug, keep it in this step (no visual change) and list it as a follow-up.

---

### P2-03 Key preview with pitch shift

**Status:** Ready · **Depends on:** nothing · **Unblocks:** P2-07 · **Size:** small.

**What we know**

- Library preview already plays through the Rust engine's preview bus: `preview_play(audioPath, vocalsPath, startMs)` / `preview_stop` (`commands/playback.rs` l. 161–177 → `PreviewState` / `PreviewSlot` in `karaoke-audio/src/engine.rs` ~l. 201–370, with fades).
- A phase-vocoder pitch shifter exists: `karaoke-audio/src/pitch_shift.rs` (±8 semitones). Song playback already uses it via `start_media_playback(..., pitchShiftSemitones)`; the preview path does not.
- Key range in the domain model is −6 … +6 (S1.0). Concept walkthrough C: Key ◂ −3 → *Preview* → sounds right → Start.

**Brief**

> Let the preview bus play a song at a shifted key, so Get Ready can offer *Preview in this key*.
>
> - Extend the preview API with a key shift in semitones (−6 … +6, validated in Rust, `AppError` on out-of-range): `preview_play` gets an optional `keyShift`, and a new `preview_set_key(keyShift)` retunes the playing preview without restarting it from the start (a short crossfade is fine; no clicks).
> - Use the existing `pitch_shift.rs`; don't add a second shifter. Shift the backing track and the vocals stem (if any) together so they stay in sync. Shift 0 must bypass the shifter (bit-identical to today's preview).
> - Run the shifter off the audio callback's hot path if it can't keep real time inside it; measure the callback time with the shifter on and record it in Findings.
> - Tests in `karaoke-audio`: a sine at a known frequency through the preview path at +3 and −5 comes out at the expected frequency (check with the MPM detector, ±10 cents), and shift 0 is bit-identical. Regenerate bindings.
> - No UI in this step. The legacy `ReadyLobbyScreen` may call it only if that's a one-line change; otherwise the first caller is P2-07.
>
> **Done when:** `preview_play` with a key shift and `preview_set_key` work from the dev harness (`eval_js` through the generated commands), the tests pass, the platform checklist is walked (no OS-specific audio code), and `pnpm verify` passes.

**Note:** this step touches the audio engine, so it's a good moment for [M-01](#m-01-carried-over-audio-engine-measurements) if someone has the hardware at hand.

---

### P2-04 Header frame and shared components

**Status:** Ready · **Depends on:** nothing (spec `shell.md` approved 2026-11-02; mic registry 1.5, focus 1.10, shell 1.11 landed) · **Unblocks:** P2-06 … P2-09 · **Size:** medium. The mic palette part is split out into [P2-05](#p2-05-mic-ring-palette) because its colors aren't designed yet.

**What we know**

- Spec: `docs/screens/shell.md` (header regions, mic strip states and sizing, hint bar per route, overlay stack rules, Back rules). Component table and copy updates: [PHASE_2.md](PHASE_2.md) §2.4.
- Every product route except the hidden `get-songs` is still a legacy full-window route (`shell/Shell.tsx` l. 16–21), so the new header is only visible on `NewStageRouter` routes until P2-06 lands. Verification has to go through the gallery and the `get-songs` route (reachable via `window.__shell` in dev).
- The 1.5 gap the spec mentions (three-way mic state) is already closed: `Mic.status: "connected" | "missing" | "needs_identifying"` in the bindings. Levels come from `mic_levels` only while the screen underneath holds a lease; the header never takes its own.
- `shell/Toasts.tsx` already renders toasts for the overlay stack from 1.11; the `Toast` design-system component should replace its markup, not add a second toast system.
- Mic check itself is Phase 4. The `mic-check` overlay route exists in the shell's overlay stack.

**Brief**

> Build the shell's header frame and the shared components from `shell.md`, in the After Hours design system.
>
> 1. **Components** (in `apps/desktop/src/design-system/`, typed, with all their states in the gallery `/?ah-gallery`, `focused` prop where focusable, tokens only, sizes per `UI_UX_GUIDELINES.md`):
>    - `Overlay`: modal container with scrim, its own focus scope (`ScopeProvider`), B/Esc closes, gives focus back on close. Generalises `Menu`; move `Menu` onto it.
>    - `Toast`: non-blocking, bottom-right, 4 s, suppressed during Sing. Replace the markup in `shell/Toasts.tsx`.
>    - `MicStrip`: one dot per configured mic with its number; connected / missing / needs identifying; live level only when levels arrive; sizing rules from `shell.md` (40 px up to 8, shrinking to 28 px at 12, growing left beyond). Whole strip is one click target. Replaces the avatar stack in `PartyStatus`. Use the mic's current color as stored (`Mic.color`) through `micColor`; the named palette comes in P2-05.
>    - `Screen`: a `tabs` slot for the full header and a reduced variant (back + song title).
>    - `SideNav`: stops handling LB/RB (they always switch tabs).
>    - Copy updates from PHASE_2.md §2.4: `KeyButton` wide keys drop the "Y = Space" glyph; `PlayerChip` "Sang N× tonight" → "this session"; `MicCard` Part toggle uses Part A / B / …; remove "next in line" wording.
> 2. **Header frame in the shell:** full header with `TabBar` (Library / Settings; Get songs stays hidden until Phase 3) on tab routes, reduced header on `get-ready` / `results`, none on `sing`. Mic strip fed by `mics_list` + `mics_changed` + `mic_levels`. `HintBar` content per route from the table in `shell.md`. Download badge and session chip are not rendered. Header is not in the focus graph; LB/RB · Q/E switch tabs and don't wrap; Menu · M · click on the strip opens the `mic-check` overlay.
> 3. **Mic check placeholder:** until Phase 4 the `mic-check` overlay shows the configured mics with number, color and state in an `Overlay` and nothing else. Record this in Findings as temporary.
> 4. Legacy screens keep rendering full-window; don't touch them beyond the copy updates.
> 5. **Tests:** extend `tools/dev-harness/test-shell.ts` (or a new suite wired into `pnpm verify`) for: header variant per route on the Stage routes available, tab switching and no wrap, Menu opens and Back closes the mic-check overlay with focus restored, mic strip reflects a fake mic going missing. Gallery screenshots of every component state go in the Findings entry.
>
> **Done when:** the header frame matches `shell.md` on every route that renders on `<Stage>` today (and in the gallery for the others), each component above is in the gallery and passes the component items of the Definition of Done, and `pnpm verify` passes.

**Open question for the product owner** (not blocking; the default above applies unless decided otherwise): is a bare mic list acceptable as the Mic check placeholder until Phase 4, or should Menu do nothing until then?

---

## Blocked

### P2-02 Scoring to Rust

**Status:** Blocked by P2-01 (consumes its per-frame hit state; both rewrite the same part of `GameplayView`) · **Unblocks:** P2-07, P2-08, P2-09 · **Size:** medium. The brief is ready to go as soon as P2-01 lands.

**What we know**

- `karaoke-core::ScoreCalculator` exists (`scoring/mod.rs`: `new(&Song)`, `record_sample(is_hit, is_golden, is_freestyle, beat_fraction)`, `get_stats()`, `RatingGrade::from_score`, `title()`) but the app doesn't use it.
- The frontend scores in `GameplayView` (stats per singer in the game loop ~l. 1060–1260, combo/miss counting l. 1212, `calculateRating` l. 905, final results l. 935). Difficulty tolerances live in `PITCH_DIFFICULTY_CONFIGS` (`apps/desktop/src/types.ts`); the Rust `Difficulty` enum is in `karaoke-store` settings.
- The store already has a `scores` table with `profile_id, is_guest, difficulty, key_shift, score, …` and insert code (`karaoke-store/src/store.rs` ~l. 1095–1150), and the library returns `BestScoreInfo`. There is no Tauri command that saves a score yet.
- The shell's results route is `results(resultId)`, so the final result needs an id the Results screen can load.
- A score sung in another key is valid; the key is stored with it (concept §10).

**Brief (draft, final once P2-01 has landed)**

> Score in Rust: one scorer per mic slot, fed by the P2-01 pipeline.
>
> - Per slot: song part, difficulty (easy / normal / hard, tolerances moved from `PITCH_DIFFICULTY_CONFIGS` into Rust, and that TS table deleted) and key shift (target note pitch + key shift is what counts as on pitch). Build on `ScoreCalculator`; extend it rather than writing a second one.
> - The sing session from P2-01 takes the full setup (song, slots with mic, part, difficulty, singer reference, key) and emits typed live score events (score, line rating, combo per slot) and, at the end, a final result with an id. Commands: `result_get(id)`.
> - Persist each scored slot to `scores` with difficulty and key shift, and update the song's last key (`song_prefs`). Anonymous slots are kept in the result but not written to `scores` until named (how they get a name is S-04 / P2-09).
> - Delete the frontend scoring from `GameplayView` (`noteHitsRef`, stats, `calculateRating`); the legacy view and `ResultsView` show the Rust numbers.
> - Tests: scorer unit tests per difficulty, golden notes, freestyle ignored, key shift; and the phase's **fake-mic score test**: a WAV synthesised from a small chart (sine tones at the note pitches, a few notes deliberately off) sung through a fake mic in the harness, asserting the final score within a stated range.
>
> **Done when:** no scoring logic is left in the frontend, live and final scores come from Rust, scores persist with key and difficulty, the fake-mic score test runs in `pnpm verify`.

**Open questions:** combo and line-rating rules ("Great!", "Perfect line!") may be refined by S-03 `singing.md`; P2-02 ports today's behaviour and S-03 changes become a follow-up.

---

### P2-05 Mic ring palette

**Status:** Blocked by D-01 · **Size:** small.

**What we know:** the `mic-1 … mic-8` tokens in `design-system/tokens.json` become ~12 named ring colors (red, blue, green, yellow, orange, purple, pink, cyan, white, grey, mint, magenta), clearly apart from lime (focus), gold (reward) and warning amber (S1.0). `micColor()` (`design-system/lib.ts` l. 175) takes the mic's palette key instead of its number. The registry already stores a color per mic (`Mic.color`, `mic_set_color`); new mics get a key no other mic uses. Past 12 mics colors may repeat; the number always shows.

**Brief (draft):** add the palette tokens from D-01 to `tokens.json` (regenerate tokens), switch `micColor` and every caller to palette keys, make `mic_add` preselect an unused key in Rust, migrate nothing (old data may be dropped per the persistence decision), update the gallery and `DESIGN_SYSTEM.md`.

---

### P2-06 Library screen

**Status:** Blocked by S-01 (`library.md`) and P2-04 (header frame, `Overlay` for search) · **Size:** large.

**What we know**

- Components expected (final list comes from the spec): `CoverGrid` (virtualised `SongTile` grid, row-by-row `translate3d`, `FocusRegion`), `ShelfList`, `SongDetailStrip` (metadata, flags, best score + holder, `PreviewIndicator`), `OnScreenKeyboard` (alphabetical 9-column grid with suggestions row; X deletes, LB/RB move the cursor; hidden when the last input was keyboard or mouse), `ScanProgress`.
- Data is ready in Rust (1.6): `library_query`, `library_shelves`, `library_letters`, `library_song`, `favorite_set`, `library_scan_progress`; measured < 8 ms per query at 10k songs. Preview playback: `preview_play` / `preview_stop`.
- Library becomes the first product route on `<Stage>`; the legacy `SongSelectionStage` and `QuickJumpOverlay` are deleted. "Search online" is a Phase 3 row and stays hidden.
- Spec must settle: shelves and counts, grid size at 1080p, detail strip fields, preview timing (600 ms rest, crossfade), sort cycle, search overlay layout, empty / scanning / broken-song states.

---

### P2-07 Get Ready screen

**Status:** Blocked by S-02 (`get_ready.md`), P2-03 (key preview), P2-04 (reduced header, `Overlay`) and P2-02 (the setup it hands to Sing is the scorer's slot model) · **Size:** large.

**What we know**

- Content (roadmap): parts, mic slots with live meters, "sing to add a mic", guest name or anonymous, difficulty, key ±6 with preview, video toggle. Deletes `ReadyLobbyScreen`.
- Components expected: `MicSlot` (evolves `MicCard`; empty "+ Add a mic" variant), `Stepper` (signed ‹ −2 › with "original: C major"), `SingerPicker` (This session · All profiles · New guest · Anonymous; profiles empty until Phase 5).
- Rust support present: `mics_listen` in `level` mode, `mic_levels`, `mic_first_voice(lease, timeout, exclude)` for "sing to add a mic" (only among configured, unassigned mics). New mics are added in Mic check, not here.
- Needs from Rust that may be missing: last setup (mic → singer, difficulty, part split) and last key per song for defaults (`song_prefs` exists in the store; commands may not). The spec's "data from Rust" list decides; gaps become part of this ticket or a small Rust ticket before it.
- `aura_players` in `localStorage` must not be read by the new screen (Phase 1 review); guest names for the session live in Rust or in memory until Phase 5.

---

### P2-08 Sing + Pause

**Status:** Blocked by S-03 (`singing.md`), P2-01, P2-02, P2-04 (`Overlay` for the pause menu) · **Size:** large.

**What we know**

- A highway renderer that only draws Rust events: one lane per part, a needle per mic in its mic color, lyrics (current line filling, next dimmed, countdown in long gaps, "Skip intro" over 10 s), slim score bar (one card per active mic), line ratings near the lane. Existing components: `ScoreCard`, `PitchLane`, `LyricLine`, `Menu`; the spec says what changes.
- Pause: Resume, Restart, Key (applies on resume, restarts the current line), Guide vocal volume, End song → results, Quit to library (confirm). Back and Menu resume with a 3 s count-in. Auto-pause on mic loss or device failure (walkthrough E: "Mic 2 disconnected …" → Continue → "not scored"). Mic loss comes from `mics_changed` status `missing`.
- Deletes `GameplayView` and with it the `aurakaraoke_highway_layout` `localStorage` key. Invariant 6.2.5 (HiDPI canvas) applies to the new renderer.
- Layouts tested for 1 / 2 / 3+ parts and 1 / 4 / 8 mics.

---

### P2-09 Results screen

**Status:** Blocked by S-04 (`results.md`), P2-02 (final result + persistence), P2-04 · **Size:** medium.

**What we know:** one `ResultCard` per mic slot (rank, singer, difficulty badge, score, rating word, stats, personal-best highlight); duets grouped by part with a combined duet score; actions *Back to library* (focus on the song just sung) and *Sing again* (Get Ready with the same setup); anonymous singers get "Add a name to keep this score"; "Save as profile" is Phase 5. Loads the result by id from P2-02. Deletes `ResultsView`.

---

### P2-10 Phase 2 exit: walkthroughs and legacy cleanup

**Status:** Blocked by P2-06 … P2-09 · **Size:** small to medium.

**What we know (the phase's done-when, ROADMAP):** concept walkthroughs A, C and E work with pad, keyboard and mouse alone, with 1, 2 and 4 mics, and a fake-mic e2e test sings a song and checks the score. Cleanup that falls due here: remove the four core-loop routes from `LegacyScreenRouter` (only `settings` → `ConsoleSettingsDeck` stays until Phase 4), delete `aura_players` from `localStorage` and the `AGENTS.md` allow-list if no legacy screen reads it any more, retire `hooks/useGameInput.ts` if nothing uses it, delete the superseded `docs/screens/{song_select,search,whos_singing,singing}.md`, update `AGENTS.md` §7 and the phase status lines.

---

## Owner and human work

### D-01 Mic ring colors in the reference design system

**Owner:** product owner / design · **Blocks:** P2-05. About 12 named colors matching common physical mic rings, clearly apart from lime, gold and warning amber, checked for contrast on the After Hours surfaces and for colour-blind distinguishability where possible (S1.0).

### S-01 `library.md` spec

**Owner:** product owner (an agent may prepare a draft) · **Blocks:** P2-06. Must settle the items listed in [SPECS.md](SPECS.md) S1.1, plus its design-system component list and the Rust data it needs.

### S-02 `get_ready.md` spec

**Owner:** product owner · **Blocks:** P2-07. Must settle layout for 1, 2 and 3+ parts, mic slot anatomy, "sing to add a mic" rules (threshold, which mic wins, timeout), singer picker contents, difficulty and key controls (incl. how *Preview in this key* behaves with P2-03's live retune), default restoration, missing-mic notice, Start rules.

### S-03 `singing.md` spec

**Owner:** product owner · **Blocks:** P2-08. Must settle lane and lyric layout for 1 / 2 / 3+ parts and 1 / 4 / 8 mics, score bar, skip intro, pause menu, auto-pause copy, and what the highway draws from Rust events (the event shape from P2-01/P2-02 is the input here, so writing it after P2-01 lands is easiest). Also whether combo and line-rating rules change from today's.

### S-04 `results.md` spec

**Owner:** product owner · **Blocks:** P2-09. Must settle card layout for 1–8 slots, duets, personal best rules and highlight, "add a name" flow, actions.

### M-01 Carried-over audio engine measurements

**Owner:** a human with the hardware · **Blocks:** nothing. From the Phase 1 review: measure clock drift over 60 s of song position against wall time, switch the macOS output device mid-song, and measure UI sound latency from key press to audible sound (needs an audio loopback). Record in [PHASE_2.md](PHASE_2.md) Findings. Best done alongside P2-03.

---

## Changelog

- **2026-11-03:** backlog created from ROADMAP Phase 2, PHASE_2.md, SPECS.md and a code survey. 2.4 split into P2-04 (ready) and P2-05 (palette, waits for design). Added P2-10 for the phase exit and M-01 for the open Phase 1 measurements.
