---
id: TASK-6
title: Mic ring palette
status: To Do
assignee:
  - agent
created_date: '2026-11-04T14:03:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - ui
  - design
  - needs-brief
milestone: m-2
dependencies:
  - TASK-5
documentation:
  - backlog/docs/design/doc-6 - Design-System.md
type: feature
ordinal: 6000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Waits for:** TASK-5 · **Size:** small.

**What we know:** the `mic-1 … mic-8` tokens in `design-system/tokens.json` become ~12 named ring colors (red, blue, green, yellow, orange, purple, pink, cyan, white, grey, mint, magenta), clearly apart from lime (focus), gold (reward) and warning amber ([Input Map and Domain Model](../docs/product/doc-3%20-%20Input-Map-and-Domain-Model.md)). `micColor()` (`design-system/lib.ts` l. 175) takes the mic's palette key instead of its number. The registry already stores a color per mic (`Mic.color`, `mic_set_color`); new mics get a key no other mic uses. Past 12 mics colors may repeat; the number always shows.

**Brief (draft):** add the palette tokens from TASK-5 to `tokens.json` (regenerate tokens), switch `micColor` and every caller to palette keys, make `mic_add` preselect an unused key in Rust, migrate nothing (old data may be dropped per the persistence decision), update the gallery and [Design System](../docs/design/doc-6%20-%20Design-System.md).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The palette tokens are in tokens.json and regenerated
- [ ] #2 micColor and every caller use palette keys
- [ ] #3 mic_add preselects an unused key in Rust
- [ ] #4 The gallery and the Design System doc are updated
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 pnpm verify passes
- [ ] #2 Platform checklist in the Platforms doc is walked
- [ ] #3 UI work: the full app is exercised through the dev harness and the Definition of Done in the UI/UX Guidelines doc is walked
- [ ] #4 Final summary records what landed and any deviations and measurements and follow-ups
- [ ] #5 Ticket is marked Done in the same conventional commit as its code and that commit names only your own paths
<!-- DOD:END -->
