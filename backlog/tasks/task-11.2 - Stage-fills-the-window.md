---
id: TASK-11.2
title: Stage fills the window
status: To Do
assignee:
  - agent
created_date: '2026-11-05T19:35:00Z'
labels:
  - ui
  - shell
milestone: m-2
dependencies: []
references:
  - backlog/docs/screens/references/library
documentation:
  - backlog/docs/screens/doc-24 - Library-Screen-Spec.md
  - backlog/docs/design/doc-5 - UI-UX-Guidelines.md
parent_task_id: TASK-11
ordinal: 29000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Change Stage from a fixed 16:9 canvas with black bars to the behavior in doc-24, section 'Window sizes'. It is in apps/desktop/src/design-system/components/layout.tsx. Other Stage screens are Settings, the Get songs placeholder and the gallery. Update its code comment too.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 At 1280x720, 1728x1117 and 2560x1080, Settings has no bars: the app's background reaches every window edge
- [ ] #2 Controls stay inside the safe area at each of those sizes
- [ ] #3 At 1920x1080 Settings looks the same as before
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
