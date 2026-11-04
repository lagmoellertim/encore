---
id: TASK-6
title: 'P2-05: Mic ring palette'
status: To Do
assignee:
  - agent
created_date: '2026-11-04T14:03:00Z'
labels:
  - phase-2
dependencies:
  - TASK-5
ordinal: 6000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Roadmap:** 2.4

**Waits for:** D-01 · **Size:** small.

**What we know:** the `mic-1 … mic-8` tokens in `design-system/tokens.json` become ~12 named ring colors (red, blue, green, yellow, orange, purple, pink, cyan, white, grey, mint, magenta), clearly apart from lime (focus), gold (reward) and warning amber (S1.0). `micColor()` (`design-system/lib.ts` l. 175) takes the mic's palette key instead of its number. The registry already stores a color per mic (`Mic.color`, `mic_set_color`); new mics get a key no other mic uses. Past 12 mics colors may repeat; the number always shows.

**Brief (draft):** add the palette tokens from D-01 to `tokens.json` (regenerate tokens), switch `micColor` and every caller to palette keys, make `mic_add` preselect an unused key in Rust, migrate nothing (old data may be dropped per the persistence decision), update the gallery and `DESIGN_SYSTEM.md`.
<!-- SECTION:DESCRIPTION:END -->
