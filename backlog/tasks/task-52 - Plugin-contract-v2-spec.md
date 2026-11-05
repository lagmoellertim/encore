---
id: TASK-52
title: Plugin contract v2 spec
status: To Do
assignee:
  - human
created_date: '2026-11-04T14:34:00Z'
updated_date: '2026-11-05T19:48:00Z'
labels:
  - spec
milestone: m-3
dependencies: []
documentation:
  - backlog/docs/process/doc-4 - Spec-Process.md
  - backlog/docs/screens/doc-7 - Screen-Spec-Template.md
type: docs
ordinal: 500
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The plugin contract is designed from scratch (the legacy plugin host was removed in TASK-32). Concept §8 is the starting point. Needed by the plugin host and download manager work in Phase 3.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Spec is a Backlog document under screens/ from the Screen Spec Template that lists its design-system components and the data it needs from Rust
- [ ] #2 Product owner has approved it
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 Follow-up tickets exist, fully briefed, with subtasks, dependencies and references, and are on main
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Draft notes from the retired placeholder TASK-59, "Plugin contract v2 and Rust download manager". The spec decides; these are only what was known before it.

Plugin contract v2 (concept §8), designed and built from scratch (the legacy plugin host was removed in TASK-32), plus a Rust download manager with progress events.

Draft notes from the retired placeholder TASK-60, "USDB source plugin for contract v2". The spec decides; these are only what was known before it.

A USDB source plugin written for v2; a tiny fake plugin for tests.

Draft notes from the retired placeholder TASK-62, "SongWriter for header-only edits". The spec decides; these are only what was known before it.

`SongWriter` for header-only edits, if a plugin needs it by then. Background: [Song File Format](../docs/engineering/doc-11%20-%20Song-File-Format.md).
<!-- SECTION:NOTES:END -->
