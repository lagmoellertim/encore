---
id: TASK-35
title: All audio through the Rust engine
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - audio
milestone: m-0
dependencies:
  - TASK-32
  - TASK-33
  - TASK-34
type: enhancement
ordinal: 19000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Rule from now on:** every sound the app makes goes through the Rust audio engine. The webview never plays audio itself: no `<audio>`, no `new Audio()`, no Web Audio, no unmuted `<video>`. Effects, gains, muting, output device and timing then live in one place.

Today two things bypass Rust:

| Path | Where | What it does |
| --- | --- | --- |
| Library preview | `hooks/useAudioPreview.ts` | Two `HTMLAudioElement`s (backing + vocals) with a JS volume fade. Since TASK-24 it asks `get_runtime_flags` whether to stay silent. |
| UI sound effects | `audio/gameAudio.ts` (`gameSound`) | Web Audio oscillators for navigate / confirm / cancel / tab switch / toggle / start, called ~70 times from legacy screens and `useGameInput`; volume and mute in `localStorage`. |

Video is already fine: `VideoCanvas` draws frames from the Rust video stream and has no audio of its own.

**Changes**

| Area | Change |
| --- | --- |
| One output stream | A persistent `AudioEngine` in `karaoke-audio` owns **the** CPAL output stream for the app's lifetime. Today `MediaPlaybackManager::new_full` opens its own output stream per song. The engine mixes **sources** into buses: `music` (the song session), `preview`, `sfx`. Each bus has a gain, then the master gain (TASK-24's mute moves here), then the limiter. |
| Song playback | The song session becomes a source in the engine instead of owning a stream. The master clock still counts the frames rendered for that source, so timing semantics don't change. |
| Output device | The engine follows the system default output, reopening the stream when it changes (e.g. a TV on HDMI comes on), or uses a chosen device (setting later in Phase 4). Sources and clock survive the reopen. |
| Preview | `preview_play { audio_path, vocals_path?, start_ms }`, `preview_stop()`. 300 ms crossfade between consecutive previews, 1 s fade-in, streamed decoding. `useAudioPreview` keeps its debounce and becomes a thin wrapper; its `HTMLAudioElement`s, JS fade code and the `get_runtime_flags` mute check go. |
| UI sounds | `ui_sound(kind)` with `kind` ∈ `navigate`, `confirm`, `cancel`, `tab`, `toggle`, `start`, played on the `sfx` bus with polyphony capped at 4. `gameSound` keeps its method names and calls the command, so no legacy screen changes. `ui_sound_config(volume, muted)` is sent from the stored values on startup; those values move into Rust settings in Phase 1 (TASK-40). |
| UI sound files | **Real audio files, not synthesised at runtime.** <ul><li>**Default sounds:** `crates/karaoke-audio/assets/ui-sounds/<kind>.wav` (48 kHz, 16-bit, mono or stereo, < 1 s each), embedded in the binary with `include_bytes!` so the app never lacks them.</li><li>**Override:** a file with the same name in `<app data dir>/ui-sounds/` replaces the default. WAV, FLAC and OGG are accepted (decoded with the existing Symphonia setup).</li><li>**Loading:** every sound is decoded once at startup and resampled to the output rate into memory buffers, so playback is a plain buffer copy. A missing or unreadable override logs a warning and falls back to the default.</li><li>**First defaults:** rendered once from today's oscillator sounds in `gameAudio.ts` by a small script (`tools/render-ui-sounds`), so they sound the same; replace them with designed sounds whenever available.</li><li>**Picking a sound pack** in Settings comes later (Phase 4).</li></ul> |
| Guard | `verify.sh` fails if `apps/desktop/src` contains `new Audio(`, `AudioContext`, `<audio` or a `<video` element without `muted`. |
| Harness | `app_state` reports the engine: active sources, bus gains, master gain, output device. |

- The guard passes.
- Muted mode silences the preview and UI sounds without any frontend check.
- Dropping a `confirm.wav` into `<app data dir>/ui-sounds/` changes the confirm sound after a restart; deleting it brings back the default.
- Preview → song → results → preview works without audible gaps or clicks.
- Song position vs wall time over 60 s is unchanged compared with before (the smoke walk measures it).
- Switching the macOS output device during a song keeps it playing.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 - The guard passes.
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-02.

- Built persistent `AudioEngine` in `crates/karaoke-audio/src/engine.rs` owning a single, persistent CPAL output stream for the application lifetime.
- Implemented three mixer buses with independent gains, master gain, and DSP limiter:
  - `music`: song playback session (`SongSession`) rendered through linear interpolation resampling with active clock counting rendered frames.
  - `preview`: streaming preview playback with 1-second smooth fade-in and 300 ms crossfade between consecutive song tracks.
  - `sfx`: UI sound effect voices with polyphony strictly capped at 4 simultaneous voices.
  - Master bus: applies master gain (starts at 0.0 when muted via `AURA_MUTE=1` / `--mute` / `--no-audio`) and continuous C^1 `soft_clip` limiter. When muted, output buffers contain strictly zero samples while playback clock continues advancing.
- Integrated `SongSession` into `MediaPlaybackManager`: song playback attaches to the persistent audio engine rather than opening independent CPAL streams. Timing semantics, video synchronization, and hardware clock are preserved with zero drift.
- Implemented output device following and auto-reopening in `AudioEngine`: background monitor loop detects system default output changes and stream errors, recreating the CPAL output stream on the new device while the song session, clock, and playback state survive seamlessly.
- Pre-rendered default UI sound WAV files (48 kHz, 16-bit stereo PCM) in `crates/karaoke-audio/assets/ui-sounds/*.wav` via `tools/render-ui-sounds/render.ts` and embedded them into the binary via `include_bytes!`. Added runtime override support checking `<app data dir>/ui-sounds/<kind>.<ext>` (`wav`, `flac`, `ogg`) with automatic fallback to embedded defaults if unreadable or missing.
- Added Tauri commands `preview_play`, `preview_stop`, `ui_sound`, and `ui_sound_config`, registering them in `apps/desktop/src-tauri/src/lib.rs` and exposing them through `apps/desktop/src/services/api.ts`.
- Migrated frontend away from webview audio APIs:
  - Rewrote `apps/desktop/src/audio/gameAudio.ts` to dispatch `ui_sound` and `ui_sound_config` to Rust, preserving the identical method API for all UI screens while completely removing `AudioContext` and Web Audio oscillators.
  - Simplified `apps/desktop/src/hooks/useAudioPreview.ts` to a thin debounce wrapper calling `previewPlay` and `previewStop`, completely removing `new Audio()`, `HTMLAudioElement`, manual intervals, and frontend mute checks.
- Extended `scripts/verify.ts` with `checkAudioEngineGuard()`, enforcing that `apps/desktop/src` contains zero instances of `new Audio(`, `AudioContext`, `<audio`, or unmuted `<video`.
- Updated `debug_state` in Tauri backend and dev harness `app_state` to report active audio engine state: `active_sources`, `bus_gains`, `master_gain`, and `output_device`.
- All verification checks passed: `pnpm verify` (Rust workspace tests: 30 passed, frontend build + audio engine guard + bundle leak checks, dev harness self-test, native desktop UI test), `pnpm check-release`, and `pnpm harness:smokewalk`.
<!-- SECTION:FINAL_SUMMARY:END -->
