---
id: TASK-11
title: Library screen
status: To Do
assignee:
  - agent
created_date: '2026-11-04T14:04:00Z'
updated_date: '2026-11-05T19:35:00Z'
labels:
  - ui
  - library
milestone: m-2
dependencies:
  - TASK-7
  - TASK-3
references:
  - backlog/docs/screens/references/library
documentation:
  - backlog/docs/screens/doc-24 - Library-Screen-Spec.md
type: feature
ordinal: 11000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The first version of the Library, built from its approved spec, doc-24. The work is in its subtasks, and their dependencies set the order. Search and the empty, scanning and broken-song states get their proper designs later, in TASK-83 and TASK-84. Until then the spec's States section says what to do.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The Library matches doc-24 and its references, and is the first product route on Stage
- [ ] #2 SongSelectionStage is deleted, and search still works through QuickJumpOverlay on the new route
- [ ] #3 pnpm capture library reports no measured problems
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 pnpm verify passes
- [ ] #2 Platform checklist in the Platforms doc is walked
- [ ] #3 UI work: the full app is exercised through the dev harness and the Definition of Done in the UI/UX Guidelines doc is walked
- [ ] #4 Final summary records what landed and any deviations and measurements and follow-ups
- [ ] #5 Ticket is marked Done in the same conventional commit as its code and that commit names only your own paths
<!-- DOD:END -->
