---
id: TASK-86
title: Make the score test independent of machine load
status: To Do
assignee:
  - agent
created_date: '2026-11-05T08:44:00Z'
updated_date: '2026-11-05T19:26:00Z'
labels:
  - tooling
milestone: m-2
dependencies: []
ordinal: 27000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
test-score sings in real time: the fake mic is rewound after the song has started, so under load the two drift apart. Scores ranged from 3797 to 9857 for the same code, against a minimum of 7000. pnpm verify runs it alone with one retry as a stopgap. An agent seeing a random failure may weaken the test, so it should be deterministic.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 test-score reaches the same score with six other suites running at once and when run alone
- [ ] #2 pnpm verify runs it without a retry
<!-- AC:END -->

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
library_perf has the same weakness: its fixed time limits failed once in pnpm verify with a load average of 43 on 8 cores, and passed three times alone.
<!-- SECTION:NOTES:END -->
