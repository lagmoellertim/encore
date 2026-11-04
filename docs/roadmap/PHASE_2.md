# Phase 2 — The core loop

> **Superseded by Backlog.md (see `AGENTS.md` §11), 2026-11-04. Don't read or update this file.** The plan is now the Phase 2 milestone and its tickets; findings are in the tickets' final summaries. It stays only so the unmerged TASK-2 and TASK-3 commits, which edit it, still apply; TASK-81 removes it.

> **Status:** not planned in detail yet · 2026-11-02 · Part of [../ROADMAP.md](../ROADMAP.md) (step list there). Spec work: [SPECS.md](SPECS.md).
> This file holds the parts of Phase 2 that are already worked out, starting with the header frame and design-system components moved here from Phase 1.
> Tickets, readiness and dependencies: `backlog/` (Backlog.md, see `AGENTS.md` §3).

## Rules

**Findings for every step.** When a step lands, the same commit adds an entry at the bottom of this file under *Findings*: `### <step> <title> (<date>)` with what was done, anything that deviates from the plan, measurements, and follow-ups for later steps. A step without its entry isn't done.

### Components come with their screen

Each screen step (2.5 Library, 2.6 Get Ready, 2.7 Sing, 2.8 Results) starts by adding the design-system components its **approved** spec lists: typed, in the gallery with their states, `focused` prop, tokens only, sizes per the guidelines. A screen step waits only for its own spec, never for the others. The lists below are the expectation from the concept and the current kit; the specs' component lists are final.

---

## 2.4 Header frame and shared components

> **Spec:** [`shell.md`](../screens/shell.md), approved 2026-11-02. Needs Phase 1's mic registry (1.5), focus manager (1.10) and shell (1.11).

**Header frame** (per `shell.md`): full header with `TabBar` on Library / Get songs / Settings, reduced header on Get Ready / Results, none on Sing; mic strip from `mics_list` / `mics_changed` / `mic_levels`; download badge and session chip hidden until Phases 3 and 5; `HintBar` content per route. Fills the slots left empty in 1.11. Legacy screens keep rendering full-window until their replacement lands.

| Component | Note |
| --- | --- |
| `Overlay` | Modal container with scrim, focus scope and B/Esc close (generalises `Menu`). |
| `Toast` | Non-blocking, bottom-right, 4 s; suppressed during Sing. |
| `MicStrip` | One dot per configured mic: connected / missing, plus a live level on listening screens; replaces the avatar stack in `PartyStatus`. |
| `Screen` | A `tabs` slot for the full header and a reduced variant (back + song title). |
| Mic palette | The `mic-1…8` tokens become ~12 named ring colors ([SPECS.md](SPECS.md) S1.0), taken from the reference design system once they are designed there; `micColor` takes the mic's palette key instead of its number. |
| `SideNav` | No longer takes LB/RB (they always switch tabs, `shell.md`). |
| Copy updates | `KeyButton` wide keys drop the "Y = Space" glyph; `PlayerChip` "Sang N× tonight" → "this session"; `MicCard` Part toggle naming A/B/…; remove "next in line" wording. |

**Done when:** the header frame matches `shell.md` on every route, and each component above is in the gallery and passes the guidelines' Definition of Done items that apply to components.

## Components expected per screen step

**2.5 Library** (`library.md`):

| Component | Note |
| --- | --- |
| `CoverGrid` | Virtualised grid of `SongTile`, row-by-row `translate3d` scrolling, integrates with `FocusRegion`. |
| `ShelfList` | Vertical shelf list with counts (may be a `SideNav` variant). |
| `SongDetailStrip` | Metadata, flags, best score + holder, `PreviewIndicator`. |
| `OnScreenKeyboard` | Alphabetical grid (9 columns, from `KeyButton`), not QWERTY: fewer moves with a D-pad and no typing skill needed. Rows: letters, digits, then Space / Delete / accents & symbols page / Done. Pad shortcuts: X = Delete, LB/RB move the text cursor; Y and Menu keep their global meaning (S1.0). Sits beside the live results, so Right (or Done) moves from the keyboard into them; Back closes search. A suggestions row above it (top matching titles/artists). Hidden whenever the last input is the keyboard or mouse. |
| `ScanProgress` | Thin line under the header with text. |

**2.6 Get Ready** (`get_ready.md`):

| Component | Note |
| --- | --- |
| `MicSlot` | `MicTag` + singer name + difficulty `Segmented` + `MicLevel`; empty "+ Add a mic" variant. Likely evolves `MicCard`. |
| `Stepper` | Signed numeric ‹ −2 › with a secondary label ("original: C major"); `Slider` and `Picker` don't fit. |
| `SingerPicker` | List with sections (This session · All profiles · New guest · Anonymous); profiles section empty until Phase 5. |

**2.8 Results** (`results.md`):

| Component | Note |
| --- | --- |
| `ResultCard` | Rank, singer, difficulty badge, score, rating word, stats, personal-best highlight. |

**2.7 Sing** (`singing.md`): `ScoreCard`, `PitchLane`, `LyricLine` and `Menu` exist; the spec says what changes.

---

## Findings

### 2.1 Pitch pipeline to Rust (2026-11-03)

