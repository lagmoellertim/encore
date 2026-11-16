---
id: doc-10
title: Architecture and Learnings
type: guide
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-16T12:00:00Z'
tags:
  - audio
  - pitch
---
# Encore — Engineering Learnings & Audio/Pitch Architecture Manual

> **Audience**: Audio Engineers, Game Developers, and AI Agents working on Encore.  
> **Last Updated**: October 2026  
> **Scope**: Pitch Detection (MPM), Vocal Tract Physiology, Audio Hardware Latency, Highway Rendering, and Post-Mortems of Critical Engine Glitches.

---

## Table of Contents
1. [System Architecture Overview](#1-system-architecture-overview)
2. [Audio Pipeline & Latency Anatomy](#2-audio-pipeline--latency-anatomy)
3. [DSP: McLeod Pitch Method (MPM) in Rust](#3-dsp-mcleod-pitch-method-mpm-in-rust)
4. [Vocal Physiology vs. DSP Realities](#4-vocal-physiology-vs-dsp-realities)
5. [Post-Mortems of Critical Engine Glitches](#5-post-mortems-of-critical-engine-glitches)
   - [Bug 1: The Tritone Branch Cut Jump (12-Semitone Flips)](#bug-1-the-tritone-branch-cut-jump-12-semitone-flips)
   - [Bug 2: The 4.2 Floor Clamp & Idle Intro Calibration](#bug-2-the-42-floor-clamp--idle-intro-calibration)
   - [Bug 3: Consonant Formants & The 3rd Harmonic Spike (+19.02 st)](#bug-3-consonant-formants--the-3rd-harmonic-spike-1902-st)
   - [Bug 4: Sub-Bass Microphone Plosives & Desk Rumbles (< 75 Hz)](#bug-4-sub-bass-microphone-plosives--desk-rumbles--75-hz)
   - [Bug 5: Hardware ADC / Audio Buffer Latency ("MIDI earlier than voice")](#bug-5-hardware-adc--audio-buffer-latency-midi-earlier-than-voice)
   - [Bug 6: Stale Median Buffer & Phrasing Onset Snap (The Phantom Discontinuity)](#bug-6-stale-median-buffer--phrasing-onset-snap-the-phantom-discontinuity)
   - [Bug 7: Floor/Ceiling Clamping & Note-by-Note Octave Tolerance Projection](#bug-7-floorceiling-clamping--note-by-note-octave-tolerance-projection)
   - [Clicks and pops in the audio engine (bd-p2.33 Post-Mortem)](#clicks-and-pops-in-the-audio-engine-bd-p233-post-mortem)
6. [Dominant Register Voting (Console-Grade Octave Stability)](#6-dominant-register-voting-console-grade-octave-stability)
7. [Fluid Highway Rendering & Progressive Magnetic Lock](#7-fluid-highway-rendering--progressive-magnetic-lock)
8. [Telemetry, Oscilloscope & In-Flight Flight Recorder](#8-telemetry-oscilloscope--in-flight-flight-recorder)
9. [Key Invariants & Rules for Future Development](#9-key-invariants--rules-for-future-development)
10. [Architectural Decision: Song Library Storage & Unversioned Songs](#10-architectural-decision-song-library-storage--unversioned-songs-2026-11-02)
11. [Data Layer: SQLite Store, Song Identity & High-Performance Library Index](#11-data-layer-sqlite-store-song-identity--high-performance-library-index)
14. [Key Change: Pitch Shifting with Signalsmith Stretch](#14-key-change-pitch-shifting-with-signalsmith-stretch-2026-11-07)

---

## 1. System Architecture Overview

Encore is partitioned into three cooperating layers:

```mermaid
flowchart TD
    subgraph AudioEngine ["1. Rust Audio Engine (CPAL + MPM)"]
        MicIn["Microphone Input (48 kHz)"] --> RingBuf["RingBuffer (2048 Samples)"]
        RingBuf --> MPM["McLeod Pitch Method (MPM)"]
        MPM --> PitchRes["PitchResult (freq, clarity, rms, midi)"]
        Speaker["Media Playback (CPAL)"] --> MasterClock["Master Audio Clock"]
    end

    subgraph TauriIPC ["2. Tauri v2 IPC Bridge"]
        PitchRes -->|"Tauri Event: pitch-p1 (every 10.7ms)"| FrontIPC["Frontend Webview Listener"]
        MasterClock -->|"Tauri Event: playback-tick"| FrontIPC
    end

    subgraph FrontendHighway ["3. React 18 + Canvas Note Highway"]
        FrontIPC --> FilterPipe["Filter Pipeline (Plosive + Harmonic Fold + Median)"]
        FilterPipe --> OctaveVoting["Dominant Register Voting (Histogram)"]
        OctaveVoting --> Smoothing["Fluid Easing & Magnetic Attraction"]
        Smoothing --> HighwayCanvas["60+ FPS Retina Canvas Highway"]
        Smoothing --> ScoreEngine["Scoring Engine (UltraStar / Let's Sing)"]
    end
```

### Key Modules:
- **`crates/encore-core`**:
  - `ultrastar/parser.rs`: High-performance UltraStar `.txt` parser supporting BPM changes, golden notes (`*`), freestyle (`F`), rap (`R`), and millisecond-accurate timing calculation.
  - `pitch/mod.rs`: Pure Rust McLeod Pitch Method (MPM) with Normalized Square Difference Function (NSDF), sub-sample parabolic interpolation, and harmonic overtone verification.
- **`crates/encore-audio`**:
  - `input.rs`: Real-time low-latency microphone capture with `cpal`, ring-buffering, and 5-second debug WAV recording.
  - `playback.rs`: Multi-track Symphonia audio playback (backing track + vocals) with hardware clock synchronization.
  - `video.rs`: Decoupled FFmpeg hardware-accelerated video decoding over MJPEG HTTP stream with sub-frame `videogap` sync.
  - `dsp.rs`: Audio DSP utilities including soft-knee limiter clipping. Singers heard through the speakers (voice bus, feedback protection, music bleed removal) is new work under decision bd-yrh, designed in [Hearing the Singers](doc-35%20-%20Hearing-the-Singers.md) (doc-35); the monitoring and echo canceller removed in Phase 0 are superseded and not a reference for it.
- **`apps/desktop/src/components/GameplayView.tsx`**:
  - Full-screen high-performance HTML5 Canvas note highway.
  - Fluid visual pitch smoothing, progressive magnetic lock, and real-time liquid neon hit fills.
  - Live Telemetry HUD (<kbd>D</kbd>) with 3-second 60 FPS scrolling oscilloscope and Glitch Flight Recorder.

---

## 2. Audio Pipeline & Latency Anatomy

When a player sings, sound travels through multiple hardware and software stages before it is rendered on screen. A failure to account for this physical latency causes the game to feel "unresponsive" and notes to misalign.

### Latency Breakdown (Mac / Windows Standard Audio):
1. **Air Propagation**: Distance from mouth to mic ($30\text{ cm} \approx 0.9\text{ms}$).
2. **ADC & Audio Interface Hardware**: Audio interface conversion and CoreAudio/WASAPI driver buffers ($\approx 10 - 15\text{ms}$).
3. **CPAL Input Buffer**: Hop size is 512 samples at $48\text{ kHz}$ ($\frac{512}{48000} \approx 10.67\text{ms}$).
4. **Pitch Detection Window**: Analysis window is 2,048 samples ($42.67\text{ms}$). The center of mass of the autocorrelation window lags real-time by $\approx 21.3\text{ms}$.
5. **IPC & Webview Event Loop**: Tauri emission to Webview requestAnimationFrame ($\approx 4 - 8\text{ms}$).
6. **Total Physical Delay**: $\approx 45\text{ms} - 65\text{ms}$ (or up to $150\text{ms}$ if using Bluetooth headphones like AirPods).

### The Compensation Architecture:
In [GameplayView.tsx](file:///Users/lagmoellertim/Projects/karaoke_ai/apps/desktop/src/components/GameplayView.tsx):
- We maintain `micLatencyMs` (persisted in `localStorage`, default $45\text{ms}$).
- When scoring a note:
  $$\text{micLocalMs} = \text{localMs} - \text{micLatencyMs}$$
- When determining the active note for highway magnetic snapping:
  $$\text{micMs} = \text{ms} - \text{micLatencyMs}$$
- In the Telemetry HUD (<kbd>D</kbd>), users can calibrate this latency in $\pm 5\text{ms}$ or $\pm 10\text{ms}$ increments while looking at the live oscilloscope, aligning the amber target note track and the cyan vocal curve with microsecond precision.

---

## 3. DSP: McLeod Pitch Method (MPM) in Rust

Standard autocorrelation algorithms (YIN, ACF) struggle with high vocal formants and are computationally heavy. Encore uses the **McLeod Pitch Method (MPM)** implemented in `crates/encore-core/src/pitch/mod.rs`.

### The Mathematical Pipeline:
1. **Normalized Square Difference Function (NSDF)**:
   For a discrete signal $x$ of window size $W$:
   $$r_t(\tau) = \frac{2 \sum_{j=0}^{W-1} x_j x_{j+\tau}}{\sum_{j=0}^{W-1} (x_j^2 + x_{j+\tau}^2)}$$
   The NSDF ranges strictly from $-1.0$ to $+1.0$. An ideal periodic wave reaches $+1.0$ at period $\tau = T_0$.
2. **Lobe Segmentation**:
   Positive lobes (regions where $r_t(\tau) > 0$) are segmented, and each lobe's local maximum $(\tau_i, \text{val}_i)$ is extracted.
3. **Cutoff Heuristic with Harmonic Verification**:
   $$\text{cutoff} = 0.90 \times \max(\text{val})$$
   We find the first lobe peak meeting the cutoff ($\tau_1$).
   If a subsequent peak $\tau_2 \approx 2\tau_1$ or $3\tau_1$ has high constructive correlation ($\ge 0.88 \times \max(\text{val})$), $\tau_1$ was an overtone harmonic, and $\tau_2$ is selected as the true fundamental period.
4. **Parabolic Interpolation**:
   Sub-sample refinement around discrete peak $\tau$:
   $$\delta = \frac{r_t(\tau+1) - r_t(\tau-1)}{2(2 r_t(\tau) - r_t(\tau-1) - r_t(\tau+1))}$$
   $$\tau_{\text{refined}} = \tau + \delta, \quad f_0 = \frac{f_s}{\tau_{\text{refined}}}$$
5. **Frequency Bounding**:
   Fundamental frequencies are bounded to $[75.0\text{ Hz}, 950.0\text{ Hz}]$ ($\approx \text{MIDI } 38 - 83$). Frequencies outside this range are rejected as ambient noise or plosives.

---

## 4. Vocal Physiology vs. DSP Realities

A pitch detector tested only on clean synthetic sine waves will fail in a live karaoke game. Human singing produces complex acoustic phenomena:

1. **Glottal Pulse & Vocal Cord Inertia**:
   Human vocal cords cannot physically leap $> 6$ semitones in 16ms during sustained phonation. Any sudden single-frame leap is an overtone jump or noise burst.
2. **Consonant Attack Formants ("k", "t", "s", "p")**:
   When transitioning from unvoiced consonants to voiced vowels, the vocal tract produces high-frequency turbulent bursts ($300\text{ Hz} - 1200\text{ Hz}$) lasting $20 - 40\text{ms}$. Pitch detectors lock onto these formants as 2nd or 3rd harmonics ($+12$ or $+19\text{ semitones}$).
3. **Plosive Breath Pops ("p", "b", "t")**:
   Puffs of air striking the microphone capsule generate low-frequency aerodynamic pressure waves ($30\text{ Hz} - 65\text{ Hz}$). Without high-pass filtering, the pitch detector reports a false pitch around MIDI 34 ($58\text{ Hz}$).
4. **Attack Scooping (Vocal Cord Stabilization)**:
   When hitting a new syllable, singers take $60 - 140\text{ms}$ to stabilize tension and pitch on the target frequency. Rigid instant matching punishes natural singing; games must provide an onset leniency window ($0 - 160\text{ms}$).
5. **Vocal Registers & Gender Range**:
   - Bass/Baritone: $80\text{ Hz} - 250\text{ Hz}$ (MIDI $40 - 60$, e.g. E2 to C4).
   - Tenor/Alto: $130\text{ Hz} - 450\text{ Hz}$ (MIDI $48 - 69$, e.g. C3 to A4).
   - Soprano: $220\text{ Hz} - 1000\text{ Hz}$ (MIDI $57 - 84$, e.g. A3 to C6).
   UltraStar songs often encode pitch numbers arbitrarily (e.g. $0 - 24$). The engine must map the singer's physical voice into the song's coordinate space without forcing them to sing outside their comfortable register.

---

## 5. Post-Mortems of Critical Engine Glitches

### Bug 1: The Tritone Branch Cut Jump (12-Semitone Flips)
- **Symptom**: While singing a continuous note or glide, the visual pointer suddenly teleported up or down by 12 semitones, appearing erratic.
- **Root Cause**: The engine was projecting pitch onto the highway using modular arithmetic:
  $$\text{diff} = \text{vocalPitch} - \text{notePitch}$$
  $$\text{targetPitch} = \text{notePitch} + (\text{diff} \bmod 12)$$
  When singing near the tritone boundary ($+6\text{ semitones}$ off-pitch), a tiny micro-vibration oscillating between $+5.99$ and $+6.01$ flipped $\text{round}(\frac{\text{diff}}{12})$ from $0$ to $1$, resulting in a violent 12-semitone branch cut discontinuity.
- **Fix**: Replaced modular wrapping with **Continuous Linear Projection**:
  $$\text{targetPitch} = \text{filteredMidi} - \text{baseOffset}$$
  Because $\text{baseOffset}$ is constant, $\text{targetPitch}$ moves $1:1$ continuously with the singer's vocal cords. Jumps are mathematically impossible.

---

### Bug 2: The 4.2 Floor Clamp & Idle Intro Calibration
- **Symptom**: In game, the pointer was pinned to the bottom floor of the highway at pitch `4.2`, barely visible, and failed to hit notes even when the player sang the correct pitch.
- **Root Cause**:
  1. The lowest song note was pitch $7$, so the highway bottom clamp was $\min(7) - 2 - 0.8 = 4.2$.
  2. The code had a fallback:
     ```typescript
     if (baseOffset === undefined) {
       baseOffset = 12 * Math.round((rawMidi - songNoteMedian) / 12);
     }
     ```
  3. At frame 0 during the song intro, the player was silent. The microphone recorded idle ambient noise ($\approx 69\text{ MIDI}$). With $\text{songNoteMedian} \approx 9$:
     $$69 - 9 = 60 \implies \text{baseOffset} = 60$$
  4. The code only allowed recalibration during $\text{ms} < \text{firstSongNoteMs} + 2000$. Because the intro was 5 seconds long, this window expired before the player sang a single note!
  5. When the player started singing in their natural chest voice at MIDI $50$:
     $$\text{targetPitch} = 50 - 60 = -10$$
     $$\max(4.2, -10) = 4.2$$
     The needle was clamped to the floor forever!
- **Fix**: Implemented **Dominant Register Voting**. $\text{baseOffset}$ is **never** evaluated on unvoiced idle noise. It accumulates votes only when the player vocalizes an active song note with clarity $\ge 0.70$. For this song, $(50 - 14) / 12 = 3 \implies \text{baseOffset} = 36$. With offset 36, $50 - 36 = 14$ (perfect hit!).

---

### Bug 3: Consonant Formants & The 3rd Harmonic Spike (+19.02 st)
- **Symptom**: On syllable attacks ("to", "say", "can"), the pitch jumped by $\approx 19$ semitones for 1–2 frames before settling.
- **Root Cause**: The vocal tract formant for consonants has a strong 3rd harmonic ratio ($3 \times f_0$). In semitones:
  $$\Delta = 12 \log_2(3) \approx 19.01955\text{ semitones}$$
  A generic modulo-12 fold attempted to fold by 12 or 24 semitones ($20 - 24 = -4\text{ st}$), which failed to reach the fundamental.
- **Fix**: Added explicit mathematical harmonic folding:
  - 2nd harmonic: $12.00\text{ st}$
  - 3rd harmonic: $19.02\text{ st}$
  - 4th harmonic: $24.00\text{ st}$
  - 5th harmonic: $27.86\text{ st}$
  When an attack jump matches $19.02 \pm 1.8\text{ st}$, the engine subtracts $19.02\text{ st}$, folding the transient back to the fundamental with sub-semitone accuracy ($|50.15 - 49.17| < 1.0\text{ st}$).

---

### Bug 4: Sub-Bass Microphone Plosives & Desk Rumbles (< 75 Hz)
- **Symptom**: Saying words starting with "P" or "B" or bumping the desk caused the pointer to plunge off-screen.
- **Root Cause**: Plosive air puffs generate turbulent aerodynamic pressure waves around $40 - 65\text{ Hz}$ (MIDI $32 - 37$).
- **Fix**:
  1. Raised Rust MPM `min_frequency` from $60.0\text{ Hz}$ to $75.0\text{ Hz}$ ($\approx \text{MIDI } 38$, D#2).
  2. In [GameplayView.tsx](file:///Users/lagmoellertim/Projects/karaoke_ai/apps/desktop/src/components/GameplayView.tsx), added `if (rawMidi < 38.0) rawMidi = prevRawMidi`.

---

### Bug 5: Hardware ADC / Audio Buffer Latency ("MIDI earlier than voice")
- **Symptom**: In debug recordings and the live oscilloscope, the MIDI note step occurred slightly before the player's voice began, causing note beginnings to be missed.
- **Root Cause**: Audio buffer accumulation (512 samples) + autocorrelation window (2048 samples) + CoreAudio driver buffers created $45\text{ms}$ of physical audio arrival delay.
- **Fix**: Added `micLatencyMsRef` delay compensation in scoring and highway rendering, and added live stepper buttons (`[-10ms]`, `[-5ms]`, `[+5ms]`, `[+10ms]`) in the Telemetry HUD.

---

### Bug 6: Stale Median Buffer & Phrasing Onset Snap (The Phantom Discontinuity)
- **Symptom**: In the Glitch Flight Recorder (<kbd>D</kbd>), dozens of "Rapid Pitch Discontinuity" glitches ($3 - 12\text{ semitones}$) were logged across syllable transitions, even though microphone pitch was completely steady ($\text{rawMidi} \approx \text{prevRawMidi}$).
- **Root Cause**:
  1. `isVoicingMapRef` was updated in the scoring loop before highway lane rendering. When the highway renderer ran, `wasVoicing` was already overwritten with the *current* frame's voicing state, meaning `(!wasVoicing && isVoicing)` was never true.
  2. Because onset detection failed, the 3-point rolling median window (`rollingPitchesRef`) was never cleared across phrases, holding onto stale pitch samples from seconds ago.
  3. On the 2nd frame of a new phrase, the median filter abruptly snapped from the stale pitch to the new pitch, teleporting `filteredMidi` and `displayPitch` in 16ms while `rawMidi` was static.
  4. During pauses between syllables, the needle faded to invisible (`curAlpha < 0.04`), but `prevDisplayPitchRef`, `smoothedPitchRef`, and `lastRawMidiRef` retained values from the old phrase. On the new syllable, the flight recorder compared the new note against the old note from seconds ago.
  5. The 18-frame (~300ms) streak in `candOffset` attempted to re-center the octave register on individual melody notes, causing whole-octave (12 st) teleportations whenever notes changed or the singer sang in a lower register on high notes.
- **Fix**:
  1. Added `prevVoicingMapRef` to cleanly decouple previous-frame and current-frame voicing state.
  2. On phrase onset (`!wasVoicing && isVoicing`), seeded the median window with `[rawMidi, rawMidi, rawMidi]` and snapped `smoothedPitchRef` directly to `targetPitch` with zero lag or streaking.
  3. When `curAlpha < 0.04` (needle invisible during silence), transient phrase state is cleanly deleted.
  4. Locked dominant octave register stably upon initial high-clarity vocal onset, completely eliminating note-by-note octave jumping.
  5. Added a $2.4\text{ st/frame}$ slew rate limiter during continuous phonation, ensuring 60 FPS buttery glides on melodic leaps while preventing visual teleportation.
  6. Flight recorder checks `wasVoicing && isVoicing` so phrase onsets after silence are never falsely flagged as glitches.

---

### Bug 7: Floor/Ceiling Clamping & Note-by-Note Octave Tolerance Projection
- **Symptom**: Scoring hit intervals ("bubbles") filled perfectly with liquid neon, but the teardrop pointer needle was frequently clamped flat to the bottom floor ($4.2$) or top ceiling ($18.8$) of the lane, completely disconnected from the active note capsules.
- **Root Cause**:
  1. A song-wide fixed `baseOffset` (e.g. 48) assumed the singer would sing every single note in the exact same octave relationship to the song notes.
  2. In songs with a wide pitch span, when a singer sings in their comfortable chest voice (MIDI 50–55) on a high note (pitch 16), $51 - 48 = 3 \implies$ clamped to the floor ($4.2$). When singing head voice (MIDI 68) on a low note (pitch 8), $68 - 48 = 20 \implies$ clamped to the ceiling ($18.8$).
  3. While scoring correctly uses modulo-12 octave tolerance, the visual pointer was stranded 12 semitones away from the bubbles.
- **Fix**:
  1. Implemented **Per-Note Locked Octave Tolerance Projection**: for each active note, `candOffset = 12 * Math.round((filteredMidi - currentActiveNote.pitch) / 12)`.
  2. Locked the offset for the duration of the note in `activeNoteOffsetRef` with hysteresis deadband. This guarantees $1:1$ linear continuous pitch movement during the note (zero tritone branch cuts).
  3. Between notes, `lastLockedOffsetRef` maintains the previous offset so the needle never plunges to the floor during gaps.

---

### Bug 8: The `upcomingNote` Pre-Lock & Multi-Frame Note Slew Glitches
- **Symptom**: Glitch flight recorder captured numerous "Octave Offset Flip (Register Shift)" and "Rapid Pitch Discontinuity" twitches ($\Delta \ge 2.8\text{ st}$, often $\Delta = 6.0\text{ st}$) both in the gaps between notes (`activeNotePitch: null`) and right upon arriving at active notes (`activeNotePitch: 11, 6, 16`).
- **Root Cause**:
  1. `refNote = currentActiveNote || upcomingNote`: When in note gaps, the code evaluated `upcomingNote` (which could be hundreds or thousands of milliseconds away). If the singer trailed off on their previous note, the offset recalculated against `upcomingNote.pitch`, plunging or rocketing the needle 12 semitones in empty space.
  2. Even worse, it stored `{ noteStartMs: upcomingNote.start_ms, offset: candOffset }` into `activeNoteOffsetRef` using the pitch before the note began. When the note actually started, `existing` was already set to the wrong offset.
  3. Inside the note, changing offset required `currentDiff >= 8.5 && clarity >= 0.80`. At syllable onset, vocal clarity is often $0.65 - 0.79$, so the needle stayed pinned to the floor (1.2) or ceiling (18.7) until clarity crossed $0.80$, then abruptly teleported 12 semitones in the middle of the note.
  4. The flight recorder checked `!isNewNoteTransition`, but `isNewNoteTransition` was only true for a single 16ms frame, while 12-semitone transitions took 2-3 frames under the 6.0 st/frame slew rate limiter, falsely triggering alerts on frames 2 and 3.
- **Fix**:
  1. **Only evaluate active notes**: Never use `upcomingNote` to change or pre-lock `effectiveOffset`. In note gaps, `effectiveOffset` holds the previous locked offset (`lastLockedOffsetRef`) with zero flips.
  2. **Active Note Onset Snap**: On note transition or phrase onset (`isNewNoteTransition || isPhraseOnset`), `smoothed` snaps directly to `targetPitch` and `prevDisplayPitchRef` is synchronized, eliminating slewing crawl across the lane and preventing false flight recorder triggers.
  3. **Note Duration Lock**: Once calibrated on onset, `activeNoteOffsetRef` is locked for the entire duration of the active note.
  4. **Flight Recorder Leniency**: The flight recorder ignores note onset windows (`msIntoNote <= 160ms`) and true intentional melodic leaps where the needle tracks vocal movement.

---

### Clicks and pops in the audio engine (bd-p2.33 Post-Mortem)
- **Symptom**: Audible digital clicks, pops, or crackles occurred during playback state changes (starting playback mid-waveform, pausing, seeking, stopping, switching songs, key changes, preview browsing, and UI sound voice stealing), and loud songs mastered near or above 0 dBFS clipped harshly.
- **Root Cause**:
  1. **Discontinuous Playback Cuts**: Sudden changes in waveform amplitude without ramps produce instantaneous steps whose second difference $\Delta^2 x$ exceeds the 0.02 click threshold by orders of magnitude.
  2. **Real-Time Audio Callback Allocation**: Deallocating song sessions or decoder streams inside the audio callback causes heap deallocation (`free()`) or waiting on busy mutexes, triggering buffer underruns.
  3. **Lack of Peak Lookahead on Master**: Simple soft-clipping altered the waveform non-linearly on loud passages while still permitting inter-sample overshoot.
  4. **Linear Resampling Distortion**: 2-point linear interpolation in the music bus and preview slot introduced harmonic distortion during rate conversion (e.g. 44.1 kHz to 48 kHz).
- **Fix**:
  1. **Micro-Ramped State Transitions**: Every start, stop, pause, seek, key change, and gain adjustment ramps smoothly using raised-cosine or linear ramps (10–20 ms), guaranteeing click-free operation.
  2. **Dedicated Background Drop Thread (`rt_drop`)**: Finished sessions and preview slots are handed off non-blockingly to a dedicated background drop thread, eliminating heap allocation, deallocation, and blocking in the audio callback.
  3. **Lookahead Peak Limiter**: Implemented a 1.5 ms lookahead peak limiter in `dsp.rs` with preallocated delay lines for up to 192 kHz. It computes the minimum gain target over the lookahead window at $-1\text{ dBFS}$ ($0.891$), attacks within the lookahead, releases over 80 ms (one-pole), passes quiet audio bit-exact, and includes a $C^1$-smooth safety clip above $0.95$.
  4. **4-Point Cubic Hermite (Catmull-Rom) Resampling**: Replaced 2-point linear interpolation in the music bus, PreviewSlot, and UI sounds with clamped-edge 4-point cubic Hermite interpolation, keeping 1 kHz resampling error under $10^{-3}$.
  5. **Latency Alignment**: Lookahead delay (1.5 ms) is added to `HeardAnchor.latency_ms` and calibration click timestamps (`out_ts`), keeping audio-video synchronization and latency calibration exact.

---

## 6. Per-Note Octave Tolerance Projection (Console-Grade Highway Stability)

In commercial console karaoke games (SingStar, Let's Sing, Rock Band), octave tolerance ensures that singing in any comfortable octave projects directly onto the target note capsules. Encore locks the octave offset on a per-note basis with hysteresis:

```typescript
// Per-Note Locked Octave Tolerance Projection
if (octaveTolerance) {
  const defaultOffset = 12 * Math.round((52 - songNoteMedian) / 12);
  let effectiveOffset = lastLockedOffsetRef.current.get(sKey) ?? defaultOffset;

  const chooseOctaveOffset = (midi: number, notePitch: number, currentOffset: number): number => {
    const currentDiff = Math.abs(midi - currentOffset - notePitch);
    const candOffset = 12 * Math.round((midi - notePitch) / 12);
    const candDiff = Math.abs(midi - candOffset - notePitch);
    if (candDiff < currentDiff - 4.0) {
      return candOffset;
    }
    return currentOffset;
  };

  if (currentActiveNote && isVoicing) {
    const existing = activeNoteOffsetRef.current.get(sKey);
    if (existing && existing.noteStartMs === currentActiveNote.start_ms) {
      // Offset is 100% locked for the duration of this note: zero tritone flip, 1:1 linear tracking
      effectiveOffset = existing.offset;
    } else if ((pitch?.clarity || 0) >= 0.55) {
      // Active note onset: calibrate octave offset to match this note
      const candOffset = chooseOctaveOffset(filteredMidi, currentActiveNote.pitch, effectiveOffset);
      activeNoteOffsetRef.current.set(sKey, { noteStartMs: currentActiveNote.start_ms, offset: candOffset });
      lastLockedOffsetRef.current.set(sKey, candOffset);
      effectiveOffset = candOffset;
    }
  }

  octaveOffsetRef.current.set(sKey, effectiveOffset);
  targetPitch = filteredMidi - effectiveOffset;
  targetPitch = Math.max(minPitch - 0.8, Math.min(maxPitch + 0.8, targetPitch));
}
```

---

## 7. Fluid Highway Rendering & Instantaneous Hermite Smoothstep Snap-To

The visual needle on the highway must feel rewarding and rock-steady without masking true pitch performance or introducing resonance:

1. **Critically Damped Dynamic Smoothing**:
   - For subtle vocal tremor ($< 0.4\text{ st}$): smoothing factor $\alpha \approx 0.30$ (smooth, natural tracking).
   - For rapid melodic leaps ($> 1.8\text{ st}$): $\alpha$ ramps smoothly via Hermite smoothstep up to $0.85$ (rapid tracking, zero asymptotic lag).
   - Timestamp gating (`isNewPacket` via `pitch.receivedAt`) ensures screen refresh rate (e.g. 120Hz ProMotion) does not push duplicate audio frames into the median window.
2. **Instantaneous $C^1$-Continuous Hermite Smoothstep Snap-To (Console Grade)**:
   When within hit distance of the target note center ($P$):
   $$\text{dist} = \text{smoothed} - P$$
   $$\text{scale} = 1.0 - \text{smoothstep}(0.40, 1.20, |\text{dist}|)$$
   $$\text{displayPitch} = P + \text{dist} \times (1.0 - \text{scale})$$
   - Inside $\pm 0.40\text{ semitones}$ (target center), $\text{scale} = 1.0 \implies \text{displayPitch} = P$ (completely flat, rock-steady needle on the capsule centerline).
   - Between $0.40$ and $1.20\text{ semitones}$, smooth cubic Hermite transition ($3x^2 - 2x^3$) back to raw vocal pitch.
   - Outside $1.20\text{ semitones}$, 100% raw vocal tracking with zero deviation.
   - **Crucial Invariant**: Algebraic zero-phase evaluation. Never use a delayed exponential filter (`prevPull + (targetPull - prevPull) * 0.35`), which acts as an under-damped spring oscillator that resonates with human 5–6 Hz vocal vibrato.
3. **Onset Attack Snapping**:
   Human singers take $60 - 140\text{ms}$ to stabilize pitch on a new syllable. When pitch is acquired within the first $160\text{ms}$ of note onset, the fill interval start is snapped back to `activeNote.start_ms`, filling the entire front of the capsule.

---

## 8. Telemetry, Oscilloscope & In-Flight Flight Recorder

> **Removal note (bd-p2.23.9):** The in-game telemetry HUD (<kbd>D</kbd>), the flight recorder visual display and the <kbd>F9</kbd> in-game hotkey were removed when `GameplayView` was replaced by `SingScreen` ([doc-26](../screens/doc-26%20-%20Sing-Screen-Spec.md) §Removals, Decision 20). The Rust voice debug recording command (`record_voice_debug_sample`) stays for the harness tool `record_voice_sample` and its self-test, and glitch detection stays in `pipeline.rs` per invariant 6.2.6. The notes and post-mortems below are retained for engineering reference.

To debug real-world vocal performance without guessing, GameplayView originally featured built-in flight instrumentation:

- **Hotkey <kbd>D</kbd>**: Toggled the live Telemetry HUD.
  - Displays: Raw MIDI, Frequency (Hz), Note Name, Octave Shift, Target Pitch, Display Pitch, Clarity %, RMS Energy, and Audio Lead (ms).
  - **Live 60 FPS Oscilloscope (3s Window)**:
    - Amber Line = Target note pitch.
    - Cyan Glowing Line = Visual needle pitch.
    - Allows immediate visual verification of pitch tracking and latency alignment.
- **Glitch Flight Recorder**:
  - Automatically captures single-frame discontinuities where $\Delta \text{displayPitch} \ge 2.8\text{ semitones}$.
  - Classifies cause: *Consonant / Harmonic Attack Spike*, *Sub-bass Plosive Breath Puff*, *Dynamic Octave Leap*, or *Rapid Pitch Discontinuity*.
  - Provides a 1-click **"Copy Report"** button formatted as JSON for instant pasting into bug reports or agent prompts.
- **Voice Debug WAV Recorder (<kbd>F9</kbd> — Debug Builds Only)**:
  - Captured 5.0 seconds of uncompressed 48 kHz microphone audio to `<app_data_dir>/debug/debug_singing_<timestamp>.wav` and simultaneously output `debug_pitch_trace_<timestamp>.json` containing per-frame raw pitch, filtered pitch, locked offset, smoothed pitch, and active note pitch. Gated behind `import.meta.env.DEV` and `#[cfg(debug_assertions)]`.


---

## 9. Key Invariants & Rules for Future Development

When modifying the pitch or audio pipeline, **ALWAYS uphold the following invariants**:

1. **NEVER use modular wrapping ($\bmod 12$) for visual highway coordinates.** Visual coordinates must always use continuous linear projection ($\text{filteredMidi} - \text{baseOffset}$).
2. **NEVER calibrate $\text{baseOffset}$ on unvoiced audio or ambient silence.** Only calibrate when $\text{isVoicing}$ is true, $\text{activeNote}$ exists, and $\text{clarity} \ge 0.70$.
3. **NEVER allow fundamental frequency detection below 75 Hz.** Human singing fundamental does not drop below D#2 ($75\text{ Hz}$). Sub-bass energy is breath pops, AC hum, or mechanical desk vibrations.
4. **ALWAYS compensate for microphone hardware latency.** Ensure $\text{micLatencyMs}$ is subtracted from `localMs` before indexing `activeNote` in both scoring and highway rendering.
5. **PRESERVE Retina / HiDPI canvas scaling.** Always apply `ctx.scale(devicePixelRatio, devicePixelRatio)` and clear with unscaled canvas dimensions.
6. **NEVER log false alarms in the flight recorder.** Only log a glitch if the visible needle moved $\ge 2.8\text{ semitones}$. Successful harmonic folds where $\Delta < 1.0\text{ st}$ must never trigger alerts.
7. **ALWAYS use `micLocalMs` for note onset and syllable duration calculations.** Using raw playback `localMs` burns latency against human reaction windows and offsets hit segments into the future.
8. **NEVER allocate, free, or wait on a busy lock in the audio callback.** Any dynamic buffer, session, or decoder cleanup must be offloaded non-blockingly to `rt_drop`.
9. **ALWAYS ramp every start, stop, seek, key change, and gain change.** Parameter and transport transitions must use smooth micro-ramps (10–20 ms) to eliminate digital clicks and pops.
10. **ALWAYS add any output DSP delay (including limiter lookahead) to reported latency.** Any delay introduced before the DAC (e.g. 1.5 ms limiter lookahead) must be included in `HeardAnchor.latency_ms` and calibration click timestamps (`out_ts`).
11. **NEVER open a real audio device in a muted run or a default test.** Opening and closing an output device is audible on many devices (Bluetooth, HDMI, USB DACs) even when it plays silence. Muted runs (`ENCORE_MUTE=1`, `--mute`, `--no-audio`) render through a timer thread instead of a device (`NullOutput` in `engine.rs`), and Rust tests that need a real device run only with `ENCORE_AUDIO_DEVICE_TESTS=1`. Test signals never use DC (a constant non-zero value), which thumps the speaker.

---

## 10. High-Responsiveness Engine for Short & Bursty Notes (Bug 8 Post-Mortem)

### Symptom
On short staccato syllables, 8th/16th notes, and fast rap passages ($\approx 80 - 220\text{ms}$), players experienced severe difficulty registering hits. As revealed by the live 3-second oscilloscope, the visual needle (cyan line) glided up or down towards short notes at an asymptotic rate, barely touching the target note capsule right as the note ended, while long sustained notes tracked and scored flawlessly.

### Root Cause
Five compounding bottlenecks degraded fast note response:
1. **Uncompensated `localMs` in Hit Recording**: `activeNote` was found using `micLocalMs = localMs - micLatencyMs`, but `msIntoNote` and hit intervals in `noteHitsRef` used raw playback time `localMs`. This shifted hit intervals $\approx 50 - 70\text{ms}$ into the future relative to the note capsule, chopping off the front of short notes.
2. **Slew Rate Limiter Choke & Asymptotic Alpha Drag**: The dynamic alpha formula $\alpha = 0.16 + 0.66 \times (\Delta / 1.8)^2$ collapsed to $\alpha \approx 0.16 - 0.25$ near the target note, while the slew rate was capped at $2.4\text{ st/frame}$. Traversal of a $7\text{ st}$ interval required $> 100\text{ms}$ of asymptotic crawl.
3. **Legato Rolling Median Inertia**: The 3-point median filter held 2 frames from the prior syllable during continuous voicing, introducing $20 - 30\text{ms}$ of delay on intentional melodic leaps.
4. **Strict Temporal Boundaries on Fast Syllables**: Human voice onset time (VOT) is non-instantaneous ($30 - 50\text{ms}$). Querying `micLocalMs < note.end_ms` dropped frames right outside narrow note boxes.
5. **Instant Combo Reset**: Dropping combo to 0 on a single missed frame ($16\text{ms}$) punished singers for natural vocal vibrato or consonant dips.

### Fix
1. **Timeline Synchronization**:
   - In scoring and highway rendering, note onset timing and hit recording strictly evaluate against `micLocalMs = localMs - micLatencyMs`.
2. **Adaptive Slew Rate & Syllable Transition Snapping**:
   - On intentional melodic leaps ($\Delta > 1.8\text{ st}$), the slew limiter expands from $2.5\text{ st/frame}$ to $6.0\text{ st/frame}$ ($360\text{ st/sec}$), traversing leaps in $\approx 25\text{ms}$.
   - When transitioning to a new active note capsule (`isNewNoteTransition`), if the singer's pitch is already within hitting distance ($|\text{targetPitch} - \text{note.pitch}| \le 1.8\text{ st}$), the needle snaps directly to `targetPitch` on frame 1.
   - Dynamic alpha easing is updated to $\alpha = 0.28 + 0.60 \times (\Delta / 1.6)^2$, eliminating asymptotic approach lag.
3. **Intentional Leap Rolling Median Re-Seed**:
   - If $|\text{rawMidi} - \text{prevRaw}| \ge 2.5\text{ st}$ with clarity $\ge 0.85$, the 3-point rolling median filter immediately re-seeds to `[rawMidi, rawMidi, rawMidi]`.
4. **Staccato Temporal Leniency Window**:
   - For notes with duration $\le 220\text{ms}$, pre- and post-boundary tolerance is added:
     $$\text{leadTol} = \min\left(50\text{ms}, \frac{\text{note.start\_ms} - \text{prevNote.end\_ms}}{2}\right)$$
     $$\text{tailTol} = \min\left(50\text{ms}, \frac{\text{nextNote.start\_ms} - \text{note.end\_ms}}{2}\right)$$
   - Tolerances never overlap adjacent notes and grant natural human phonation margin.
5. **Console-Grade 40% Snap-Completion Rule**:
   - Following *Let's Sing* and *SingStar* mechanics: if cumulative hit time reaches $\ge 40\%$ of a short note ($\le 220\text{ms}$) or $\ge 35\text{ms}$ ($\approx 3$ consecutive frames), the capsule snaps to $100\%$ full neon fill with celebration particle bursts.
6. **Combo Grace Buffer**:
   - Combo only resets after 4 consecutive missed frames ($\approx 60\text{ms}$), absorbing brief micro-vibrato dips without breaking combos.

---

## 11. Elimination of Inter-Phrase Octave Jerk & Consonant Spike Rejection (Bug 9 Post-Mortem)

### Symptom
Flight Recorder reports showed sudden on-screen needle jerks ($\Delta \approx 6.0\text{ st}$ or $12\text{ st}$) in specific contexts:
1. At the onset of song phrases after a pause or break, where the needle suddenly jumped by an octave.
2. On consonant attacks ("s", "t", "ch", "k"), where raw pitch spiked to $\approx 80\text{ MIDI}$ ($830\text{ Hz}$) with low clarity ($0.49 - 0.55$).
3. False alarm logs where intentional melodic leaps (e.g. 4-st jump with clarity $\ge 0.89$) were flagged as glitches.

### Root Cause
1. **Narrow Upcoming Note Search Horizon (250ms)**: During phrase breaks, `upcomingNote` was only searched within $250\text{ms}$ of note start inside a line within $300\text{ms}$. When singing $400\text{ms}$ before a line, `refNote` was null, locking the needle to the previous phrase's offset (e.g. 60). At exactly $300\text{ms}$ before the line, `upcomingNote` appeared (pitch 5), flipping offset to 48 and causing a 12-semitone visual jerk.
2. **Sharp Tritone Branch-Cut Boundary**: `Math.round((filteredMidi - refNote.pitch) / 12)` flipped abruptly at the 6-semitone distance mark. Vocal micro-drift between 58.9 and 59.1 MIDI triggered immediate 12-semitone flips.
3. **Consonant Attack Bursts**: High-frequency fricative noise was evaluated by the voicing gate with clarity $< 0.70$. Because harmonic shift was not an exact ratio (12, 19.02, 24), raw 800 Hz noise passed through unfiltered.
4. **Flight Recorder Slew Sensitivity**: Slew rate acceleration to $6.0\text{ st/frame}$ meant clean intentional vocal jumps ($> 2.8\text{ st}$) triggered glitch alarms even when tracking genuine singing.

### Fix
1. **Long-Horizon Upcoming Note Search**:
   - `upcomingNote` searches the earliest upcoming note up to $8000\text{ms}$ ahead. During any break between lines, the singer's octave register is already pre-aligned to the upcoming phrase.
2. **Octave Selection with 3.0-Semitone Hysteresis Deadband**:
   - Candidate offset must be at least $3.0\text{ semitones}$ closer than the current offset before switching:
     ```typescript
     if (candDiff < currentDiff - 3.0) return candOffset;
     return currentOffset;
     ```
   - Completely eliminates tritone boundary flipping.
3. **Low-Clarity Consonant Spike Suppression**:
   - Any pitch jump $\ge 5.5\text{ st}$ during continuous voicing with clarity $< 0.75$ is recognized as unvoiced consonant noise and suppressed (`rawMidi = prevRawMidi`).
4. **Flight Recorder Intentional Leap Filter**:
   - When vocal clarity is high ($\ge 0.80$) and the needle movement matches the singer's voice jump within $\pm 1.8\text{ st}$, the event is recognized as valid melodic singing and not logged as a glitch.

---

## 12. Pointer-Bubble Synchronization & Smooth Note Onset After Short Breaks (Bug 10 Post-Mortem)

### Symptom
1. Bubbles filled correctly, but the visual needle pointer jumped around at a different vertical position (desynced from the capsule).
2. At the beginning of a new note following a short break or pause, the needle visibly snapped or teleported across several semitones in a single frame ($\Delta \approx 3 - 6\text{ st}$).

### Root Cause
1. **Modular Wrap vs Highway Offset Disconnect**: The scoring engine evaluated octave tolerance with `Math.abs(wrapSemitones(filteredMidi - note.pitch)) <= tolerance`, while the highway used a disconnected octave offset (`effectiveOffset`). If the singer sang in an adjacent octave, the bubble detected a match and filled neon, while the visual needle stayed in a different octave lane.
2. **Median Window Freeze & 3rd Frame Snap**: On vocal onset after silence (`!wasVoicing && isVoicing`), seeding `[rawMidi, rawMidi, rawMidi]` froze the median at the first attack transient for 2 frames (~33ms), then abruptly snapped to the true steady pitch on frame 3.
3. **Upcoming Note Recalculation in Gaps**: Prematurely referencing `upcomingNote` inside note gaps caused the engine to evaluate the upcoming note's offset against the singer's trailing pitch from the previous note. When note pitches differed (e.g. pitch $11 \to 0$ or $0 \to 11$), the offset toggled between 36, 48, and 60, rocketing or plunging the needle to the ceiling ($11.8$) or floor ($-3.4$) in empty space.
4. **Lack of Hysteresis on Octave Shifts**: Evaluating `Math.round((filteredMidi - note.pitch) / 12)` without hysteresis caused single-frame 12-semitone branch flips near the 6-semitone mark on subtle vocal tremor.
5. **Visible Snapping on Short Breaks**: `if (isPhraseOnset || isNewNoteTransition) smoothed = targetPitch;` snapped the needle in 0ms even if the break was brief ($40 - 60\text{ms}$) and the needle was still clearly visible on screen ($\text{curAlpha} \approx 0.40$).

### Fix
1. **Dominant Register Lock in Gaps**:
   - In note gaps (`currentActiveNote === null`), `effectiveOffset` holds steady at `lastLockedOffsetRef` (the singer's calibrated dominant register). It never evaluates upcoming notes in empty space, preserving continuous $1:1$ linear pitch movement with zero gap jumps.
2. **3.0-Semitone Hysteresis Deadband**:
   - Candidate octave shifts must be at least $3.0\text{ semitones}$ closer than the current register before switching:
     ```typescript
     if (candDist < curDist - 3.0) effectiveOffset = candOffset;
     ```
   - Locked for the entire duration of the active note.
3. **Gap Energy Gate**:
   - In note gaps (`activeNote === null`), require $\text{RMS} \ge 0.012$ to maintain voicing, instantly cutting off phantom voicing from trailing breath puffs.
4. **Immediate Median Filter Seeding**:
   - Initialized with `[rawMidi]` on onset, 2-sample average on frame 2, 3-sample median on frame 3. Eliminates the 2-frame attack freeze and snap.
5. **Invisible-Only Snap with Visible Glide**:
   - Snapping `smoothed = targetPitch` is restricted to when the needle was actually invisible (`prevAlpha <= 0.05`). If still visible after a short pause, the needle glides smoothly to the new note via the adaptive slew-rate limiter ($6.0\text{ st/frame}$), arriving cleanly in $\approx 25\text{ms}$ with zero teleportation.

---

## 13. System Architecture Audit & Elimination of Residual Needle Wiggles (Bug 11 Post-Mortem)

### System Architecture Audit: Rust DSP vs Frontend Highway
A thorough audit of the DSP and rendering boundary confirmed the separation of concerns:
- **Rust Backend (`encore-audio/input.rs`, `encore-core/src/pitch/mod.rs`)**:
  - CPAL capture runs at 48 kHz in chunks of 512 samples ($10.66\text{ms}$).
  - Soft limiter and MPM (McLeod Pitch Method) NSDF autocorrelation run in $< 0.1\text{ms}$ per packet.
  - Outputs pure physical acoustic measurements: fundamental frequency $f_0$, `raw_midi`, and autocorrelation peak `clarity`.
  - **Verdict**: Completely pure, zero visual bias, ultra-fast. Belongs strictly in Rust.
- **Frontend Highway (`GameplayView.tsx`)**:
  - Runs at monitor refresh rate (60 Hz or 120 Hz ProMotion via `requestAnimationFrame`).
  - Manages presentation: song note highway coordinate mapping, Retina HiDPI scaling, CSS viewport bounds, and visual magnetic snap-to lock.
  - **Verdict**: Presentation smoothing and snap-to belongs in Frontend Canvas because it depends on canvas layout and display refresh rate.

### Symptom
While bubble filling and phrase onsets were smooth and accurate, the teardrop pointer needle still experienced residual elastic "wiggles" or micro-tremors during steady singing.

### Root Cause
1. **Phase-Delayed Spring Oscillator (Primary Wiggle Culprit)**:
   The magnetic attraction filter used an exponential smoothing formula:
   $$\text{currentPull} = \text{prevPull} + (\text{targetPull} - \text{prevPull}) \times 0.35$$
   This delayed filter had a $40 - 60\text{ms}$ phase lag. Human vocal vibrato naturally oscillates at $5 - 6\text{ Hz}$ (period $\approx 180\text{ms}$). A $45\text{ms}$ delay corresponds to a $90^\circ - 180^\circ$ phase shift, transforming the magnetic attraction into an under-damped spring oscillator that resonated with and amplified vocal vibrato into visible wobble.
2. **120Hz ProMotion Packet Duplication**:
   On 120Hz MacBook displays, `renderCanvas` runs every $8.3\text{ms}$, while audio packets arrive every $10.66\text{ms}$. When no new packet arrived, the previous pitch was pushed into `rollingPitchesRef` a second time, skewing the 3-point median filter.
3. **Quadratic Dynamic Alpha Jitter**:
   $\alpha = 0.28 + 0.60 \times (\Delta / 1.6)^2$ was highly sensitive to minute frame-to-frame pitch jitter around $\Delta \approx 0.3 - 0.5\text{ st}$, causing rapid acceleration/deceleration.

### Fix
1. **Instantaneous Algebraic Hermite Snap-To ($0\text{ms}$ Phase Delay)**:
   Replaced the delayed stateful spring filter with an instantaneous, memoryless $C^1$-continuous Hermite smoothstep snap-to lock:
   ```typescript
   if (isVoicing && currentActiveNote) {
     const noteP = currentActiveNote.pitch;
     const dist = smoothed - noteP;
     const absDist = Math.abs(dist);
     if (absDist <= 1.20) {
       if (absDist <= 0.40) {
         displayPitch = noteP; // Rock-solid centerline lock inside hit window
       } else {
         const t = (absDist - 0.40) / 0.80;
         const smoothFactor = t * t * (3 - 2 * t);
         displayPitch = noteP + dist * smoothFactor;
       }
     }
   }
   ```
   Because this evaluation is purely algebraic and instantaneous ($0\text{ms}$ phase delay), physical resonance and oscillation are mathematically impossible.
2. **Timestamp Gating for Audio Packets**:
   Added `pitch.receivedAt` tracking via `lastProcessedPitchTimeRef`. `rollingPitchesRef` only accepts pushes when `isNewPacket` is true, preventing duplicate sample insertion on 120Hz ProMotion screens.
3. **Critically Damped Dynamic Alpha**:
   Replaced quadratic acceleration with a critically damped base ($\alpha = 0.30$) and smoothstep transition to $0.85$ on large intervals ($> 1.8\text{ st}$), yielding completely steady tracking during vibrato while maintaining rapid response on pitch jumps.

---

## 10. Architectural Decision: Song Library Storage & Unversioned Songs (2026-11-02)

1. **No Songs in Git**: The repository must never contain bundled songs, sample audio, MP3s, or versioned UltraStar charts. The `songs/` folder in the repository root is deprecated and removed from git history.
2. **Library in User Folder**: The default song library location is resolved in user space (`dirs::audio_dir()/Encore` or `<user_home>/Encore/songs`). Users configure their own folders via settings or config (`library_folders.json`).
3. **No Bundled Demo Songs**: The application does not auto-generate demo songs or write sample MP3s into user directories. If a directory is empty, the UI displays an empty library state with guidance on adding songs.
4. **Testing via Ephemeral Fixtures**: Dev harness, unit tests, and E2E WebDriver tests must never rely on committed repository songs. Instead, tests use `ENCORE_LIBRARY_DIR` pointing to an ephemeral test fixture directory (`target/test-songs`), generated on demand by `tools/dev-harness/test-library.ts` with minimal, synthetic, copyright-free audio. Such a run never opens the real `encore.db`: without `ENCORE_DATA_DIR`, `paths.rs` gives it a throwaway data folder.

---

## 11. Data Layer: SQLite Store, Song Identity & High-Performance Library Index

The persistent data architecture is implemented in the pure Rust crate `crates/encore-store` and backed by SQLite (`<app_data_dir>/encore.db`), managed without external runtime database dependencies using `rusqlite` with bundled SQLite.

### 11.1 Actor Thread Architecture & Concurrency
- **Single Connection behind MPSC Actor**: The SQLite connection is owned by a dedicated background worker thread communicating over an MPSC channel with synchronous oneshot response channels. This design eliminates SQLite mutex contention across async Tauri commands while ensuring serialization of disk writes.
- **WAL Mode & Busy Timeout**:
  - `PRAGMA journal_mode = WAL;` (Write-Ahead Logging for high read concurrency).
  - `PRAGMA foreign_keys = ON;` (Strict referential integrity).
  - `rusqlite::Connection::busy_timeout(Duration::from_secs(5));` (Prevents transient database locked errors).
- **Embedded Migrations**:
  - Numbered migration files (`migrations/0001_init.sql`, `migrations/0002_device_latencies.sql`) are compiled into the binary via `include_str!` and applied sequentially using `PRAGMA user_version`. Migrations are immutable and strictly appended.

### 11.2 Schema v1 Tables
- `settings`: Key-value JSON storage for typed application settings (`Settings` struct: volumes, defaults, difficulty, latency).
- `library_folders`: Monitored library root directories (`path` PK, `added_at`).
- `songs`: Primary song records with internal UUID `id`, `notes_fingerprint`, `meta_key`, parsed UltraStar metadata headers, media paths, status (`ok`, `missing`, `duplicate`), and `duplicate_of`.
- `songs_fts`: SQLite FTS5 virtual table indexing `title`, `artist`, and `lyrics` using the `unicode61 remove_diacritics 2` tokenizer for accent-insensitive search.
- `songs_trigram`: SQLite FTS5 trigram virtual table indexing `title` and `artist` for rapid substring queries.
- `mics` & `device_latencies`: Persisted hardware mic registry and calibrated per-device latencies.
- `favorites`, `song_prefs`, `scores`: User favorites, song-level transposition preferences, play counts, and round scoring records.

### 11.3 Song Identity & Rescan Matching Engine
Every version of a song (solo, duet, different creator chart) is treated as a distinct entity with its own internal UUID `id`. Identity must survive file renames, folder moves, tag edits, and operating system line ending changes:

- **Musical Content Fingerprint (`notes_fingerprint`)**:
  - A SHA-256 hash computed strictly over normalized musical content: note types, start beats, lengths, pitches, syllable text across all song parts, BPM, and GAP.
  - Header text, file names, parent folders, text encoding (UTF-8 / ISO-8859-1), and line endings (`\r\n` vs `\n`) are completely ignored.
- **Metadata Fallback (`meta_key`)**:
  - Lowercased, whitespace-collapsed `artist|title|edition|part_count` string used exclusively as a fallback hint when chart content and file path both change simultaneously.

#### Rescan Matching Precedence:
When rescanning library folders, files are matched to existing database records according to the following 6 precedence rules:

| Case | Match Condition | Result |
| :--- | :--- | :--- |
| 1. Unchanged | Same `txt_path` and `txt_mtime` | Retains existing ID, skips reparsing. |
| 2. Edited in place | Same `txt_path`, modified `txt_mtime` | Retains existing ID, updates fingerprint and metadata. |
| 3. Moved / Renamed | New path, `notes_fingerprint` matches a vanished song | Re-links existing ID, updates `txt_path` and `folder`. |
| 4. Moved & Edited | New path, new fingerprint, exactly **one** vanished song with matching `meta_key` | Re-links existing ID, updates path and fingerprint. |
| 5. New / Ambiguous | No unambiguous match found | Inserts as new song ID; ambiguous charts are never merged. |
| 6. Duplicate Copies | Multiple files with identical `notes_fingerprint` | Primary copy selected by earliest `added_at`, shortest `txt_path`, then lexical tie-break; duplicate flagged with `duplicate_of`. |

- **30-Day Missing Retention**: Songs whose files disappear remain flagged as `status = 'missing'` for 30 days before deletion. If an external drive or folder is reconnected within 30 days, scores and preferences are automatically restored without loss.

### 11.4 Query API & High-Performance Indexing
- **`library_query`**:
  - Returns paginated `{ songs: SongSummary[], total }`.
  - Shelves: `all`, `favorites`, `recent` (last 30 played), `new` (added in last 14 days), `duets`, `never_sung`, `decade:<year>`, `genre:<g>`, `language:<l>`.
  - Sorts: `title`, `artist`, `year`, `added`, `most_sung`.
- **Search Architecture (`SearchIndex`)**:
  - Matches word starts, prefixes, and trigram substrings in titles/artists, plus full words in lyrics.
  - Returns matched field (`title`, `artist`, or `lyrics`) along with a context snippet highlighting the match.
- **Measured Benchmarks (`crates/encore-store/tests/library_perf.rs`)**:
  - Cold scan of 10,000 songs: **2.50 s** (requirement: < 10 s).
  - Incremental rescan with zero changes: **549 ms** (requirement: < 1 s).
  - Query latency for any 50-song page: **3.09 ms – 7.07 ms** (requirement: < 50 ms).

---

## 14. Key Change: Pitch Shifting with Signalsmith Stretch (2026-11-07)

### Symptom
Changing the key made songs sound warbly, "underwater" and dull.

### Root Cause
The hand-written phase vocoder in `encore-audio/src/pitch_shift.rs` used a 2048-sample window (about 43 ms, 21–23 Hz bins). Chord tones and bass partials sit closer than that, so they shared bins and beat against each other. Measured on a chord with harmonics shifted ±3 semitones: only 8–10 dB of signal over artefacts (a lone sine: about 79 dB). Smaller faults added to it: frames mapped start-to-start instead of centre-to-centre (output 2–5 ms off, growing with the shift); one peak map shared by backing and vocal stem; Catmull-Rom resampling with no anti-aliasing (−2.5 dB at 15 kHz, aliasing on upward shifts).

### Fix
Key changes use [Signalsmith Stretch](https://signalsmith-audio.co.uk/code/stretch/) (MIT), vendored in `crates/encore-stretch` and compiled with `cc` only. Its crates.io wrapper runs `bindgen`, which needs libclang on every build machine. It was chosen by listening to A/B renders of real songs against the old shifter and a fixed version of it. No pure-Rust option was usable: `cute-dsp`'s Signalsmith port is a stub, `pitch_shift` uses an even smaller window, and `timestretch` dropped steady tones above about 8 kHz in tests and handles only 1–2 channels.

`pitch_shift.rs` keeps its API. Output frame `i` is input frame `i` transposed, using the library's own `exact()` alignment: the first `input_latency` frames go in as pre-roll, the first `output_latency` output frames are dropped, and `input_latency` frames of silence flush the tail. Backing and vocal stem get one instance each, with the same latency, so they stay aligned.

### Rules
- After about 0.25 s of exact digital silence inside one `process` call, Signalsmith passes input straight through and restarts its phases when sound returns. Output then depends on chunk size in phase only, not timing (`test_sound_after_digital_silence_stays_on_time`).
- Formant preservation is available (`setFormantSemitones(…, compensate_pitch)`), but it is not wired up yet.

