---
id: TASK-1
title: 'P2-01: Pitch pipeline to Rust'
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:03:00Z'
labels:
  - phase-2
dependencies: []
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Roadmap:** 2.1

Landed in 2.1 (2026-11-03) · **Depends on:** nothing · **Unblocks:** P2-02, P2-08 · **Size:** large.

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
<!-- SECTION:DESCRIPTION:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Landed on main as 734bb5ae (2026-11-03). Findings: PHASE_2.md, 2.1.
<!-- SECTION:NOTES:END -->
