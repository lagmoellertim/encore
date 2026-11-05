---
id: TASK-11.5
title: Library shelves, sort, jumps and focus
status: To Do
assignee:
  - agent
created_date: '2026-11-05T19:35:00Z'
labels:
  - ui
  - library
milestone: m-2
dependencies:
  - TASK-11.4
references:
  - backlog/docs/screens/references/library
documentation:
  - backlog/docs/screens/doc-24 - Library-Screen-Spec.md
  - backlog/docs/product/doc-3 - Input-Map-and-Domain-Model.md
  - backlog/docs/design/doc-5 - UI-UX-Guidelines.md
parent_task_id: TASK-11
ordinal: 32000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
All the Library's behavior from doc-24 'Input mapping' and 'Focus': switching shelves, hiding empty ones, the sort cycle with its flash, side labels per sort, section and page jumps, Random, favorites, the top line in the focus graph, and focus memory. Add capture steps for anything new the capture doesn't reach, such as switching shelves, Random and returning from Get Ready.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each sort shows its side labels and matches references 03-title-sort and 04-newest-first
- [ ] #2 LT and RT jump a section or page, Menu and R go to a random song, LB and RB switch shelves without wrapping
- [ ] #3 Up from any column of the top row reaches Search, and top-line focus matches reference 05-top-line-focus with only one ring
- [ ] #4 Returning from Get Ready restores shelf, sort, focus and scroll
- [ ] #5 Unfavoriting on the Favorites shelf moves focus to the next song
- [ ] #6 A favorite shows a white heart, and an empty one appears only on mouse hover and toggles without singing
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 pnpm verify passes
- [ ] #2 Uses design-system components and tokens, with no hard-coded colors or emoji
- [ ] #3 Works with pad, keyboard and mouse alone, and hints follow the last input
- [ ] #4 One lime focus ring, never lost
- [ ] #5 Reduced motion is respected
- [ ] #6 Runs on macOS, Windows and Linux, with no OS-only code
- [ ] #7 Final summary lists the screenshots looked at, differences from the spec, and any changed test
- [ ] #8 Ticket is Done in the same commit as its code
<!-- DOD:END -->
