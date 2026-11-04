---
id: TASK-2
title: 'P2-03: Key preview with pitch shift'
status: In Progress
assignee:
  - agent
created_date: '2026-11-04T14:03:00Z'
labels:
  - phase-2
dependencies: []
ordinal: 2000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Roadmap:** 2.3

**Depends on:** nothing · **Unblocks:** P2-07 · **Size:** small.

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

**Note:** this step touches the audio engine, so it's a good moment for M-01 if someone has the hardware at hand.
<!-- SECTION:DESCRIPTION:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Implemented in commit a8847d49 (workspace p2-03), not on main yet. Mark Done when it lands.
<!-- SECTION:NOTES:END -->
