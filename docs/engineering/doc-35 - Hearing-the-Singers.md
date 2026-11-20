---
id: doc-35
title: Hearing the Singers
type: specification
created_date: '2026-11-16T12:00:00Z'
updated_date: '2026-11-20T12:00:00Z'
tags:
  - audio
  - approved
---
# Hearing the singers through the speakers: engine design

> **Status:** approved 2026-11-16 by the product owner · Decision bd-yrh · Epic bd-p2.36. The UI is decided in [Hear the Singers Spec](../screens/doc-34%20-%20Hear-the-Singers-Spec.md) (doc-34, approved 2026-11-16), which changed sections 7–9 and the order of work below. There is no measurement spike (product owner, 2026-11-19): every part adapts to the setup it finds, the defaults are chosen to cover a wide range of setups, and they are checked against a grid of simulated rooms (see "Room grid"). A listening test on the party setup comes at the end, as a normal check. **Revised 2026-11-20 (product owner): no echo canceller.** The one built in bd-p2.36.9 couldn't settle in a real closed loop (16 filter resets in 30 s on the first listening test: digital noise, clipping, a choppy voice). Bleed in the voice send is left as it is, as on any karaoke machine, and the pitch path counts only near voice instead (component 4).

## Context

Right now the speakers play only the song. The singers can't be heard in the room. Decision bd-yrh (2026-11-16) reverses the old "no mic monitoring" rule: while a song is sung, the mics play through the speakers. The mics are not very directional and pick up a lot of speaker sound. That causes two problems:

1. **Howling feedback:** speaker → mic → speaker builds up at some frequency.
2. **Music bleed:** the song and guide vocal come back through the mics, slightly late. Through the speakers this sounds like a little room echo, which is accepted, as on any karaoke machine. In pitch detection it matters: the guide vocal from the speakers can earn points (with nobody singing, a simulated room scored 9,640 before any fix).

Product owner choices (2026-11-16):
- Mic hardware varies: one-receiver wireless kits, separate USB mics, or both at once. The design must handle mics that run on a different clock from the output.
- Bleed must not score, as part of this feature (met by the near-voice check since 2026-11-20, not by echo cancellation).
- The feature is on by default: Singers at 50 % (doc-34).

Designed from scratch. Nothing from the removed Phase 0 code is reused.

## How the engine works today

- **Output:** `crates/encore-audio/src/engine.rs`
  - `EngineInner::render_at` mixes music, preview, sfx and calibration, then applies master gain and `dsp::Limiter` (~L2561).
  - The stream is built in the worker loop (~L2840) with `BufferSize::Default`.
  - `output_latency_ms` and `HeardAnchor.latency_ms` include the limiter lookahead.
- **Input:** `crates/encore-audio/src/input.rs`
  - Each mic opens its own cpal input stream (`start_cpal_input_stream_internal`).
  - The callback runs `MicProcessor::process_samples_detailed`: channel select, `apply_gain_and_soft_limit`, the `sample_tap` hook, debug capture, then MPM pitch detection.
  - That callback allocates (`mono_chunk`, the accumulator `drain`) and takes the `DEBUG_SESSION` lock.
- **Leases:** `apps/desktop/src-tauri/src/mics/mod.rs`
  - Streams are open only while a lease exists (`MicListenMode::{Level, Pitch}`). Sing holds `Pitch`.
  - `set_sample_tap` is a single slot that latency calibration already uses (`src-tauri/src/calibration.rs`).
- **Latency calibration:** measures the delay from the output click to each mic device. That is a ready-made seed for the speaker→mic delay.
- **Settings:** `crates/encore-store/src/settings.rs`. The `Settings` / `SettingsPatch` JSON struct holds the volumes.

## Signal flow (target)

```
INPUT callback (per mic, mic clock)
  raw mono (channel select, no gain yet)
    ├─► pitch path: gain + soft limit → MPM → near-voice check (drops hops not clearly above the room floor)
    └─► voice send: high-pass → gate/expander → mic gain
           → lock-free ring ──┐
OUTPUT callback (output clock)     │
  each mic ring → clock converter ─┘→ voice bus × Voice volume
  music + preview + sfx + calibration + voice → master gain → limiter → DAC
```

The design choices behind this:

- **Only the voice send runs in the input callback** (`VoiceSendStage`: channel select, high-pass, gate, mic gain, ring). Pitch detection, the near-voice check, the level meters and the calibration tap run on the stream's own thread: the callback hands each chunk over through a pool of buffers allocated when the stream opens, stamped with its capture time. The pitch analysis of a 2048-sample window took up to about 2 ms of a 2.9 ms 128-frame callback and caused crackles and dropouts when the Mac was busy (listening test, 2026-11-20); the callback now takes about 0.04 ms at worst. The pitch thread tells the gate whether the last hop was sung through an atomic flag.
- **The output callback only mixes.**
- **One clock converter, `DriftResampler`:** each mic coming into the output clock. It is a lock-free single-producer ring plus a streaming cubic-Hermite resampler (the same interpolation as `resample_hermite`). A slow PI loop steers its ratio from how full the ring is: it aims for about 2 blocks and is clamped to ±500 ppm. This covers every hardware mix. Mics that share a receiver simply converge to the same ratio.
- **Real-time safe.** No allocation and no waiting locks in either callback (doc-10 rule 8). All buffers are allocated when the lease opens, and teardown goes through `rt_drop`.
- **Pitch path guarantee.** The detector's results are bit-identical to before (golden pitch test); the near-voice check only drops hops, it never changes a pitch or adds delay.

