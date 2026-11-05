---
id: TASK-85
title: Let autonomous agents use and see the app, and tighten UI ticket handoff
status: In Progress
assignee:
  - agent
created_date: '2026-11-05T00:56:00Z'
updated_date: '2026-11-05T07:35:00Z'
labels:
  - tooling
  - docs
milestone: m-2
dependencies: []
modified_files:
  - tools/dev-harness/test-library.ts
  - tools/dev-harness/tools.ts
  - tools/dev-harness/main.ts
  - tools/dev-harness/png.ts
  - scripts/task-agent.ts
  - backlog/docs/screens/references/library/index.html
  - backlog/docs/screens/references/library/data.js
  - backlog/docs/process/doc-4 - Spec-Process.md
  - backlog/docs/screens/doc-7 - Screen-Spec-Template.md
  - backlog/docs/screens/doc-24 - Library-Screen-Spec.md
  - AGENTS.md
  - CLAUDE.md
  - .cursorrules
  - >-
    backlog/decisions/decision-25 -
    Hand-off-UI-tickets-so-autonomous-agents-can-see-their-work.md
ordinal: 26000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-11 was discarded after a Flash agent shipped a Library it never looked at. Its session log shows 0 images opened, no harness tools in agy, no design reference, and an old brief. Gemini Flash codes all tasks autonomously, so tools, references, tickets and gates must be good enough for that. Post-mortem and rules go in a decision record.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A launcher-started ui agent has the harness tools and receives screenshots as images
- [x] #2 The launcher refuses needs-brief tickets, tickets differing from the base and ui tickets without references, and holds ui tickets without evidence
- [x] #3 pnpm verify passes with the new harness tools and test songs
- [ ] #4 A Flash pilot finds the misplaced card, the background not filling the window, the blank icons and the Click hints in the discarded Library unprompted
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
Launcher gates tested in a throwaway repo with a fake agent. pnpm verify passed; one earlier failure in test-score came from the machine sleeping during the run. The pilot has to be run by the product owner, because the sandbox blocks starting agy with --dangerously-skip-permissions and npx downloads; Playwright MCP flags are untested until then.
<!-- SECTION:NOTES:END -->
