---
id: doc-22
title: Legacy Settings Console
type: other
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
tags:
  - legacy
---
# Screen Spec: Settings Console Deck ⚙️🎛️

> [!NOTE]
> **Replaced by the [Settings spec](../doc-27%20-%20Settings-Screen-Spec.md)** (approved 2026-11-07). `ConsoleSettingsDeck.tsx` was deleted in bd-p2.26.9. This document is retained for historical engineering reference.

The Settings Console (`ConsoleSettingsDeck.tsx`) provided a 10-foot TV-optimized hardware control center for audio calibration, microphone routing, latency tuning, and song library management.

---

## 1. Visual Layout & Structure

* **Two-Pane Console Layout**:
  * **Left Navigation Rail**:
    * Categories: `Microphones`, `Players`, `Song Library`, `Latency & Calibration`, `Gameplay`, `Controls`. *(Historical note: `Vocal FX` and `Echo Canceller` were removed in Phases 0.10 and 0.11).*
    * Vertical navigation with radiant focus ring and active indicator.
  * **Right Interactive Deck**:
    * Contextual controls matching the selected category.
* **Key Category Modules**:
  * **Microphones (`mics`)**: Hardware device picker, channel routing, live VU test meter. *(Mic monitoring and vocal FX were removed in bd-p0.11).*
  * *(Historical note: Vocal FX (`vocalfx`) and Echo Canceller (`echo`) were removed in Phases 0.10 and 0.11).*
  * **Latency Calibration (`latency`)**: Stepper for hardware mic input delay ($0 - 200\text{ms}$) with visual sync guide.
  * **Song Library (`library`)**: Folder manager, directory picker, library re-indexing.

---

## 2. Navigation & Gamepad State Machine

* **Zone Traversal**:
  * <kbd>↑</kbd> / <kbd>↓</kbd> on Left Rail: Cycles through settings categories.
  * <kbd>→</kbd> (Right) or <kbd>Enter</kbd> / <kbd>A</kbd>: Steps focus into the Right Interactive Deck.
  * <kbd>←</kbd> (Left) or <kbd>Esc</kbd> / <kbd>B</kbd>: Steps focus back from the Right Deck to the Left Rail.
* **Control Adjustment**:
  * <kbd>←</kbd> / <kbd>→</kbd> on Steppers: Increments/decrements values (latency ms, volume %, transposition).
  * <kbd>Enter</kbd> / <kbd>A</kbd> on Buttons: Triggers actions (add folder, calibrate room echo, soundcheck).
* **Exit**:
  * Pressing <kbd>Esc</kbd> / <kbd>B</kbd> while on the Left Rail returns directly to the Song Browser.
