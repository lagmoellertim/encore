---
id: TASK-11.4
title: Library browse layout and route
status: To Do
assignee:
  - agent
created_date: '2026-11-05T19:35:00Z'
updated_date: '2026-11-05T19:35:00Z'
labels:
  - ui
  - library
milestone: m-2
dependencies:
  - TASK-11.1
  - TASK-11.2
  - TASK-11.3
references:
  - backlog/docs/screens/references/library
documentation:
  - backlog/docs/screens/doc-24 - Library-Screen-Spec.md
  - backlog/docs/design/doc-5 - UI-UX-Guidelines.md
  - backlog/docs/design/doc-6 - Design-System.md
parent_task_id: TASK-11
ordinal: 31000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Build the Library's look as the first product route on Stage, with design-system components: top line, cover grid with side labels, song card and full-window background, per doc-24 'Layout'. Use a plain static color for now, because TASK-11.6 adds the transition. Move focus with arrows, and sing with A, Enter or click. Do the 'States' section's first-version items, including search through QuickJumpOverlay and reloading when the scan finishes. Delete SongSelectionStage, remove the library from LegacyScreenRouter, and update harness and e2e tests that relied on it, including tools/dev-harness/test-input-router.ts. Don't make tests weaker. pnpm capture library already has this screen's steps.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 pnpm capture library reports no measured problems
- [ ] #2 At 1920x1080 the screen matches reference 01-relevance-focus-first: card top aligned with the first covers, ring around the cover only, no clipping
- [ ] #3 On a first launch songs appear without a reload
- [ ] #4 At 16:10 and 21:9 extra space becomes more rows or more covers per row, with no bars
- [ ] #5 Search opens QuickJumpOverlay and finding a song works
- [ ] #6 No reference to SongSelectionStage remains in the code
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

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Capture's background check looks for the class ah-screen-color-bg, so ScreenColor must use it.
<!-- SECTION:NOTES:END -->
