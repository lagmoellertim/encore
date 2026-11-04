---
id: TASK-15
title: 'Phase 2 exit: walkthroughs and legacy cleanup'
status: To Do
assignee:
  - agent
created_date: '2026-11-04T14:04:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - ui
  - needs-brief
milestone: m-2
dependencies:
  - TASK-11
  - TASK-12
  - TASK-13
  - TASK-14
documentation:
  - backlog/docs/product/doc-1 - UX-Concept.md
type: chore
ordinal: 15000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Waits for:** TASK-11 … TASK-14 · **Size:** small to medium.

**What we know (the phase's done-when):** concept walkthroughs A, C and E work with pad, keyboard and mouse alone, with 1, 2 and 4 mics, and a fake-mic e2e test sings a song and checks the score. Cleanup that falls due here: remove the four core-loop routes from `LegacyScreenRouter` (only `settings` → `ConsoleSettingsDeck` stays until Phase 4), delete `aura_players` from `localStorage` and the `AGENTS.md` allow-list if no legacy screen reads it any more, retire `hooks/useGameInput.ts` if nothing uses it, archive the superseded screen spec documents (doc-12, doc-13, doc-14, doc-15), update `AGENTS.md` §7.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Concept walkthroughs A and C and E work with pad and keyboard and mouse alone with 1 and 2 and 4 mics
- [ ] #2 A fake-mic e2e test sings a song and checks the score
- [ ] #3 The four core-loop routes are gone from LegacyScreenRouter and only settings stays until Phase 4
- [ ] #4 Superseded screen spec documents for the rebuilt screens are archived with backlog doc archive
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 pnpm verify passes
- [ ] #2 Platform checklist in the Platforms doc is walked
- [ ] #3 UI work: the full app is exercised through the dev harness and the Definition of Done in the UI/UX Guidelines doc is walked
- [ ] #4 Final summary records what landed and any deviations and measurements and follow-ups
- [ ] #5 Ticket is marked Done in the same conventional commit as its code and that commit names only your own paths
<!-- DOD:END -->
