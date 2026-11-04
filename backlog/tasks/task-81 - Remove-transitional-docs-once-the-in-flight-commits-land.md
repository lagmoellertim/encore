---
id: TASK-81
title: Remove transitional docs once the in-flight commits land
status: Done
assignee:
  - agent
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-04T20:22:00Z'
labels:
  - docs
milestone: m-2
dependencies:
  - TASK-2
  - TASK-3
documentation:
  - backlog/docs/design/doc-6 - Design-System.md
modified_files:
  - AGENTS.md
  - docs/DESIGN_SYSTEM.md
  - docs/roadmap/PHASE_2.md
  - docs/roadmap/PHASE_2_BACKLOG.md
type: chore
ordinal: 16500
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The commits for TASK-2 and TASK-3 are not on main yet and edit docs/DESIGN_SYSTEM.md, docs/roadmap/PHASE_2.md and docs/roadmap/PHASE_2_BACKLOG.md. Those three files stayed behind as superseded stubs so the commits still merge cleanly when the rest of the knowledge moved to Backlog.md (see decision-24).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The edits the TASK-3 commit made to docs/DESIGN_SYSTEM.md are ported to the Design System doc
- [x] #2 docs/DESIGN_SYSTEM.md and docs/roadmap/PHASE_2.md and docs/roadmap/PHASE_2_BACKLOG.md are deleted and docs/ is gone
- [x] #3 TASK-2 and TASK-3 carry their findings in their final summaries
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 pnpm verify passes
- [x] #2 Platform checklist in the Platforms doc is walked
- [x] #3 UI work: the full app is exercised through the dev harness and the Definition of Done in the UI/UX Guidelines doc is walked
- [x] #4 Final summary records what landed and any deviations and measurements and follow-ups
- [x] #5 Ticket is marked Done in the same conventional commit as its code and that commit names only your own paths
<!-- DOD:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Ported and verified all transitional edits from TASK-3 into doc-6 (Design System). Deleted docs/DESIGN_SYSTEM.md, docs/roadmap/PHASE_2.md, and docs/roadmap/PHASE_2_BACKLOG.md, completely removing the legacy docs/ directory. Removed the temporary note in AGENTS.md §11 referencing the stubs. Verified TASK-2 and TASK-3 final summaries contain full implementation findings and callback benchmarks. Ran full verification suite (Rust tests, bindings freshness, frontend build & leak checks, dev harness self-test, and 6 parallel test suites including native e2e) with all checks passing.
<!-- SECTION:FINAL_SUMMARY:END -->
