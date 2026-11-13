---
id: doc-20
title: Legacy Ready Lobby
type: other
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
tags:
  - legacy
---
# Screen Spec: Theatrical Ready Lobby 🎭🎤

> Replaced by the [Get Ready spec](../doc-29%20-%20Get-Ready-Screen-Spec.md) (approved 2026-11-09). `ReadyLobbyScreen.tsx` was deleted in bd-p2.28.7 now that Get Ready is rebuilt on After Hours. This document is retained for historical engineering reference.

The Ready Lobby (`ReadyLobbyScreen.tsx`, deleted in bd-p2.28.7) was the pre-show staging area where singers configure their profiles, verify microphone levels, choose difficulty/octaves, and initiate the performance.

---

## 1. Visual Layout & Structure

* **Theatrical Backdrop**:
  * Full-screen staging takeover with darkened Royal Indigo gradient and subtle ambient pulse.
  * Large song header displaying cover art, high-contrast title, artist, year, and genre tags.
* **Singer Matchup Cards**:
  * **Singer 1 (Cyan)** & **Singer 2 (Pink)** matchup cards.
  * Live VU audio level meter pulsing in real-time to singer voice input.
  * Real-time pitch detector feedback ("Sing to test mic...").
* **Custom Console Steppers**:
  * Player profile selector (`< Guest / Tim / Singer >`).
  * Microphone device assignment (`< Mic 1: USB Audio Device >`).
  * Pitch difficulty stepper (`< Casual / Normal / Strict >`).
  * Key Transpose stepper (`< 0 Semitones >`).
  * Strict prohibition: Zero unstyled native `<select>` dropdowns.
* **Primary Call-to-Action**:
  * Large, pulsating glowing CTA button: `START PERFORMANCE (A / ENTER)`.

---

## 2. Navigation & Gamepad State Machine

* **100% Directional Traversal**:
  * <kbd>↑</kbd> / <kbd>↓</kbd> (D-Pad / Left Stick): Moves focus vertically between Singer 1 settings, Singer 2 settings, and the Start CTA.
  * <kbd>←</kbd> / <kbd>→</kbd>: Adjusts stepper values (changes player, mic, difficulty, key shift).
  * <kbd>Enter</kbd> / Gamepad <kbd>A</kbd>:
    * If focused on CTA: Starts match countdown.
    * If focused on a stepper: Confirms setting or toggles dropdown.
  * <kbd>Esc</kbd> / Gamepad <kbd>B</kbd>: Cancels and returns to Song Browser.
* **Controller Hints**:
  * Bottom hint bar displays: `A: Start`, `B: Back`, `D-Pad: Navigate`, `←/→: Adjust`.
