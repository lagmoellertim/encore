---
id: TASK-23
title: Fake mic input and the pitch golden test
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - tooling
  - pitch
milestone: m-0
dependencies:
  - TASK-22
type: feature
ordinal: 7000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Reproducible pitch input, so the audio cuts that follow can be checked without anyone singing.

| Change | Detail |
| --- | --- |
| Extract the per-chunk processing | Move the work done inside the CPAL input callback in `karaoke-audio/src/input.rs` (channel pick, gain + soft limit, pitch detection, event emission, debug capture) into a `MicProcessor` that takes sample chunks. The CPAL callback just calls it. No behaviour change. |
| Fake input source | Debug builds: `AURA_FAKE_MICS=path1.wav,path2.wav` adds input devices `Fake mic 1 (path1.wav)`, …; a thread reads each WAV at real-time pace (10 ms chunks) and loops it, feeding a `MicProcessor`. The harness passes `fake_mics` through this variable. |
| Fixtures | `crates/karaoke-audio/tests/fixtures/`: a synthesised fixture (pure tones, a slow glide over two octaves, vibrato, silence and noise gaps, a low "breath" burst below 75 Hz). Optional: one short real voice clip recorded with F9 by the team. |
| Golden test | `cargo test -p karaoke-audio pitch_golden`: runs each fixture through `MicProcessor` and compares the pitch output frame by frame with a stored JSON (tolerance ±0.05 semitones, same voiced/unvoiced decision). `UPDATE_GOLDEN=1` rewrites the baselines. |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 the golden test passes and is stable across 10 runs, and the smoke walk works with a fake mic instead of `inject_pitch`.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Extracted `MicProcessor` in `crates/karaoke-audio/src/input.rs` cleanly separating chunk-level signal processing (gain boost, soft limiting, AEC, live monitor hub dispatch, debug capture, sample accumulation, and MPM pitch detection) from CPAL device I/O. CPAL callback now delegates to `MicProcessor` with no behavior change.
- Implemented `read_audio_file` in `crates/karaoke-audio/src/input.rs` using `symphonia` to decode audio files into 32-bit float PCM buffers.
- Implemented `FakeMicSpec`, `get_fake_mic_specs()`, and `start_fake_mic_pitch_tracking` in `crates/karaoke-audio/src/input.rs`. When `AURA_FAKE_MICS` is set (e.g. `path1.wav,path2.wav`), virtual devices `Fake mic 1 (path1.wav)`, etc. are added to `list_input_devices()` and dynamically handled by background threads streaming audio in 10 ms real-time chunks to `MicProcessor`.
- Created comprehensive synthesized audio fixture in `crates/karaoke-audio/tests/fixtures/synthesized_test.wav` covering silence/noise gaps, pure tones A4 and C4, 2-octave continuous frequency glide C3–C5, vibrato around A3, and a 50 Hz plosive breath pop below the 75 Hz threshold.
- Implemented `pitch_golden` test in `crates/karaoke-audio/tests/pitch_golden.rs` comparing frame-by-frame pitch results against `synthesized_test.golden.json` (700 frames, ±0.05 semitones tolerance and matching voiced/unvoiced decisions). Confirmed bit-identical output across 10 consecutive runs.
- Updated smoke walk in `tools/dev-harness/smokewalk.ts` to use the fake mic fixture; confirmed fake mic detection via `audioDevices()` and live streaming during gameplay with 0 errors.
- `./scripts/verify.sh` PASSED across all 4 stages.
<!-- SECTION:FINAL_SUMMARY:END -->
