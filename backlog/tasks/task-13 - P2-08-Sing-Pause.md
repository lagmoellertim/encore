---
id: TASK-13
title: 'P2-08: Sing + Pause'
status: To Do
assignee:
  - agent
created_date: '2026-11-04T14:04:00Z'
labels:
  - phase-2
dependencies:
  - TASK-9
  - TASK-1
  - TASK-4
  - TASK-3
ordinal: 13000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Roadmap:** 2.7

**Waits for:** S-03 (`singing.md`), P2-01, P2-02, P2-04 (`Overlay` for the pause menu) · **Size:** large.

**What we know**

- A highway renderer that only draws Rust events: one lane per part, a needle per mic in its mic color, lyrics (current line filling, next dimmed, countdown in long gaps, "Skip intro" over 10 s), slim score bar (one card per active mic), line ratings near the lane. Existing components: `ScoreCard`, `PitchLane`, `LyricLine`, `Menu`; the spec says what changes.
- Pause: Resume, Restart, Key (applies on resume, restarts the current line), Guide vocal volume, End song → results, Quit to library (confirm). Back and Menu resume with a 3 s count-in. Auto-pause on mic loss or device failure (walkthrough E: "Mic 2 disconnected …" → Continue → "not scored"). Mic loss comes from `mics_changed` status `missing`.
- Deletes `GameplayView` and with it the `aurakaraoke_highway_layout` `localStorage` key. Invariant 6.2.5 (HiDPI canvas) applies to the new renderer.
- Layouts tested for 1 / 2 / 3+ parts and 1 / 4 / 8 mics.
<!-- SECTION:DESCRIPTION:END -->
