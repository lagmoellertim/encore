---
id: TASK-11.3
title: Library input and hints groundwork
status: To Do
assignee:
  - agent
created_date: '2026-11-05T19:35:00Z'
labels:
  - ui
  - input
milestone: m-2
dependencies: []
references:
  - backlog/docs/screens/references/library
documentation:
  - backlog/docs/screens/doc-24 - Library-Screen-Spec.md
  - backlog/docs/product/doc-3 - Input-Map-and-Domain-Model.md
  - backlog/docs/design/doc-6 - Design-System.md
parent_task_id: TASK-11
ordinal: 30000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Fixes the Library needs in shared code, described in doc-24 under 'Changes to existing components' and 'Keys'. Add the gear and sliders icons. With the mouse as last input, HintBar and InputGlyph show labels with no glyph or Click badge. Add the random action on R, and make F the only key for secondary. This is also the alignment that AGENTS.md section 7 calls a known gap in useGameInput, so remove that note. If a legacy screen relied on X, R or Tab, it moves to F.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 gear and sliders render as icons in the gallery
- [ ] #2 After moving the mouse, a screen's hint bar shows labels only, with no Click badge
- [ ] #3 R fires random and not favorite; F fires favorite; X and Tab fire nothing on the keyboard; harness tests cover this
- [ ] #4 Pad buttons behave as before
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
