---
id: TASK-15
title: 'P2-10: Phase 2 exit: walkthroughs and legacy cleanup'
status: To Do
assignee:
  - agent
created_date: '2026-11-04T14:04:00Z'
labels:
  - phase-2
dependencies:
  - TASK-11
  - TASK-12
  - TASK-13
  - TASK-14
ordinal: 15000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Waits for:** P2-06 … P2-09 · **Size:** small to medium.

**What we know (the phase's done-when, ROADMAP):** concept walkthroughs A, C and E work with pad, keyboard and mouse alone, with 1, 2 and 4 mics, and a fake-mic e2e test sings a song and checks the score. Cleanup that falls due here: remove the four core-loop routes from `LegacyScreenRouter` (only `settings` → `ConsoleSettingsDeck` stays until Phase 4), delete `aura_players` from `localStorage` and the `AGENTS.md` allow-list if no legacy screen reads it any more, retire `hooks/useGameInput.ts` if nothing uses it, delete the superseded `docs/screens/{song_select,search,whos_singing,singing}.md`, update `AGENTS.md` §7 and the phase status lines.
<!-- SECTION:DESCRIPTION:END -->
