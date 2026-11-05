---
id: TASK-11.7
title: Library at 10,000 songs
status: To Do
assignee:
  - agent
created_date: '2026-11-05T19:35:00Z'
labels:
  - ui
  - library
milestone: m-2
dependencies:
  - TASK-11.5
  - TASK-11.6
references:
  - backlog/docs/screens/references/library
documentation:
  - backlog/docs/screens/doc-24 - Library-Screen-Spec.md
  - backlog/docs/design/doc-5 - UI-UX-Guidelines.md
parent_task_id: TASK-11
ordinal: 34000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Make the grid virtualized and fast at full size. It must not put every song in the page. Use the section query from TASK-11.1 for layout and jumps. Use app_start or pnpm capture with a large library; add a size option to capture if needed. TASK-71 keeps the wider performance work.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 With 10,000 songs the page holds at most a few hundred tiles, shown by a harness test
- [ ] #2 Moving focus and jumping sections respond without visible delay, with timings in the final summary
- [ ] #3 Scrolling to the end and back keeps focus, side labels and the card correct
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
