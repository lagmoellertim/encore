---
id: TASK-71
title: 10k-song libraries
status: To Do
assignee: []
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-05T19:35:00Z'
labels:
  - library
  - needs-brief
milestone: m-6
dependencies: []
type: task
ordinal: 13000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Large libraries must stay fast end to end, not only in the library query API.
<!-- SECTION:DESCRIPTION:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 pnpm verify passes
- [ ] #2 Platform checklist in the Platforms doc is walked
- [ ] #3 UI work: the full app is exercised through the dev harness and the Definition of Done in the UI/UX Guidelines doc is walked
- [ ] #4 Final summary records what landed and any deviations and measurements and follow-ups
- [ ] #5 Ticket is marked Done in the same conventional commit as its code and that commit names only your own paths
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
From the Library spec, doc-24: include sectioned scrolling and screen-color performance at 10,000 songs, on TV-level hardware. TASK-11.7 only makes the grid virtualized.
<!-- SECTION:NOTES:END -->
