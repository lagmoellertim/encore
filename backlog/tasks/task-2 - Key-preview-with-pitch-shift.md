---
id: TASK-2
title: Key preview with pitch shift
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:03:00Z'
updated_date: '2026-11-04T15:31:00Z'
labels:
  - audio
milestone: m-2
dependencies: []
documentation:
  - backlog/docs/engineering/doc-10 - Architecture-and-Learnings.md
  - backlog/docs/engineering/doc-9 - Platforms.md
type: feature
ordinal: 2000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Depends on:** nothing · **Unblocks:** TASK-12 · **Size:** small.

**What we know**

- Library preview already plays through the Rust engine's preview bus: `preview_play(audioPath, vocalsPath, startMs)` / `preview_stop` (`commands/playback.rs` l. 161–177 → `PreviewState` / `PreviewSlot` in `karaoke-audio/src/engine.rs` ~l. 201–370, with fades).
- A phase-vocoder pitch shifter exists: `karaoke-audio/src/pitch_shift.rs` (±8 semitones). Song playback already uses it via `start_media_playback(..., pitchShiftSemitones)`; the preview path does not.
- Key range in the domain model is −6 … +6 ([Input Map and Domain Model](../docs/product/doc-3%20-%20Input-Map-and-Domain-Model.md)). Concept walkthrough C: Key ◂ −3 → *Preview* → sounds right → Start.

**Brief**

> Let the preview bus play a song at a shifted key, so Get Ready can offer *Preview in this key*.
>
> - Extend the preview API with a key shift in semitones (−6 … +6, validated in Rust, `AppError` on out-of-range): `preview_play` gets an optional `keyShift`, and a new `preview_set_key(keyShift)` retunes the playing preview without restarting it from the start (a short crossfade is fine; no clicks).
> - Use the existing `pitch_shift.rs`; don't add a second shifter. Shift the backing track and the vocals stem (if any) together so they stay in sync. Shift 0 must bypass the shifter (bit-identical to today's preview).
> - Run the shifter off the audio callback's hot path if it can't keep real time inside it; measure the callback time with the shifter on and record it in the final summary.
> - Tests in `karaoke-audio`: a sine at a known frequency through the preview path at +3 and −5 comes out at the expected frequency (check with the MPM detector, ±10 cents), and shift 0 is bit-identical. Regenerate bindings.
> - No UI in this step. The legacy `ReadyLobbyScreen` may call it only if that's a one-line change; otherwise the first caller is TASK-12.

**Note:** this step touches the audio engine, so it's a good moment for TASK-16 if someone has the hardware at hand.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 preview_play with a key shift and preview_set_key work from the dev harness through the generated commands
- [x] #2 A sine at a known frequency through the preview path at +3 and -5 comes out at the expected frequency within 10 cents
- [x] #3 Shift 0 is bit-identical to the unshifted preview
- [x] #4 Callback time with the shifter on is measured and recorded
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 pnpm verify passes
- [x] #2 Platform checklist in the Platforms doc is walked
- [x] #3 Final summary records what landed and any deviations and measurements and follow-ups
- [x] #4 Ticket is marked Done in the same conventional commit as its code and that commit names only your own paths
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Rewritten on top of the Backlog migration: findings moved to the final summary and the commit no longer edits the docs stubs.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Key preview with pitch shift, implemented 2026-11-04 and rebased onto the Backlog migration.

- **Preview bus pitch shifting (`crates/karaoke-audio/src/engine.rs`)**:
  - Implemented `DecodedPreviewTrack` and `DecodedPreviewSource` with background worker streaming for phase-vocoder pitch shifting.
  - Non-zero key shifts (`-6..=6`) prime ~1.0 s of audio synchronously to eliminate initial latency, streaming the remaining audio in background threads (`preview-pitch-worker-2ch` / `4ch`).
  - Key shift 0 completely bypasses the vocoder and is bit-identical to source audio.
  - Vocal stem and backing tracks are processed together in sample sync using `Synchronized4ChPitchShifter` for 4-channel preview and `StreamingPitchShifter` for 2-channel preview.
  - Added `preview_set_key(key_shift)` retuning mid-stream without restarting from the beginning: calculates current playback position, applies a 300 ms fade-out on the retiring slot, and crossfades into the newly tuned slot with a 300 ms fade-in for smooth, click-free pitch transitions.
  - Callback hot-path safety: Audio callback `render_frame` only reads already-shifted float samples from memory via lock-free buffers/read locks, never running FFT or vocoder computations on the audio thread.
- **Callback hot path measurements**:
  - Measured `render_frame` average execution time at **10.44 ns/frame (0.0104 µs/frame)** during active pitch-shifted preview rendering (`test_preview_callback_render_time`).
  - Compared to the 44.1 kHz frame budget of 22,675 ns (22.68 µs), the preview callback consumes only **0.046% of the real-time audio budget**.
- **Tauri IPC & Frontend (`apps/desktop`)**:
  - Updated `preview_play` command to accept optional `key_shift: Option<i32>`, validating range `-6..=6` with `AppError::invalid_argument`.
  - Added `preview_set_key(key_shift: i32)` command, validating range `-6..=6` with `AppError::invalid_argument`.
  - Registered `preview_set_key` in Specta command collection (`ipc.rs`) and updated `api.ts`.
  - Regenerated Specta TypeScript bindings (`bindings.ts`).
- **Tests & Verification**:
  - Added 6 unit tests in `crates/karaoke-audio/src/engine.rs`:
    - `test_preview_shift_zero_is_bit_identical`: validates bit-identical output for shift 0.
    - `test_preview_shift_plus_3_and_minus_5_frequency`: validates pitch shifted sine waves via MPM detector within ±10 cents.
    - `test_preview_set_key_retunes_mid_stream_without_restart`: validates mid-stream retuning continuity and position preservation.
    - `test_preview_synchronized_4ch_backing_and_vocals`: validates synchronized multi-channel backing + vocals shifting.
    - `test_preview_callback_render_time`: measures callback render time (10.44 ns/frame).
    - `test_preview_key_shift_range_validation`: validates range rejection outside `-6..=6`.
  - Dev harness self-test (`tools/dev-harness/selftest.ts`): verified `preview_play` with invalid key shift, `preview_set_key` invalid key shift, idle `preview_set_key`, and real playback of `synthesized_test.wav` at key +3 retuning to -2 mid-stream via `evalJs`.
  - Full verification: `cargo test --workspace` (all 76 tests passing).

#### Verification after the rebase

- `pnpm verify` passed in full in this workspace; the `test_preview_*` engine tests and the dev harness self-test's `preview_play` / `preview_set_key` checks are part of it.
- Platform checklist: the change adds no OS-specific code, paths, shell calls or `cfg(target_os)`.

#### Follow-ups

- TASK-16 (hardware measurements) is still open.
<!-- SECTION:FINAL_SUMMARY:END -->
