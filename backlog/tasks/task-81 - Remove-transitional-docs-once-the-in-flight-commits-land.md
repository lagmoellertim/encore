---
id: TASK-81
title: Remove transitional docs once the in-flight commits land
status: To Do
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
labels:
  - docs
milestone: m-2
dependencies:
  - TASK-2
  - TASK-3
documentation:
  - backlog/docs/design/doc-6 - Design-System.md
type: chore
ordinal: 16500
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The commits for TASK-2 and TASK-3 are not on main yet and edit docs/DESIGN_SYSTEM.md, docs/roadmap/PHASE_2.md and docs/roadmap/PHASE_2_BACKLOG.md. Those three files stayed behind as superseded stubs so the commits still merge cleanly when the rest of the knowledge moved to Backlog.md (see decision-24).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The edits the TASK-3 commit made to docs/DESIGN_SYSTEM.md are ported to the Design System doc
- [ ] #2 docs/DESIGN_SYSTEM.md and docs/roadmap/PHASE_2.md and docs/roadmap/PHASE_2_BACKLOG.md are deleted and docs/ is gone
- [ ] #3 TASK-2 and TASK-3 carry their findings in their final summaries
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 pnpm verify passes
- [ ] #2 Platform checklist in the Platforms doc is walked
- [ ] #3 UI work: the full app is exercised through the dev harness and the Definition of Done in the UI/UX Guidelines doc is walked
- [ ] #4 Final summary records what landed and any deviations and measurements and follow-ups
- [ ] #5 Ticket is marked Done in the same conventional commit as its code and that commit names only your own paths
<!-- DOD:END -->
