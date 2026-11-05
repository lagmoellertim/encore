---
id: TASK-13
title: Sing and Pause screens
status: To Do
assignee:
  - agent
created_date: '2026-11-04T14:04:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - ui
  - pitch
  - needs-brief
milestone: m-2
dependencies:
  - TASK-9
  - TASK-1
  - TASK-4
  - TASK-3
documentation:
  - backlog/docs/design/doc-5 - UI-UX-Guidelines.md
  - backlog/docs/design/doc-6 - Design-System.md
  - backlog/docs/product/doc-1 - UX-Concept.md
  - backlog/docs/engineering/doc-10 - Architecture-and-Learnings.md
type: feature
ordinal: 13000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Waits for:** TASK-9 (the Sing spec (TASK-9)), TASK-1, TASK-4, TASK-3 (`Overlay` for the pause menu) · **Size:** large.

**What we know**

- A highway renderer that only draws Rust events: one lane per part, a needle per mic in its mic color, lyrics (current line filling, next dimmed, countdown in long gaps, "Skip intro" over 10 s), slim score bar (one card per active mic), line ratings near the lane. Existing components: `ScoreCard`, `PitchLane`, `LyricLine`, `Menu`; the spec says what changes.
- Pause: Resume, Restart, Key (applies on resume, restarts the current line), Guide vocal volume, End song → results, Quit to library (confirm). Back and Menu resume with a 3 s count-in. Auto-pause on mic loss or device failure (walkthrough E: "Mic 2 disconnected …" → Continue → "not scored"). Mic loss comes from `mics_changed` status `missing`.
- Deletes `GameplayView` and with it the `aurakaraoke_highway_layout` `localStorage` key. Invariant 6.2.5 (HiDPI canvas) applies to the new renderer.
- Layouts tested for 1 / 2 / 3+ parts and 1 / 4 / 8 mics.

**Components:** `ScoreCard`, `PitchLane`, `LyricLine` and `Menu` exist; the spec says what changes.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The highway renderer only draws Rust events with lanes per part and lyrics and a score bar
- [ ] #2 The pause menu and auto-pause on mic loss work
- [ ] #3 GameplayView and the aurakaraoke_highway_layout localStorage key are deleted
- [ ] #4 Layouts are tested for 1 and 2 and 3+ parts and 1 and 4 and 8 mics
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 pnpm verify passes
- [ ] #2 Platform checklist in the Platforms doc is walked
- [ ] #3 UI work: the full app is exercised through the dev harness and the Definition of Done in the UI/UX Guidelines doc is walked
- [ ] #4 Final summary records what landed and any deviations and measurements and follow-ups
- [ ] #5 Ticket is marked Done in the same conventional commit as its code and that commit names only your own paths
<!-- DOD:END -->
