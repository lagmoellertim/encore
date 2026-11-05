---
id: doc-21
title: Legacy Results Screen
type: other
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T14:34:00Z'
tags:
  - legacy
---
# Screen Spec: Results Screen 🏆🎉

The Results Screen (`ResultsView.tsx`) appears immediately following a completed song, presenting performance stats, pitch accuracy breakdown, high score records, and celebratory confetti.

---

## 1. Visual Layout & Structure

* **Celebratory Header**:
  * Dynamic confetti burst (`canvas-confetti`) triggered on entry.
  * Song summary: cover art, title, and artist.
* **Score & Stats Breakdown**:
  * Large numerical score counter (out of 10,000 points).
  * Pitch accuracy percentage and hit rating (e.g. "Flawless", "Great", "Good").
  * Combo streak tally and golden note bonus points.
  * In multiplayer matches: side-by-side comparison of Singer 1 vs Singer 2 with crown awarded to the winner.
* **Action CTAs**:
  * `Back to Library` (<kbd>Esc</kbd> / Gamepad <kbd>B</kbd>).
  * `Sing Again` (<kbd>R</kbd> / Gamepad <kbd>X</kbd> / <kbd>Enter</kbd>).

---

## 2. Navigation & Gamepad State Machine

* **Default Focus**:
  * Cursor defaults to `Sing Again` button for instant replayability.
* **Directional Traversal**:
  * <kbd>←</kbd> (Left): Focuses `Back to Library`.
  * <kbd>→</kbd> (Right): Focuses `Sing Again`.
  * <kbd>Enter</kbd> / Gamepad <kbd>A</kbd>: Executes currently focused action.
  * <kbd>Esc</kbd> / Gamepad <kbd>B</kbd>: Immediate return to Library.
  * <kbd>R</kbd> / Gamepad <kbd>X</kbd>: Immediate replay shortcut.