## Components

1. **`DriftResampler` + `VoiceRing`** (new `crates/encore-audio/src/voice/ring.rs`): ring plus resampler, with an underrun fill (short fade, never a click) and an overflow skip. Unit tests at ±300 ppm over 10 simulated minutes: the fill level stays bounded and nothing clicks.
2. **Voice bus** (`engine.rs`):
   - New `EngineInner.voice_gain` atomic and a `voice_ramp` in `MixerState`.
   - A fixed-size table of up to 8 active voice slots, swapped in from outside the callback the way song sessions are.
   - The voice sum is added before master gain and the limiter.
3. **Low-latency streams:**
   - Ask for `BufferSize::Fixed` at 128 frames for output and input, then 256, then the default if the device refuses. Each step is logged.
   - Output buffer changes keep `HeardAnchor` exact, because that value comes from the reported latency.
   - The budget, mic to speaker: input buffer + ring target + output buffer + limiter, under ~25 ms.
   - If the reported output latency is above 60 ms (Bluetooth, a TV), voices are muted and an event explains why. TV processing delay isn't visible to cpal, so a TV that adds delay on top of what it reports isn't caught.
4. **Near-voice check** on the pitch path (replaces the echo canceller, 2026-11-20, rule revised 2026-11-20):
   - A hop counts for scoring only while the mic is at least `NEAR_VOICE_MARGIN_DB` (10 dB, `voice/protect.rs`) above the **expected bleed**.
   - Expected bleed = the output's recent level × the speaker-to-mic coupling. The engine publishes its output level as one lock-free value per block (an RMS, not samples, so clock drift doesn't matter). The mic side holds the loudest output level of the last 0.25 s (`OUTPUT_HOLD_SECS`; the spec's ~100 ms did not cover the room's reverb tail: bleed stayed about 230 ms after the output dropped) and smooths its own level over the same time.
   - The coupling is learned per mic as the lowest mic-to-output level ratio seen while music plays: a singer only adds level at the mic, so the minimum is the bleed. It falls at once, and rises about 1 dB/s only while the mic is still within the margin, so a singer far above the bleed can't pull it up. Learning starts after the output has played for 0.75 s. Before anything is learned the coupling is +20 dB, so bleed is blocked until the first real ratio.
   - While the output is silent, every hop counts. Nothing else adapts. A moved mic that gets louder than the margin is not re-learned (see the ticket notes).
   - A singer holding the mic is far louder at the mic than the speaker, so real singing is unaffected; with nobody singing, the guide vocal from the speakers doesn't score.
   - The live level meter and the voiced flag keep their current behaviour; only what reaches scoring is filtered.
   - Why no echo canceller: an adaptive filter in a closed loop with the monitor send has to stay stable while its own output comes back as input, with clock drift and moving singers. The one built in bd-p2.36.9 diverged and reset many times a second in a real room. A proven canceller (for example a port of WebRTC's) could be reconsidered later if the bleed through the speakers bothers users.
5. **Voice send** (`voice/protect.rs`). **There is no automatic howl protection** (removed 2026-11-20, product owner): the howl detector from bd-p2.36.8 fired about 26 times in 30 s on a real sung voice with no feedback at all, which the party heard as cracks and volume pumping; its tests had only ever sung sine tones. Feedback is kept down the way a basic karaoke mixer does it: the gate in pauses, the high-pass, a Singers range that tops out at the song's level, and turning Singers or the mic's Input level down. bd-p2.36.14 rebuilds the protection against real voices.
   - High-pass at 100 Hz (biquad).
   - Gate/expander: the key is a fast level follower on the signal against a tracked room floor, held open while the pitch detector says voiced. Gentle: −10 dB when closed, opens at +6 dB over the floor and stays open down to +3 dB, 5 ms attack, 300 ms release. It was −20 dB, +10/+5 dB and 150 ms, which cut out quiet singing once the song coming back through the mic set the floor (listening test, 2026-11-20).
   - Range: the voice gain is `VOICE_MAX_GAIN × voice_volume³`, the same taper as the music volume, with `VOICE_MAX_GAIN` = 1 (0 dB): 100 % is the voice at the song's level, 50 % is −18 dB, 0 is off. It was +12 dB (product owner, 2026-11-19, "singers may be louder than the song") and was capped when the protection was removed; bd-p2.36.14 may raise it again. The limiter keeps the sum from clipping.
6. **Simulated room for tests** (debug builds only, extends the fake mics in `input.rs`):
   - A fake mic whose signal is a voice file plus the engine's own output, passed through a room impulse response, a coupling gain and a delay.
   - With it, feedback, bleed and scoring pollution can be reproduced headless in the harness. This is what makes the whole feature testable without a room.
   - Add a dev-harness option `room: { coupling_db, delay_ms, ir }` on `app_start`.
   - For the room grid it also takes `tail_ms` (length of the synthetic room's decay) and `drift_ppm` (the fake mic's clock against the output).
7. **Settings and the mic registry:**
   - One setting, `Settings.voice_volume: f32`, 0–1 where 0 is off (doc-34 decision 1). There is no separate on/off switch.
   - No separate voice level per mic: the voice send uses the mic's existing `gain` (Input level, `mic_set_gain`), the same value the pitch path uses (doc-34 decision 2).
   - Typed commands and events through tauri-specta. Regenerate the bindings; never edit them by hand.
8. **Lifecycle:**
   - Voice slots attach while Get Ready or Sing holds a listen lease, and detach when it closes, with 20 ms fades. The bus is muted unless a song or Get Ready's Preview is playing (doc-34 decision 4, changed 2026-11-20): the app keeps two states, song playing (`start_media_playback`/`resume_media_playback` on, `pause_media_playback`/`stop_media_playback` off) and Preview playing (`preview_play` on, `preview_stop` off), and the voices are heard while either is on. A late `preview_stop`, when Get Ready's cleanup arrives after Sing started its song, can't mute the song.
   - Pause mutes the voice bus until Resume (doc-34 decision 7).
   - A muted output (latency above 60 ms) shows nothing in the UI (doc-34 decision 8).
   - Calibration and the debug capture stay on `sample_tap`, which is untouched. The voice send is its own path.
9. **UI** (doc-34): one **Singers** slider (0 is Off) in Settings › Audio, on the Get Ready song card and in Sing's pause menu, all on `voice_volume`. The Input level help on the mic page says it also sets the speaker level.

## Order of work

1. **Foundation (agent):**
   - Make the `MicProcessor` callback real-time safe (no allocation, no blocking lock).
   - `DriftResampler` / `VoiceRing`.
   - The simulated room.

   No audible change yet. The golden pitch test is unchanged.
2. **Voice path:** voice bus, low-latency buffers, high-pass + gate, settings plumbing. `voice_volume` defaults to 0 (off) until step 4 lands.
3. **Feedback protection:** built in bd-p2.36.8 and removed 2026-11-20 (see component 5); rebuilt in bd-p2.36.14.
4. **Pitch path cleanup:** the near-voice check (bd-p2.36.10 set the `voice_volume` default to 0.5; bd-p2.36.13 replaces its echo canceller with this check).
5. **UI** from the approved doc-34 (bd-p2.36.11), once `voice_volume` exists (step 2).
6. **Listening test** on the party setup by the product owner, once step 4 is in. Defaults are tuned from what is heard; it blocks nothing before it. The throwaway script in `scripts/spikes/hear-singers/` can measure a setup if a number is needed.

Step 1's three parts are independent of each other. After that, 2 → 3 → 4 run in a chain because they share the engine and voice files, with 5 alongside.

## Critical files

- `crates/encore-audio/src/engine.rs` — voice bus, buffer sizes
- `crates/encore-audio/src/input.rs` — real-time-safe `MicProcessor`, near-voice check, simulated room
- `crates/encore-audio/src/voice/{mod,ring,protect,bus}.rs` — new
- `crates/encore-audio/src/dsp.rs` — biquad (high-pass) next to `Limiter` and `Ramp`
- `apps/desktop/src-tauri/src/mics/mod.rs` — attach/detach voice slots with the Get Ready and Sing leases
- `crates/encore-store/src/settings.rs` — `voice_volume`
- `tools/dev-harness/` — `room` option on `app_start`

## Verification

- **Rust unit tests:**
  - Resampler drift and fill stability.
  - Gate timing.
  - Near-voice check: speaker bleed alone scores nothing; a sung fixture over the bleed keeps its score.
  - `cargo test --workspace`; the golden pitch test is bit-identical.
- **Room grid** (Rust test, `crates/encore-audio/tests/room_grid.rs`): the voice path and the simulated room run together offline, faster than real time, on every combination of:
  - coupling: −20 dB, −6 dB and +6 dB as labelled (the synthetic room adds about 13 dB of energy on top, so the real coupling is higher; bd-p2.36.14 recalibrates it);
  - speaker-to-mic delay: 5, 15 and 40 ms;
  - room tail: 50, 150 and 400 ms;
  - clock drift: 0 and ±300 ppm.

  Checks in every room: with nobody singing, the guide vocal scores nothing; a sung fixture scores within 2 % of the dry one; and with the voice send routed back into the output (closed loop), every sample stays finite. There is no howl check while there is no protection (bd-p2.36.14 brings it back). Failures name the room.
- **Harness with the simulated room** (a few corners of the grid in the running app):
  - The guide vocal through the room doesn't score (new scoring test).
  - Outside Sing, `app_state` shows zero input streams and a silent voice bus.
  - Measured mic → output latency under 25 ms on macOS.
- **By hand on the party setup** (step 6, product owner): each mic is heard, no howl at party volume with a sensible Singers level,
- `pnpm verify` passes, and the platform checklist in doc-9 is walked: buffer-size fallback on WASAPI and PipeWire.
