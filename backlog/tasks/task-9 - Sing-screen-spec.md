---
id: TASK-9
title: Sing screen spec
status: To Do
assignee:
  - human
created_date: '2026-11-04T14:04:00Z'
updated_date: '2026-11-05T19:48:00Z'
labels:
  - spec
milestone: m-2
dependencies: []
documentation:
  - backlog/docs/process/doc-4 - Spec-Process.md
  - backlog/docs/screens/doc-7 - Screen-Spec-Template.md
  - backlog/docs/product/doc-1 - UX-Concept.md
type: docs
ordinal: 9000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Owner:** product owner · **Creates:** the implementation ticket and its subtasks, when approved. Must settle lane and lyric layout for 1 / 2 / 3+ parts and 1 / 4 / 8 mics, score bar, skip intro, pause menu, auto-pause copy, and what the highway draws from Rust events (the event shape from TASK-1/TASK-4 is the input here, so writing it after TASK-1 lands is easiest). Also whether combo and line-rating rules change from today's.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Spec is a Backlog document under screens/ from the Screen Spec Template that lists its design-system components and the data it needs from Rust
- [ ] #2 Product owner has approved it: the document carries the approved tag and an approved status line with the date
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 Follow-up tickets exist, fully briefed, with subtasks, dependencies and references, and are on main
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Draft notes from the retired placeholder TASK-13, "Sing and Pause screens". The spec decides; these are only what was known before it.

**Waits for:** TASK-9 (the Sing spec (TASK-9)), TASK-1, TASK-4, TASK-3 (`Overlay` for the pause menu) · **Size:** large.

**What we know**

- A highway renderer that only draws Rust events: one lane per part, a needle per mic in its mic color, lyrics (current line filling, next dimmed, countdown in long gaps, "Skip intro" over 10 s), slim score bar (one card per active mic), line ratings near the lane. Existing components: `ScoreCard`, `PitchLane`, `LyricLine`, `Menu`; the spec says what changes.
- Pause: Resume, Restart, Key (applies on resume, restarts the current line), Guide vocal volume, End song → results, Quit to library (confirm). Back and Menu resume with a 3 s count-in. Auto-pause on mic loss or device failure (walkthrough E: "Mic 2 disconnected …" → Continue → "not scored"). Mic loss comes from `mics_changed` status `missing`.
- Deletes `GameplayView` and with it the `aurakaraoke_highway_layout` `localStorage` key. Invariant 6.2.5 (HiDPI canvas) applies to the new renderer.
- Layouts tested for 1 / 2 / 3+ parts and 1 / 4 / 8 mics.

**Components:** `ScoreCard`, `PitchLane`, `LyricLine` and `Menu` exist; the spec says what changes.

Draft outcomes:
- The highway renderer only draws Rust events with lanes per part and lyrics and a score bar
- The pause menu and auto-pause on mic loss work
- GameplayView and the aurakaraoke_highway_layout localStorage key are deleted
- Layouts are tested for 1 and 2 and 3+ parts and 1 and 4 and 8 mics
<!-- SECTION:NOTES:END -->