- **Pure Rust pitch post-processing pipeline (`crates/karaoke-core/src/pitch/pipeline.rs`)**:
  - Implemented `PitchPipeline`, `PipelineConfig`, `ActiveNoteRef`, `GlitchInfo`, and `ProcessedPitchFrame`.
  - Ported all pitch post-processing logic and constants from `GameplayView.tsx` into a pure, I/O-free stateful pipeline:
    - **Invariant 1 (Continuous linear pitch projection)**: `targetPitch = filteredMidi - effectiveOffset`; continuous pitch in micro-cents; no `% 12` wrapping.
    - **Invariant 2 (Dominant register voting & octave lock)**: Calibrates and locks `effectiveOffset = 12 * ((filteredMidi - notePitch) / 12).round()` only when actively voicing during an active note and clarity >= 0.70. Adaptive release occurs if singer was locked on consonant noise (> 4.5 st) and voice stabilizes on pitch (<= 2.0 st). Note gaps and intro never calibrate.
    - **Invariant 3 (Plosive breath floor)**: Rejects sub-bass plosives and desk bumps (`rawMidi < 38.0`, ~75 Hz, D#2), holding the previous stable pitch.
    - **Invariant 4 (Hardware delay compensation)**: Evaluates active notes and timing at `micLocalMs = songMs - micLatencyMs`.
    - **Invariant 6 (Flight recorder integrity)**: Emits glitch warning when visual display needle moves >= 2.8 st in a single 16 ms frame, filtering out note onset windows ([-40, 200] ms), intentional vocal leaps (clarity >= 0.70, hop >= 1.8 st in matching direction), and trailing note gap noise.
    - **Consonant spike rejection & harmonic fold**: Rejects jumps >= 5.5 st with clarity < 0.75; checks harmonic shifts (12.0, 19.02, 24.0, 27.86, 31.02 st ±1.8 st) and folds overtone jumps.
    - **3-point rolling median filter**: Smooths single-frame mic pops and glitches, resetting on silent phrase onsets and intentional melodic leaps (jump >= 2.5 st with clarity >= 0.85).
    - **Continuous fluid smoothing**: Hermite smoothstep dynamic alpha (0.30 subtle to 0.85 intentional leap) with adaptive slew rate limiter (2.5 st/frame subtle, up to 6.0 st/frame on leaps > 1.8 st).
    - **Zero-delay Hermite snap-to**: Absorbs natural human vibrato onto capsule centerline (|dist| <= 0.40 st) and smoothly blends to true pitch (|dist| < 1.20 st) with zero phase delay.
  - Added unit tests in `crates/karaoke-core` for all 5 invariants and golden trace test (`test_invariant_1_continuous_linear_projection_no_percent_12`, `test_invariant_2_no_calibration_on_silence_or_unvoiced_or_intro_or_low_clarity`, `test_invariant_3_plosive_floor_rejects_under_38_midi`, `test_invariant_4_hardware_delay_compensation_latency`, `test_invariant_6_glitch_flight_recorder_integrity`, `test_pitch_pipeline_golden_trace`). All 16 tests passing.

- **Audio Engine position query & Golden Trace (`crates/karaoke-audio`)**:
  - Added `pub fn song_position_ms(&self) -> Option<f64>` on `AudioEngine` querying current playback clock position.
  - Created end-to-end golden test in `crates/karaoke-audio/tests/pipeline_golden.rs` reading chart and synthesized audio fixture, feeding frames through `PitchPipeline`, and validating against stored trace `fixtures/pipeline_golden.json`.

- **Tauri sing session & IPC (`apps/desktop/src-tauri`)**:
  - Implemented `SingSession`, `SingSlotConfig`, and `SingFrameEvent` in `singing.rs`.
  - Implemented typed Tauri commands `sing_session_start(song, slots)` and `sing_session_stop()`.
  - Wired pitch callback in `MicRegistry`: when a sing session is active, live pitch results from `AudioEngine` are dispatched to the slot's `PitchPipeline` and emitted as typed `sing_frame` events with `ProcessedPitchFrame`.
  - Added `get_mic_latency` to `MicRegistry` to automatically configure each pipeline with the calibrated device latency from SQLite store (falling back to 45.0 ms).
  - Regenerated Specta bindings (`apps/desktop/src/ipc/bindings.ts`).

- **Frontend drawing refactor (`apps/desktop/src/components/GameplayView.tsx`)**:
  - Replaced ~300 lines of duplicate client-side pitch DSP and post-processing with consumer of `sing_frame` events.
  - Lifecycle: `singSessionStart(rawSong, slots)` invoked on match start; `singSessionStop()` on teardown.
  - Canvas drawing logic (teardrop pointer, laser beams, neon capsule fill, particle celebration) left 100% visually identical, drawing directly from `frame.display_pitch`, `frame.raw_midi`, and `frame.is_hit`.
  - In-game telemetry HUD (D key) and F9 debug voice recorder updated to display live values from Rust frame.

- **Verification**:
  - `pnpm --filter aura-desktop build`: Passed with 0 errors.
  - `cargo test --workspace`: All 74 tests passed (15 in aura-karaoke, 17 in karaoke-audio, 16 in karaoke-core, 22 in karaoke-store, plus device identity, pipeline golden, pitch golden, and library perf tests).
  - `pnpm harness:smokewalk`: E2E smokewalk passed cleanly with fake mic pitch tracking, lobby transitions, gameplay rendering, pausing, and clean lease release.

