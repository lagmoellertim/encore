---
id: TASK-83
title: Library search overlay prototype and spec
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
ordinal: 24000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Owner:** product owner (an agent may prepare prototypes and a draft) · **Follows:** the first Library version from TASK-11, which uses a plain stand-in for search. Doesn't block it.

Moved out of TASK-7 by the product owner on 2026-11-04. The browse view is decided in the Library Screen Spec (doc-24); this settles search through an interactive prototype, in the same look.

**Must settle:** how search opens (Y, `/`, Cmd/Ctrl+F, Search icon; Up from the grid reaches that icon), its layout with pad, keyboard and mouse, on-screen keyboard placement next to live results, the suggestions row, focus and Back behaviour, the empty query and no-results states, how the preview behaves in search, and the "Search online" row, which stays hidden until Phase 3. Back from Get Ready returns to search with its query.

**Starting proposals, unreviewed:** full-screen overlay keeping the screen color; pad layout with suggestions above a 9-column alphabetical keyboard on the left and `SongRow` results on the right; keyboard and mouse layout with results at full width; X deletes, LB/RB move the cursor, Right or Done moves into results; up to 4 suggestions, hidden for an empty query.

**Known Rust gap:** word-part matches use plain `LIKE`, so they don't ignore accents. Y must stop meaning Space on `KeyButton`.

Building the result gets its own implementation ticket once this spec is approved.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Search is decided through an interactive prototype reviewed by the product owner
- [ ] #2 Decisions are in an approved spec under screens/ that lists its design-system components and the data it needs from Rust
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 Follow-up tickets exist, fully briefed, with subtasks, dependencies and references, and are on main
<!-- DOD:END -->
