---
id: TASK-24
title: Truly silent muted mode
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - audio
milestone: m-0
dependencies:
  - TASK-23
type: bug
ordinal: 8000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Today `AURA_MUTE=1` only zeroes guide vocals and mic monitoring; **the backing track still plays.**

- Add a master output gain to the playback engine; muted mode sets it to 0. Clock, decoding and position are unaffected.
- Library preview (`useAudioPreview`, HTML audio) also stays silent in muted mode: the frontend reads a `muted` flag from a new `get_runtime_flags` command.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 a muted song produces only zero samples at the output, and the playback position still advances.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Added `master_gain: Arc<AtomicU32>` to `AudioPlaybackEngine` and `MediaPlaybackManager` in `crates/karaoke-audio/src/playback.rs`, with `set_master_gain(&self, gain: f32)` and `master_gain(&self) -> f32`. Defaults to 0.0 when `AURA_MUTE=1` / `--mute` / `--no-audio` is detected, or 1.0 otherwise.
- Extracted pure frame rendering into `AudioPlaybackEngine::render_output_samples(...)`, multiplying all output channels (backing music, guide vocals, and live mic monitor voice) by `master_gain`. When muted, output buffers contain strictly zero samples while hardware clock / position counter (`current_frame`) advances unhindered.
- Added `master_volume` to `PlaybackState`.
- Implemented unit test `test_muted_playback_produces_zero_samples_while_position_advances` in `crates/karaoke-audio/src/playback.rs` proving that muted playback yields only zero samples while advancing position.
- Added `get_runtime_flags` and `set_media_master_volume` commands to `apps/desktop/src-tauri/src/lib.rs`.
- Exposed `RuntimeFlags`, `getRuntimeFlags()`, and `setMediaMasterVolume()` in `apps/desktop/src/services/api.ts` and `apps/desktop/src/types.ts`.
- Updated `apps/desktop/src/hooks/useAudioPreview.ts` to check `getRuntimeFlags()` and completely suppress HTML audio element playback when `muted: true`.
- Updated dev harness `smokewalk.ts` to verify `get_runtime_flags` returns `muted: true`, `playback_state.master_volume === 0`, and playback position advances past 3000 ms.
- `./scripts/verify.sh` PASSED across all 4 stages.
<!-- SECTION:FINAL_SUMMARY:END -->
