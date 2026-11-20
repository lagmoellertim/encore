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
    └─► voice send: high-pass → gate/expander → howl notches → mic gain
           → lock-free ring ──┐
OUTPUT callback (output clock)     │
  each mic ring → clock converter ─┘→ voice bus × Voice volume (+ emergency duck)
  music + preview + sfx + calibration + voice → master gain → limiter → DAC
```

The design choices behind this:

- **DSP runs in the input callback.** The gate's room floor feeds both the voice send and the near-voice check, so both stay next to the pitch detector.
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
5. **Feedback protection** (new `voice/protect.rs`), on the voice send only:
   - High-pass at 100 Hz (biquad).
   - Gate/expander: the key is a fast level follower on the cleaned signal against a tracked room floor, held open while the pitch detector says voiced. Closed: −20 dB, 5 ms attack, 150 ms release.
   - Howl detector: a 1024-point FFT on the send every 10 ms. It flags a narrow peak (about 15 dB over its neighbours) that holds or grows for 150 ms, and places a notch (Q 30, −12 dB, deepening if needed). Up to 8 notches per mic, each released after 10 s without a peak.
   - Emergency duck: if the send still rises 300 ms after notching, that mic drops by 12 dB and recovers over 5 s. A howl that settles at a steady level is caught too: if a notched frequency still stands as a narrow peak 1 s after its notch, the mic ducks again, at most once a second, until the peak is gone (`SUSTAINED_HOWL_SECS`). The engine emits `voice_protection` (mic number, kind).
   - Range: Singers may be louder than the song (product owner, 2026-11-19). The voice gain is `VOICE_MAX_GAIN × voice_volume³`, with `VOICE_MAX_GAIN` = 4 (+12 dB): 100 % is +12 dB, the default 50 % is −6 dB, 0 is off. The limiter keeps the sum from clipping.
   - Learned ceiling instead of a fixed cap: there is no setup-specific cap. Each emergency duck lowers that mic's ceiling by 3 dB, down to −30 dB, until the lease ends, so a room that can't take the level settles below the point where it howls (−12 dB was too high at +6 dB coupling and Singers 100 %).
   - While the send keeps growing after a duck, duck again every 300 ms (`DUCK_REPEAT_SECS`), in 3 dB ceiling steps, until it stops (`DUCK_GROWTH_RATIO` = +2 dB per 300 ms).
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
   - Voice slots attach while Get Ready or Sing holds a listen lease, and detach when it closes, with 20 ms fades. The bus is muted unless a song or Get Ready's Preview is playing (doc-34 decision 4, changed 2026-11-20): the app mutes it at startup, on `stop_media_playback`, `pause_media_playback` and `preview_stop`, and unmutes it on `start_media_playback`, `resume_media_playback` and `preview_play`.
   - Pause mutes the voice bus until Resume (doc-34 decision 7).
   - A muted output (latency above 60 ms) and protection events show nothing in the UI (doc-34 decisions 5 and 8). `voice_protection` stays for logs and the harness.
   - Calibration and the debug capture stay on `sample_tap`, which is untouched. The voice send is its own path.
9. **UI** (doc-34): one **Singers** slider (0 is Off) in Settings › Audio, on the Get Ready song card and in Sing's pause menu, all on `voice_volume`. The Input level help on the mic page says it also sets the speaker level.

## Order of work

1. **Foundation (agent):**
   - Make the `MicProcessor` callback real-time safe (no allocation, no blocking lock).
   - `DriftResampler` / `VoiceRing`.
   - The simulated room.

   No audible change yet. The golden pitch test is unchanged.
2. **Voice path:** voice bus, low-latency buffers, high-pass + gate, settings plumbing. `voice_volume` defaults to 0 (off) until step 4 lands.
3. **Feedback protection:** howl notches, emergency duck, the Singers range and the learned ceiling, event. Tested on the room grid.
4. **Pitch path cleanup:** the near-voice check (bd-p2.36.10 set the `voice_volume` default to 0.5; bd-p2.36.13 replaces its echo canceller with this check).
5. **UI** from the approved doc-34 (bd-p2.36.11), once `voice_volume` exists (step 2).
6. **Listening test** on the party setup by the product owner, once step 4 is in. Defaults are tuned from what is heard; it blocks nothing before it. The throwaway script in `scripts/spikes/hear-singers/` can measure a setup if a number is needed.

Step 1's three parts are independent of each other. After that, 2 → 3 → 4 run in a chain because they share the engine and voice files, with 5 alongside.

## Critical files

- `crates/encore-audio/src/engine.rs` — voice bus, buffer sizes
- `crates/encore-audio/src/input.rs` — real-time-safe `MicProcessor`, near-voice check, simulated room
- `crates/encore-audio/src/voice/{mod,ring,protect,howl}.rs` — new
- `crates/encore-audio/src/dsp.rs` — biquad (high-pass, notch) next to `Limiter` and `Ramp`
- `apps/desktop/src-tauri/src/mics/mod.rs` — attach/detach voice slots with the Get Ready and Sing leases
- `crates/encore-store/src/settings.rs` — `voice_volume`
- `tools/dev-harness/` — `room` option on `app_start`

## Verification

- **Rust unit tests:**
  - Resampler drift and fill stability.
  - Gate timing.
  - Howl detector: catches a synthetic loop within 300 ms, and never notches a held sung note (vibrato and long notes as negative cases).
  - Near-voice check: speaker bleed alone scores nothing; a sung fixture over the bleed keeps its score.
  - `cargo test --workspace`; the golden pitch test is bit-identical.
- **Room grid** (Rust test, `crates/encore-audio/tests/room_grid.rs`): the voice path and the simulated room run together offline, faster than real time, on every combination of:
  - coupling: −20 dB (quiet), −6 dB (normal), +6 dB over unity (howls without protection);
  - speaker-to-mic delay: 5, 15 and 40 ms;
  - room tail: 50, 150 and 400 ms;
  - clock drift: 0 and ±300 ppm.

  Checks in every room, with the voice send routed back into the output (closed loop): every sample finite; no sustained howl at Singers 50 % and 100 % (the singer stops at 20 s and the loop keeps running; from 0.5 s later the send must be back within 6 dB of the same run without feedback in at least 95 % of 100 ms windows; a stable echo while singing is allowed); with nobody singing, the guide vocal scores nothing; a sung fixture scores within 2 % of the dry one. Failures name the room.
- **Harness with the simulated room** (a few corners of the grid in the running app):
  - Coupling at +6 dB over unity: no sustained howl, and `voice_protection` fires.
  - The guide vocal through the room doesn't score (new scoring test).
  - Outside Sing, `app_state` shows zero input streams and a silent voice bus.
  - Measured mic → output latency under 25 ms on macOS.
- **By hand on the party setup** (step 6, product owner): each mic is heard, singers can be louder than the song, no howl at party volume, bleed no more than a little room echo, no clicks over a 5-minute song with mixed USB and wireless mics.
- `pnpm verify` passes, and the platform checklist in doc-9 is walked: buffer-size fallback on WASAPI and PipeWire.
