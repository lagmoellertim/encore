---
id: TASK-14
title: Results screen
status: To Do
assignee:
  - agent
created_date: '2026-11-04T14:04:00Z'
updated_date: '2026-11-04T14:34:00Z'
labels:
  - ui
  - scoring
  - needs-brief
milestone: m-2
dependencies:
  - TASK-10
  - TASK-4
  - TASK-3
documentation:
  - backlog/docs/design/doc-5 - UI-UX-Guidelines.md
  - backlog/docs/design/doc-6 - Design-System.md
  - backlog/docs/product/doc-1 - UX-Concept.md
type: feature
ordinal: 14000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Waits for:** TASK-10 (the Results spec (TASK-10)), TASK-4 (final result + persistence), TASK-3 · **Size:** medium.

**What we know:** one `ResultCard` per mic slot (rank, singer, difficulty badge, score, rating word, stats, personal-best highlight); duets grouped by part with a combined duet score; actions *Back to library* (focus on the song just sung) and *Sing again* (Get Ready with the same setup); anonymous singers get "Add a name to keep this score"; "Save as profile" is Phase 5. Loads the result by id from TASK-4. Deletes `ResultsView`.

**Expected components** (the spec's list is final)

| Component | Note |
| --- | --- |
| `ResultCard` | Rank, singer, difficulty badge, score, rating word, stats, personal-best highlight. |
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Results is built from its approved spec with one card per mic slot
- [ ] #2 ResultsView is deleted
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 pnpm verify passes
- [ ] #2 Platform checklist in the Platforms doc is walked
- [ ] #3 UI work: the full app is exercised through the dev harness and the Definition of Done in the UI/UX Guidelines doc is walked
- [ ] #4 Final summary records what landed and any deviations and measurements and follow-ups
- [ ] #5 Ticket is marked Done in the same conventional commit as its code and that commit names only your own paths
<!-- DOD:END -->
