---
id: TASK-7
title: Library screen spec
status: Done
assignee:
  - human
created_date: '2026-11-04T14:03:00Z'
updated_date: '2026-11-04T22:49:00Z'
labels:
  - spec
milestone: m-2
dependencies: []
documentation:
  - backlog/docs/process/doc-4 - Spec-Process.md
  - backlog/docs/screens/doc-7 - Screen-Spec-Template.md
  - backlog/docs/product/doc-1 - UX-Concept.md
modified_files:
  - backlog/docs/screens/doc-24 - Library-Screen-Spec.md
  - backlog/tasks/task-83 - Library-search-overlay-prototype-and-spec.md
  - >-
    backlog/tasks/task-84 -
    Library-empty-scanning-and-broken-song-states-prototype-and-spec.md
type: docs
ordinal: 7000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
**Owner:** product owner (an agent may prepare a draft) · **Blocks:** TASK-11. Must settle: Shelf list (which shelves, counts, empty shelves hidden or shown), grid size per row at 1080p, detail strip fields, preview timing (600 ms rest, crossfade), sort cycle, search overlay incl. on-screen keyboard placement next to live results, suggestions row and "Search online" row, empty / scanning / broken-song states. Plus its design-system component list and the Rust data it needs.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Spec is a Backlog document under screens/ from the Screen Spec Template that lists its design-system components and the data it needs from Rust
- [x] #2 Product owner has approved it: the document carries the approved tag and an approved status line with the date
<!-- AC:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Landed 2026-11-04. The Library Screen Spec (doc-24) is approved by the product owner. It defines the browse view: one top line with six shelves, sort, Search and Settings; title and artist on every tile; side labels by letter, decade or added date; a compact see-through song card; a screen color taken from each cover; a one-button sort cycle with Relevance as default; Random on Menu.

**Deviations:** the ticket listed the search overlay and the empty, scanning and broken-song states as things to settle. The product owner moved them to TASK-83 and TASK-84, each with its own prototype, so this ticket doesn't settle them. The browse design replaces the concept's shelf sidebar, letter rail and detail strip below the grid, and removes the decade, genre and language shelves.

**Measurements:** all from a local prototype with 175 catalogue songs, not real hardware. Screen color reached at least 4.6:1 for 80% white text; 46 of 175 covers fell back to neutral charcoal.

**Follow-ups:** apply the document changes the spec lists (Shell spec, Input Map, UX Concept, UI/UX Guidelines, Design System); TASK-11 needs the Rust changes the spec lists; TASK-71 should cover sectioned scrolling and screen-color performance on TV-level hardware. The prototype isn't committed because it uses third-party album art.
<!-- SECTION:FINAL_SUMMARY:END -->
