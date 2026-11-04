---
id: TASK-59
title: Plugin contract v2 and Rust download manager
status: To Do
assignee: []
created_date: '2026-11-04T14:34:00Z'
labels:
  - plugins
  - needs-brief
milestone: m-3
dependencies:
  - TASK-52
  - TASK-15
type: feature
ordinal: 1000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Plugin contract v2 (concept §8), designed and built from scratch (the legacy plugin host was removed in TASK-32), plus a Rust download manager with progress events.
<!-- SECTION:DESCRIPTION:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 pnpm verify passes
- [ ] #2 Platform checklist in the Platforms doc is walked
- [ ] #3 UI work: the full app is exercised through the dev harness and the Definition of Done in the UI/UX Guidelines doc is walked
- [ ] #4 Final summary records what landed and any deviations and measurements and follow-ups
- [ ] #5 Ticket is marked Done in the same conventional commit as its code and that commit names only your own paths
<!-- DOD:END -->
