---
id: TASK-11.6
title: Library screen color and preview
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
  - backlog/docs/design/doc-5 - UI-UX-Guidelines.md
parent_task_id: TASK-11
ordinal: 33000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Make the card and background live, per doc-24 'Screen color' and 'Preview'. Move the transition from the prototype's source, applyBg in backlog/docs/screens/references/library/index.html: a straight OKLab blend with duration by color distance. A CSS transition can't animate a gradient. Preview plays after 600 ms of rest, with its real position and progress shown on the card. Motion can't be seen in a hidden window, so test the blend's logic and leave its feel to the product owner.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Focusing a song changes the whole window's color to the song's stored color, and a black-and-white cover gives neutral charcoal
- [ ] #2 A test covers the blend: intermediate colors lie on a straight OKLab line, and duration follows the spec's formula
- [ ] #3 With Reduce motion, the color changes instantly
- [ ] #4 The card's progress bar follows the real preview position, and preview doesn't start during fast scrolling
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
