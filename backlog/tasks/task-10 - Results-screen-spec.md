---
id: TASK-10
title: Results screen spec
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
ordinal: 10000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Owner:** product owner · **Creates:** the implementation ticket and its subtasks, when approved. Must settle card layout for 1–8 slots, duets, personal best rules and highlight, "add a name" flow, actions.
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
Draft notes from the retired placeholder TASK-14, "Results screen". The spec decides; these are only what was known before it.

**Waits for:** TASK-10 (the Results spec (TASK-10)), TASK-4 (final result + persistence), TASK-3 · **Size:** medium.

**What we know:** one `ResultCard` per mic slot (rank, singer, difficulty badge, score, rating word, stats, personal-best highlight); duets grouped by part with a combined duet score; actions *Back to library* (focus on the song just sung) and *Sing again* (Get Ready with the same setup); anonymous singers get "Add a name to keep this score"; "Save as profile" is Phase 5. Loads the result by id from TASK-4. Deletes `ResultsView`.

**Expected components** (the spec's list is final)

| Component | Note |
| --- | --- |
| `ResultCard` | Rank, singer, difficulty badge, score, rating word, stats, personal-best highlight. |

Draft outcomes:
- Results is built from its approved spec with one card per mic slot
- ResultsView is deleted
<!-- SECTION:NOTES:END -->
