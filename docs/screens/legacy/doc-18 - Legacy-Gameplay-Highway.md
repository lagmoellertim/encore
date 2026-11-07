---
id: doc-18
title: Legacy Gameplay Highway
type: other
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
tags:
  - legacy
---
# Screen Spec: Gameplay Note Highway 🎤⚡

> Replaced by the [Sing spec](../doc-26%20-%20Sing-Screen-Spec.md). `GameplayView.tsx` was deleted in bd-p2.23.9. This document is retained for historical engineering reference.

The Gameplay Highway (`GameplayView.tsx`) was the core singing experience where the 60/120 FPS Retina Canvas rendered note tubes, real-time vocal pitch needles, lyrics, score multipliers, and party particle effects.

---

## 1. Visual Layout & Elements

* **Master Backdrop (`VideoCanvas.tsx` / `AmbientBackdrop.tsx`)**:
  * Background video streaming hardware MJPEG frames from FFmpeg synchronized via `videogap`.
  * Fallback to silky ambient gradient backdrop if no video file is present.
* **The Note Highway Canvas**:
  * Full-width HTML5 canvas rendered at native Retina resolution (`dpr = window.devicePixelRatio`).
  * Note tubes (Standard notes, Golden notes, Freestyle, Rap).
  * Smooth continuous visual needle tracking the singer's pitch.
  * Particle emitters firing spark/glow bursts when hitting notes with precision.
* **Lyrics Display**:
  * Two-line rolling lyrics display with syllable-level highlighting synchronized with audio playback ticks.
* **Top Game Bar / HUD**:
  * Live score counter, combo streak counter, flame multipliers, and performance crown indicators.
  * Song title and artist with progress bar (`PlaybackProgressBar.tsx`).
* **In-Game Diagnostics HUD (<kbd>D</kbd>)**:
  * Real-time metrics panel: Raw MIDI, Note Name, Pitch Drift, Clarity %, RMS Energy.
  * 3-Second rolling pitch oscilloscope (Target note in amber, visual needle in cyan).
  * Glitch Flight Recorder capturing sudden pitch jerks ($\ge 2.8\text{ semitones}$).

---

## 2. DSP & Pitch Invariants (Strict)

When modifying `GameplayView.tsx` or audio processing, you must strictly follow the core DSP invariants from `AGENTS.md` and [Architecture and Learnings](../../engineering/doc-10%20-%20Architecture-and-Learnings.md):

1. **Continuous Linear Pitch Projection**:
   * `targetPitch = filteredMidi - baseOffset`.
   * **Never** use modular arithmetic (`% 12`) to wrap pitch to note tubes. Modular wrapping creates a severe 12-semitone branch cut flip.
2. **Dominant Register Voting**:
   * Only calibrate `baseOffset` when `isVoicing` is true, an `activeNote` is playing, and `clarity >= 0.70`.
   * Never calibrate on silence, plosives, or intro music.
3. **Plosive Breath Filter Floor**:
   * Reject `rawMidi < 38.0` ($< 75\text{ Hz}$).
4. **Hardware Latency Delay Compensation**:
   * Always subtract `micLatencyMs` when querying active notes: `micLocalMs = localMs - micLatencyMs`.
5. **Retina / HiDPI Canvas Scaling**:
   * `canvas.width = rect.width * dpr`, followed by `ctx.scale(dpr, dpr)`. All drawing logic operates in CSS pixels.

---

## 3. Hotkeys & Controls

| Control | Key | Function |
| :--- | :--- | :--- |
| **Pause / Resume** | <kbd>Space</kbd> / <kbd>Esc</kbd> / Gamepad <kbd>Start</kbd> | Toggle match pause overlay |
| **Exit Song** | <kbd>Esc</kbd> (when paused) / Gamepad <kbd>B</kbd> | Return to Song Browser |
| **Toggle Telemetry HUD** | <kbd>D</kbd> | Open/close live pitch oscilloscope and flight recorder |
| **Voice Debug Recorder** | <kbd>F9</kbd> | Record 5s uncompressed 48 kHz WAV (`debug_singing.wav`) + dump trace (`debug_pitch_trace.json`) |
| **Mic Volume / Monitor** | <kbd>[</kbd> / <kbd>]</kbd> | Step singer microphone monitor playback volume |
| **Vocal Track Volume** | <kbd>-</kbd> / <kbd>=</kbd> | Step backing track lead vocal volume (karaoke attenuation) |
