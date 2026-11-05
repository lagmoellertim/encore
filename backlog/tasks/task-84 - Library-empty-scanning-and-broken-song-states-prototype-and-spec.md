---
id: TASK-84
title: Library empty, scanning and broken-song states prototype and spec
status: To Do
assignee:
  - human
created_date: '2026-11-04T22:49:00Z'
updated_date: '2026-11-05T19:48:00Z'
labels:
  - spec
milestone: m-2
dependencies:
  - TASK-7
documentation:
  - backlog/docs/screens/doc-24 - Library-Screen-Spec.md
  - backlog/docs/screens/doc-7 - Screen-Spec-Template.md
  - backlog/docs/process/doc-4 - Spec-Process.md
  - backlog/docs/product/doc-1 - UX-Concept.md
type: docs
ordinal: 25000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Owner:** product owner (an agent may prepare prototypes and a draft) · **Follows:** the first Library version from TASK-11, which uses a plain stand-in for the states. Doesn't block it.

Moved out of TASK-7 by the product owner on 2026-11-04. The browse view is decided in the Library Screen Spec (doc-24); this settles its states through an interactive prototype, in the same look.

**Must settle, with copy:** no songs and no folder; a scan finding no songs; first scan and rescan, including how the grid fills without moving focus; empty shelves, including Favorites emptied while selected; broken songs, including how they look, what the card says and what A does.

**Known limit to decide:** adding a song folder uses a system dialog that a pad can't operate.

**Starting proposals, unreviewed:** centered `EmptyState` with "No songs yet" and a primary "Add a song folder"; a thin line under the top line reading "Scanning library · 412 songs found"; broken tiles stay focusable, dimmed with a warning icon, charcoal screen color and no preview, with the reason shown on the card.

Building the result gets its own implementation ticket once this spec is approved.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The states are decided through an interactive prototype reviewed by the product owner
- [ ] #2 Decisions are in an approved spec under screens/ that lists its design-system components and the data it needs from Rust
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 Follow-up tickets exist, fully briefed, with subtasks, dependencies and references, and are on main
<!-- DOD:END -->
