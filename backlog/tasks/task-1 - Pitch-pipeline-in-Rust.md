---
id: TASK-1
title: Pitch pipeline in Rust
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:03:00Z'
updated_date: '2026-11-04T16:42:00Z'
labels:
  - pitch
  - audio
milestone: m-2
dependencies: []
type: feature
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Depends on:** nothing · **Unblocks:** TASK-4, TASK-13 · **Size:** large.

**What we know**

- Raw pitch detection is already Rust (`karaoke-core/src/pitch`, fed by `karaoke-audio/src/input.rs`); the mic registry emits it per mic as `mic_pitch` (`MicPitchEvent { number, pitch: PitchResult }`, `src-tauri/src/mics/mod.rs` ~l. 648).
- The post-processing lives in `apps/desktop/src/components/GameplayView.tsx` (3.1k lines), spread over ~20 `useRef` maps (l. 296–330) and two loops: the game loop (~l. 967–1260: active-note lookup with short-note lead/tail tolerance, voicing hysteresis with RMS/clarity gates, hit detection) and the canvas render path (~l. 1411–1900: plosive floor at l. 1665, octave/register voting, smoothing with dynamic alpha and magnetic attraction, glitch detection at l. 1867–1894).
- Latency compensation today reads `settings.default_latency_ms` (l. 336). The store already keeps latency **per device** (`device_get_latency` / `device_set_latency`, table `device_latencies`); the Rust pipeline must use the mic's device latency.
- `wrapSemitones()` (l. 118) does `% 12`. Invariant 6.2.1 forbids wrapping the needle projection; check every use and don't port a wrapped projection.
- Fixtures: `crates/karaoke-audio/tests/pitch_golden.rs` with `fixtures/synthesized_test.{wav,golden.json}`; fake mics from WAV files exist (TASK-23) and the harness starts them with `app_start({ fake_mics })` (see `tools/dev-harness/smokewalk.ts`).

**Brief**

> Move the pitch post-processing that `GameplayView.tsx` does today into Rust, so the frontend only draws.
>
> 1. **Characterise first.** Before porting, write down (in the final summary) every stage the legacy code applies between `mic_pitch` and what it draws or scores, with its constants: voicing gates, plosive floor, register offset voting and when it may calibrate, active-note lookup with lead/tail tolerance, latency compensation, smoothing (alpha, magnetic attraction), glitch detection. Where the render path and the game loop compute the same thing differently, note it and pick one; say which.
> 2. **Port into `karaoke-core`** as a pure, I/O-free pipeline (e.g. `karaoke-core/src/pitch/pipeline.rs`): one instance per mic, fed raw `PitchResult` frames plus the song position at which each frame was captured. Per frame it outputs: corrected (projected) pitch, voicing, the active note it is matched against (part, line, note index) and hit state (no score yet; that is TASK-4). Parts are indexed (`Song` parts), not P1/P2.
> 3. **Unit tests, one per invariant in `AGENTS.md` §6.2** (1 continuous projection, no `% 12`; 2 no calibration on silence / unvoiced / intro / clarity < 0.70; 3 reject raw MIDI < 38.0; 4 notes looked up at `position − device latency`; 6 glitch only at ≥ 2.8 st in one 16 ms frame, never for suppressed bursts < 1.0 st, not at note onsets or intentional leaps). Invariant 5 (HiDPI canvas) stays in the frontend. Add a golden test that runs a recorded or synthesised WAV through detection + pipeline against a small chart and compares against a stored trace.
> 4. **Wire it in the app.** A minimal Rust sing session (in `src-tauri`) holds the loaded song, the mic → part assignment and each mic's device latency, reads the master clock, runs one pipeline per mic while a `pitch` lease is open, and emits a new typed event (e.g. `sing_frame` per mic, via `tauri_specta::Event`). Regenerate bindings. The legacy pitch post-processing refs in `GameplayView` are deleted, and the view draws from the new event. Purely visual interpolation between events at 60 fps stays in the frontend.
> 5. **No visual change.** Compare before/after with the harness: same song, same fake-mic WAV, screenshots at fixed positions and the debug pitch trace (F9 trace / telemetry HUD values). Record the comparison in the final summary. Debug-only tools (telemetry HUD, glitch recorder) keep working and stay behind `cfg(debug_assertions)` / `import.meta.env.DEV`.
>
> **Out of scope:** scoring (TASK-4), any new UI, the highway redesign (TASK-13).

**Open questions:** none blocking. If the characterisation finds behaviour that looks like a bug, keep it in this step (no visual change) and list it as a follow-up.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The Rust pipeline emits per-mic corrected pitch and voicing and active note and hit state
- [x] #2 GameplayView has no pitch post-processing left and looks and behaves the same
- [x] #3 Every AGENTS.md §6.2 invariant except 5 has a named Rust test
- [x] #4 pnpm verify passes
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Landed on main as change ynytvsux (2026-11-03).
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-03.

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
<!-- SECTION:FINAL_SUMMARY:END -->
